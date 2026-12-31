#!/usr/bin/env bash
# An Auri that updates itself. Auri is installed in this session's home as the installer puts it there, and a
# server on this computer has a release 9.9.9 for it: the same Auri under another version, which writes to a
# transcript of its own. Then the steps, and what is installed in the end. Runs inside session.sh --wm.
# usage: scenario_update.sh <name> <steps file> -- <application command...>
set -eu
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "$0: not inside the isolated session (use e2e/harness/session.sh)" >&2; exit 97; }
R="$(cd "$(dirname "$0")/../.." && pwd)"; BUILT="$(dirname "${AURI_BIN:-$R/target/release/auri}")"
NEW=9.9.9; NAME="auri-$NEW-linux-$(uname -m)"; WORK="$AURI_E2E_ROOT/update"; RELEASE="$WORK/server/download/v$NEW"
stage() { AURI_BUILD="$BUILT" WINE_BUILD="$R/target/none" JAVA_BUILD="$R/target/none" "$R/scripts/stage.sh" "" "$1" auri; }
AURI_INSTALLED_AS=installer stage "$HOME/.local"
stage "$WORK/new"
# The archive as scripts/build-packages.sh lays it out.
mkdir -p "$RELEASE" "$WORK/server/latest/download" "$WORK/$NAME/bin" "$WORK/$NAME/scripts"
cat > "$WORK/$NAME/bin/auri" <<WRAPPER
#!/usr/bin/env bash
[ "\${1:-}" != --version ] || { sleep 2; echo "auri $NEW"; exit; } # so that there is something to wait for
[ "\${1:-}" != run ] || set -- "\${@/%.transcript/_new.transcript}"
exec "$WORK/new/bin/auri" "\$@"
WRAPPER
chmod +x "$WORK/$NAME/bin/auri"; cp "$BUILT/auri-ui" "$WORK/$NAME/bin/"
cp "$R/scripts/stage.sh" "$WORK/$NAME/scripts/"; cp -r "$R/config" "$R/packaging" "$R/LICENSE" "$R/crates/auri-eloquence-engine/LICENSE-OpenEVV" "$WORK/$NAME/"
tar -czf "$RELEASE/$NAME.tar.gz" -C "$WORK" "$NAME"; cp "$R/packaging/install.sh" "$RELEASE/"
cat > "$RELEASE/CHANGELOG.md" <<'CHANGES'
# Changes

## 9.9.9 - 2026-12-31

- Auri reads faster. It takes
  half the time.
- The command `auri new` is there, as [the guide](docs/guide.md) says.

## 1.0.0 - 2026-12-27

- The first version.
CHANGES
(cd "$RELEASE" && sha256sum "$NAME.tar.gz" install.sh CHANGELOG.md) > "$WORK/server/latest/download/SHA256SUMS"
python3 -u - "$WORK/server" > "$WORK/port" 2> "$WORK/server.log" <<'PY' &
import functools, http.server, os, sys, time
# Slow as a network is: each window of a step is there long enough to be read.
class Slow(http.server.SimpleHTTPRequestHandler):
    def copyfile(self, source, to):
        size = os.fstat(source.fileno()).st_size
        time.sleep(1.5)
        to.write(source.read(size // 2)); to.flush()
        if size > 1_000_000: time.sleep(1.5)
        to.write(source.read())
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Slow, directory=sys.argv[1]))
print(server.server_port)
server.serve_forever()
PY
SERVER=$!; trap 'kill $SERVER' EXIT
n=0; until [ -s "$WORK/port" ] || [ "$n" -ge 50 ]; do sleep 0.1; n=$((n+1)); done
export AURI_RELEASES="http://127.0.0.1:$(cat "$WORK/port")" AURI_BIN="$HOME/.local/bin/auri"
echo "before: $("$AURI_BIN" --version)"
"$R/e2e/harness/scenario_steps.sh" "$@" || true
echo "after: $("$AURI_BIN" --version)"
echo "left of the download: $(find "$XDG_STATE_HOME/auri/update" -name '*.tar.gz' | wc -l)"
