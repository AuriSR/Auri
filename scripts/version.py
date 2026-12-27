#!/usr/bin/env python3
"""Check Auri's version and changelog, or raise the version for a release.

    python3 scripts/version.py check [--tag vX.Y.Z] [--notes FILE]
    python3 scripts/version.py bump X.Y.Z

Auri has one version, in [workspace.package] of Cargo.toml, which every crate
inherits; two files that stand outside the workspace repeat it (REPEATED
below). CHANGELOG.md begins with "## Unreleased"; under it are the released
versions, newest first, as "## X.Y.Z - YYYY-MM-DD".

`check` compares the two, and Cargo.lock, and with --tag also a tag. With
--notes it writes the section of the version to FILE: the text of the release.

`bump` moves what is under Unreleased into a section for the new version, with
today's date, writes the version to Cargo.toml and the files that repeat it,
and lets Cargo write it to Cargo.lock. It commits nothing.
"""

import argparse
import datetime
import re
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST, LOCK, CHANGELOG = ROOT / "Cargo.toml", ROOT / "Cargo.lock", ROOT / "CHANGELOG.md"

# The crate for add-ons as it is written out for their authors, and the lock file of the sample add-on that uses it.
REPEATED = {
    ROOT / "crates/auri/src/addon_sdk_cargo.toml": re.compile(r'(?<=^version = ")[^"]*(?=")', re.M),
    ROOT / "e2e/fixtures/addon_greeter/Cargo.lock": re.compile(r'(?<=^name = "auri-addon"\nversion = ")[^"]*(?=")', re.M),
}

# Three numbers, and for a version before its release a hyphen and a name: 1.1.0-rc.1.
VERSION = re.compile(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([a-z]+)\.(0|[1-9]\d*))?")
RELEASED = re.compile(r"## (\S+) - (\d{4}-\d{2}-\d{2})")


def key(version):
    """What versions are compared by, or None if it is not one. A release comes after its candidates."""
    found = VERSION.fullmatch(version)
    if not found:
        return None
    major, minor, patch, name, number = found.groups()
    return (int(major), int(minor), int(patch), name is None, name or "", int(number or 0))


def sections():
    """The changelog's sections, as pairs of heading and text."""
    parts = re.split(r"^(## .*)$", CHANGELOG.read_text(encoding="utf-8"), flags=re.M)
    return [(heading.strip(), text.strip("\n")) for heading, text in zip(parts[1::2], parts[2::2])]


def workspace():
    return tomllib.loads(MANIFEST.read_text(encoding="utf-8"))["workspace"]


def check(tag=None, notes=None):
    problems = []
    version = workspace()["package"]["version"]
    if key(version) is None:
        problems.append(f"Cargo.toml: {version} is not a version such as 1.2.3 or 1.2.3-rc.1")
    names = set()
    for member in workspace()["members"]:
        package = tomllib.loads((ROOT / member / "Cargo.toml").read_text(encoding="utf-8"))["package"]
        names.add(package["name"])
        if package.get("version") != {"workspace": True}:
            problems.append(f"{member}/Cargo.toml: write version.workspace = true")
    for package in tomllib.loads(LOCK.read_text(encoding="utf-8"))["package"]:
        if package["name"] in names and "source" not in package and package["version"] != version:
            problems.append(f"Cargo.lock: {package['name']} is at {package['version']}, not {version}; any cargo command writes it anew")
    for path, where in REPEATED.items():
        said = where.search(path.read_text(encoding="utf-8"))
        if not said or said[0] != version:
            problems.append(f"{path.relative_to(ROOT)}: Auri's version there is not {version}")

    found = sections()
    if not found or found[0][0] != "## Unreleased":
        problems.append('CHANGELOG.md: the first section must be "## Unreleased"')
    released = []
    for heading, text in found[1:]:
        match = RELEASED.fullmatch(heading)
        if not match or key(match[1]) is None:
            problems.append(f'CHANGELOG.md: "{heading}" is not "## X.Y.Z - YYYY-MM-DD"')
            continue
        released.append((match[1], match[2], text))
    for (newer, day, _), (older, day_before, _) in zip(released, released[1:]):
        if key(newer) <= key(older) or day < day_before:
            problems.append(f"CHANGELOG.md: {newer} of {day} stands above {older} of {day_before}")
    if released and released[0][0] != version:
        problems.append(f"CHANGELOG.md: the newest release is {released[0][0]}, and Cargo.toml says {version}")
    if tag is not None:
        if tag != f"v{version}":
            problems.append(f"the tag {tag} is not v{version}")
        if not released or not released[0][2].strip():
            problems.append(f"CHANGELOG.md: nothing is said of {version}")
    for problem in problems:
        print(problem, file=sys.stderr)
    if problems:
        return 1
    if notes:
        Path(notes).write_text(released[0][2].strip("\n") + "\n", encoding="utf-8")
    print(f"version {version}: Cargo.toml, Cargo.lock and CHANGELOG.md agree")
    return 0


def bump(version):
    now = workspace()["package"]["version"]
    if key(version) is None or key(version) <= key(now):
        print(f"{version} is not a version newer than {now}", file=sys.stderr)
        return 1
    found = sections()
    if not found or found[0][0] != "## Unreleased" or not found[0][1].strip():
        print('CHANGELOG.md: write what is new under "## Unreleased" first', file=sys.stderr)
        return 1
    today = datetime.date.today().isoformat()
    text = CHANGELOG.read_text(encoding="utf-8")
    CHANGELOG.write_text(text.replace("## Unreleased\n", f"## Unreleased\n\n## {version} - {today}\n", 1), encoding="utf-8")
    text = MANIFEST.read_text(encoding="utf-8")
    MANIFEST.write_text(re.sub(r'^version = "[^"]*"$', f'version = "{version}"', text, count=1, flags=re.M), encoding="utf-8")
    for path, where in REPEATED.items():
        path.write_text(where.sub(version, path.read_text(encoding="utf-8"), count=1), encoding="utf-8")
    # Writes the new version of Auri's own crates to Cargo.lock, and updates nothing else.
    subprocess.run(["cargo", "metadata", "--offline", "--format-version", "1"], cwd=ROOT, check=True, stdout=subprocess.DEVNULL)
    return check(tag=f"v{version}")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    commands = parser.add_subparsers(dest="command", required=True)
    checking = commands.add_parser("check")
    checking.add_argument("--tag")
    checking.add_argument("--notes")
    commands.add_parser("bump").add_argument("version")
    given = parser.parse_args()
    return bump(given.version) if given.command == "bump" else check(given.tag, given.notes)


if __name__ == "__main__":
    sys.exit(main())
