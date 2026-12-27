#!/usr/bin/env bash
# Builds Auri's agent for Java programs into target/java/auri-java.jar.
#
# The archive holds two things: the small class a Java program starts the
# agent by (auri.agent.Loader, at its top), and under impl/ everything else,
# which that class loads itself, so that a program that runs while Auri is
# upgraded gets the new agent without the old one in its way.
#
# Compiled for Java 8, the oldest a program still brings: what newer Java
# offers is reached by name where it is needed. JavaFX is no part of a JDK;
# the agent is compiled against the few declarations of it in java/stubs,
# which are not put into the archive.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
out="${1:-$here/../target/java}"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
work="$out/classes"

javac_bin="${JAVAC:-javac}"
jar_bin="${JAR:-jar}"
command -v "$javac_bin" >/dev/null || { echo "java/build.sh: no javac (install a JDK)" >&2; exit 1; }
command -v "$jar_bin" >/dev/null || { echo "java/build.sh: no jar (install a JDK)" >&2; exit 1; }

rm -rf "$work"
mkdir -p "$work/top" "$work/impl" "$work/stubs"

flags=(-encoding UTF-8 -Xlint:all -Xlint:-options -Xlint:-serial -Xlint:-deprecation -nowarn)
# For Java 8, the oldest a program still brings: classes for a newer Java are refused by an older program
# without a word. A compiler that cannot make them (JDK 20 and later dropped 7, none dropped 8 so far) must
# be named with AURI_JAVA_RELEASE, by whoever knows no program older than that is to be read.
release="${AURI_JAVA_RELEASE:-8}"
if ! "$javac_bin" --release "$release" -version >/dev/null 2>&1; then
    echo "java/build.sh: $javac_bin cannot compile for Java $release (set AURI_JAVA_RELEASE, or JAVAC to another JDK's compiler)" >&2
    exit 1
fi

mapfile -t top < <(find "$here/src" -name '*.java' | sort)
mapfile -t impl < <(find "$here/impl" -name '*.java' | sort)
mapfile -t stubs < <(find "$here/stubs" -name '*.java' 2>/dev/null | sort)

"$javac_bin" --release "$release" "${flags[@]}" -d "$work/top" "${top[@]}"
if [ "${#stubs[@]}" -gt 0 ]; then
    "$javac_bin" --release "$release" "${flags[@]}" -d "$work/stubs" "${stubs[@]}"
fi
"$javac_bin" --release "$release" "${flags[@]}" -cp "$work/top:$work/stubs" -d "$work/impl" "${impl[@]}"

stage="$work/jar"
mkdir -p "$stage/impl"
cp -r "$work/top/." "$stage/"
cp -r "$work/impl/." "$stage/impl/"

cat > "$work/manifest" <<'MANIFEST'
Premain-Class: auri.agent.Entry
Agent-Class: auri.agent.Entry
Launcher-Agent-Class: auri.agent.Entry
Can-Redefine-Classes: false
Can-Retransform-Classes: false
MANIFEST

# The same archive from the same sources: no times of the build in it.
find "$stage" -exec touch -d '2020-01-01T00:00:00Z' {} +
(cd "$stage" && find . -type f | LC_ALL=C sort | sed 's|^\./||' > "$work/files")
(cd "$stage" && "$jar_bin" --create --file "$out/auri-java.jar" --manifest "$work/manifest" --no-compress @"$work/files" 2>/dev/null) ||
    (cd "$stage" && "$jar_bin" cfm0 "$out/auri-java.jar" "$work/manifest" @"$work/files")

echo "java/build.sh: $out/auri-java.jar"

# The library of machine code that gets the archive into a virtual machine
# without the part for Java agents (java/native/auri_java.c). Built where a C
# compiler and the JDK's own declarations are there; Auri gives the archive
# as a Java agent where the library is not.
cc_bin="${CC:-cc}"
jdk="${JAVA_HOME:-}"
if [ -z "$jdk" ] || [ ! -f "$jdk/include/jni.h" ]; then
    jdk="$(dirname "$(dirname "$(readlink -f "$(command -v "$javac_bin")")")")"
fi
if command -v "$cc_bin" >/dev/null && [ -f "$jdk/include/jni.h" ] && [ -f "$jdk/include/linux/jni_md.h" ]; then
    "$cc_bin" -shared -fPIC -O2 -Wall -Wextra -fvisibility=hidden ${CFLAGS:-} \
        -I"$jdk/include" -I"$jdk/include/linux" -o "$out/libauri-java.so" "$here/native/auri_java.c" ${LDFLAGS:-}
    echo "java/build.sh: $out/libauri-java.so"
else
    rm -f "$out/libauri-java.so"
    echo "java/build.sh: no C compiler or no JDK declarations ($jdk/include): libauri-java.so is not built" >&2
fi
