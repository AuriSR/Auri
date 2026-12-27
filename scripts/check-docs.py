#!/usr/bin/env python3
"""Check the documentation without building it.

For each book (docs/user-guide/en, docs/user-guide/tr, docs/developer):

* SUMMARY.md lists every page once, and every page it lists exists;
* a relative link points at a file that exists, and its #anchor at a heading
  or an <a id> of that page;
* no page names a path on someone's machine.

The two languages of the user guide must have the same pages. In the developer
book, a path in backticks that begins with a folder of this repository must
exist: this is what shows a page that was left behind by a change.

Only Python's standard library is used. Every problem is printed; the exit
status is 1 if there is one.
"""

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOCS = ROOT / "docs"
GUIDES = [DOCS / "user-guide" / "en", DOCS / "user-guide" / "tr"]
DEVELOPER = DOCS / "developer"
OTHERS = [ROOT / name for name in ("README.md", "CONTRIBUTING.md", "SECURITY.md", "CHANGELOG.md", "docs/README.md")]

LINK = re.compile(r"(?<!!)\[(?P<text>[^\]]*)\]\((?P<target>[^)\s]+)(?:\s+\"[^\"]*\")?\)")
HEADING = re.compile(r"^#{1,6}\s+(.*?)\s*#*\s*$", re.M)
ANCHOR = re.compile(r"<a id=\"([^\"]+)\">")
PRIVATE_PATH = re.compile(r"/home/[a-z_][a-z0-9_-]*/|~/git/")
IN_BACKTICKS = re.compile(r"`([^`\n]+)`")
# What a build or a run makes is not in the repository.
MADE = ("e2e/results", "e2e/golden/NAME")


def without_code(text):
    """The text with code blocks and code words blanked: they hold no links."""
    text = re.sub(r"^```.*?^```", lambda m: "\n" * m.group(0).count("\n"), text, flags=re.S | re.M)
    return re.sub(r"`[^`\n]*`", "code", text)


def heading_id(heading):
    """The id GitHub and mdBook give a heading."""
    heading = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", heading).replace("`", "").replace("*", "")
    kept = (ch.lower() if ch.isalnum() or ch in "-_" else "-" if ch.isspace() else "" for ch in heading)
    return "".join(kept)


def anchors(page, known={}):
    if page not in known:
        text = page.read_text(encoding="utf-8")
        ids, seen = set(ANCHOR.findall(text)), {}
        for heading in HEADING.findall(re.sub(r"^```.*?^```", "", text, flags=re.S | re.M)):
            base = heading_id(heading)
            ids.add(base if base not in seen else f"{base}-{seen[base]}")
            seen[base] = seen.get(base, 0) + 1
        known[page] = ids
    return known[page]


def check_book(book, say):
    listed = [m.group("target") for m in LINK.finditer((book / "SUMMARY.md").read_text(encoding="utf-8"))]
    pages = {p.name for p in book.glob("*.md")} - {"SUMMARY.md"}
    name = book.relative_to(ROOT)
    for page in sorted(set(listed) - pages):
        say(f"{name}/SUMMARY.md lists {page}, which does not exist")
    for page in sorted(pages - set(listed)):
        say(f"{name}/{page} is not in SUMMARY.md")
    for page in sorted({p for p in listed if listed.count(p) > 1}):
        say(f"{name}/SUMMARY.md lists {page} more than once")


def check_links(page, say):
    text, here = page.read_text(encoding="utf-8"), page.relative_to(ROOT)
    for number, line in enumerate(text.splitlines(), 1):
        if PRIVATE_PATH.search(line):
            say(f"{here}:{number} names a path on someone's machine")
    for link in LINK.finditer(without_code(text)):
        target = link.group("target")
        if re.match(r"[a-z][a-z0-9+.-]*:", target):
            continue
        if not link.group("text").strip():
            say(f"{here}: the link to {target} has no text")
        path, _, fragment = target.partition("#")
        to = (page.parent / path).resolve() if path else page
        if not to.exists():
            say(f"{here}: the link {target} leads nowhere")
        elif fragment and to.suffix == ".md" and fragment not in anchors(to):
            say(f"{here}: {to.relative_to(ROOT)} has no heading #{fragment}")


def check_paths(page, folders, say):
    for path in IN_BACKTICKS.findall(re.sub(r"^```.*?^```", "", page.read_text(encoding="utf-8"), flags=re.S | re.M)):
        path = path.split(" ")[0].rstrip("/").split(":")[0]
        if path.split("/")[0] not in folders or "/" not in path or path.startswith(MADE) or re.search(r"[A-Z<>…]{4,}|<", path):
            continue
        pattern = re.sub(r"\{([^}]*)\}", "*", path)
        if not any(ROOT.glob(pattern)):
            say(f"{page.relative_to(ROOT)}: {path} does not exist")


def main():
    problems = []
    say = problems.append
    for book in [*GUIDES, DEVELOPER]:
        check_book(book, say)
    english, turkish = ({p.name for p in guide.glob("*.md")} for guide in GUIDES)
    for page in sorted(english ^ turkish):
        say(f"docs/user-guide: {page} exists in one language only")
    for page in [*(p for p in OTHERS if p.exists()), *sorted(DOCS.rglob("*.md"))]:
        check_links(page, say)
    tracked = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True, check=False).stdout
    folders = {line.split("/")[0] for line in tracked.splitlines() if "/" in line}
    for page in sorted(DEVELOPER.glob("*.md")):
        check_paths(page, folders, say)
    print("\n".join(problems) if problems else "documentation: pages, links and paths are in order")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
