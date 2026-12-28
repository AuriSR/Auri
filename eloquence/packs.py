#!/usr/bin/env python3
"""Makes what Auri's Eloquence engine speaks with from the source of OpenEVV:
a pack for each language (LANGUAGE.evl), and the tables of the synthesizer
(klatt.tables). eloquence/build.sh fetches the source and runs this.

    packs.py SOURCE WORK OUT [LANGUAGE...]

SOURCE is a git repository that has the two commits below, WORK a folder for what
is made on the way, OUT where the packs go.

- IBM's languages come from the last commit that spoke sample for sample as
  Embedded ViaVoice 4.3 did. OpenEVV changed them later. US English has Auri's
  changes (us-english/).
- Finnish and Brazilian Portuguese, from Eloquence 6.1, came into OpenEVV later.
- Turkish is Auri's own: a copy of the Finnish module, changed by turkish/.

A language in OpenEVV is C files, made from text files (rules, dictionaries,
settings) by its own tools. Where a text is changed here, those tools make the C
anew; then pack.c, compiled with them, writes the pack.
"""

from __future__ import annotations

import io
import os
import re
import shutil
import struct
import subprocess
import sys
import tarfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
CC = os.environ.get("CC", "cc").split()

BASE = "7f0e8049a128ee76346fc4f4759b27c35f8a45b4"
LATER = "7ffd7549e985a46ac1dcb0264c95b9111cbde304"
IBM = ["enus", "engb", "dede", "eses", "esus", "frfr", "frca", "itit"]
ETI = ["fifi", "ptbr"]
TURKISH = "trtr"
LANGUAGES = IBM + ETI + [TURKISH]


def fail(why: str) -> None:
    sys.exit(f"packs.py: {why}")


def run(command: list[str], **how) -> str:
    done = subprocess.run(command, capture_output=True, text=True, errors="replace", **how)
    if done.returncode != 0:
        fail(f"{' '.join(command[:4])} ended with {done.returncode}\n{done.stdout[-3000:]}{done.stderr[-3000:]}")
    return done.stdout


def tool(tree: Path, name: str, *arguments: str, **environment: str) -> str:
    """One of OpenEVV's own tools, run in its tree."""
    return run([sys.executable, f"tools/{name}", *arguments], cwd=tree, env=dict(os.environ, PYTHONUTF8="1", **environment))


def tree_of(source: Path, commit: str, paths: list[str], tree: Path) -> Path:
    """The `paths` of a commit, as files in `tree`."""
    got = subprocess.run(["git", "-C", str(source), "archive", "--format=tar", commit, *paths], capture_output=True)
    if got.returncode != 0:
        fail(f"{source} has no {commit}: {got.stderr.decode(errors='replace')}")
    shutil.rmtree(tree, ignore_errors=True)
    tree.mkdir(parents=True)
    with tarfile.open(fileobj=io.BytesIO(got.stdout)) as archive:
        archive.extractall(tree, filter="data")
    return tree


def change(tree: Path, patch: Path) -> None:
    """Applied as it is, or not at all. The tree is in no repository of its own: without this, git would look for one."""
    run(["git", "apply", "--unidiff-zero", "--whitespace=nowarn", str(patch)], cwd=tree, env=dict(os.environ, GIT_CEILING_DIRECTORIES=str(tree.parent)))


def leave_out(dictionary: Path, names: Path) -> None:
    """The names of the list taken out of the dictionaries of US English."""
    wanted = {tuple(line.split()) for line in names.read_text().splitlines() if line and not line.startswith("#")}
    kept, section, found = [], "", set()
    for line in dictionary.read_text(encoding="utf-8").split("\n"):
        if line.startswith("dictionary "):
            section = line.split()[1]
        elif line.startswith("  ") and line.strip() and (section, line.split()[0]) in wanted:
            found.add((section, line.split()[0]))
            continue
        kept.append(line)
    if found != wanted:
        fail(f"{names.name}: not in the dictionaries: {sorted(wanted - found)[:5]}")
    dictionary.write_text("\n".join(kept), encoding="utf-8")


def us_english(tree: Path) -> None:
    module = tree / "lang/enus"
    # delta-dict.py reads what a dictionary does from the C of the rules, which are not among those changed.
    tool(tree, "delta-notation.py", "build", EVV_NOTATION_LANG="enus")
    change(tree, HERE / "us-english/changes.patch")
    shutil.copy(HERE / "us-english/et_norm.up", module / "rules")
    leave_out(module / "enus.dict", HERE / "us-english/names-left-out")
    tool(tree, "delta-consts.py", "enus")
    said = tool(tree, "delta-dict.py", "build", EVV_LANG_DIR=str(module))
    if " 0 rewritten, 0 added, 0 split off" not in said:
        fail(f"delta-dict.py did more than leave names out:\n{said[-2000:]}")


def turkish(tree: Path) -> None:
    """The Finnish module copied under the tag of Turkish, and changed."""
    finnish, module = tree / "lang/fifi", tree / "lang" / TURKISH
    for file in finnish.rglob("*"):
        if file.is_file():
            copy = module / file.relative_to(finnish).as_posix().replace("fifi", TURKISH)
            copy.parent.mkdir(parents=True, exist_ok=True)
            copy.write_bytes(file.read_bytes().replace(b"fifi", TURKISH.encode()))
    named = module / f"delta_lang_{TURKISH}.c"
    named.write_text(named.read_text().replace('    "Finnish",\n', '    "Turkish",\n'))
    change(tree, HERE / "turkish/changes.patch")
    for rules in (HERE / "turkish").glob("*.up"):
        shutil.copy(rules, module / "rules")
        leaves_well(rules)
    tool(tree, "module/settings.py", "write", TURKISH)
    tool(tree, "module/link.py", "write", TURKISH)
    tool(tree, "rules/consts.py", TURKISH)


def leaves_well(rules: Path) -> None:
    """An ordinary rule that leaves by `answer` spoils the machine's stack: after some messages the engine stops."""
    rule, bare = "", False
    for number, line in enumerate(rules.read_text(encoding="utf-8").splitlines(), 1):
        words = line.split()
        if line.startswith("rule "):
            rule, bare = words[1], False
        elif words == ["bare"]:
            bare = True
        elif rule and not bare and words[:1] == ["answer"]:
            fail(f"{rules.name}:{number}: {rule} is an ordinary rule: it leaves by match or give up, not by answer")


def trees(source: Path, work: Path, languages: list[str]) -> dict[str, Path]:
    """The source each language is packed from, with its rules written as C."""
    ibm, eti = [l for l in languages if l in IBM], [l for l in languages if l not in IBM]
    where = {}
    if ibm:
        base = tree_of(source, BASE, ["Makefile", "src", "lang", "tools", "test"], work / "base")
        if "enus" in ibm:
            us_english(base)
        with ThreadPoolExecutor(jobs()) as pool:
            list(pool.map(lambda l: tool(base, "delta-notation.py", "build", EVV_NOTATION_LANG=l), ibm))
        where |= dict.fromkeys(ibm, base)
    if eti:
        later = tree_of(source, LATER, ["Makefile", "include", "src", "tools", *(f"lang/{l}" for l in ETI)], work / "later")
        if TURKISH in eti:
            turkish(later)
        for l in eti:
            tool(later, "rules/entrysig.py", "record", f"lang/{l}")
            tool(later, "rules/notation.py", "build", EVV_NOTATION_LANG=l)
            tool(later, "module/builtindict.py", "write", f"lang/{l}")
        where |= dict.fromkeys(eti, later)
    return where


def told(module: Path, language: str, folder: Path) -> list[Path]:
    """The three files that tell pack.c how long the language's arrays are (see pack.h)."""
    link = (module / f"delta_link_{language}.c").read_text(encoding="latin-1")
    spans = {kind: sorted(set(re.findall(rf"^static const uint8_t ({kind}\d+)\[\]", link, re.M))) for kind in "nd"}
    of = f"{language}_delta_rule"
    masks = f"sizeof {of}_entry / sizeof(delta_rule_fn)" if language in IBM else f"sizeof {of}_argmask / sizeof(uint32_t)"

    def listed(name: str, kind: str) -> str:
        return f"const of_span {name}[] = {{\n" + "".join(f"    {{ {a}, sizeof {a} }},\n" for a in spans[kind]) + "    { 0, 0 },\n};\n"

    def number(name: str, value: str) -> str:
        return f"const unsigned {name} = {value};\n"

    texts = {
        "rules": number("of_rule_code_bytes", f"sizeof {of}_code") + number("of_rule_imm_n", f"sizeof {of}_imm / sizeof(int32_t)")
        + number("of_rule_map_bytes", f"sizeof {of}_map") + number("of_rule_entry_n", f"sizeof {of}_entry / sizeof(delta_rule_fn)")
        + number("of_rule_argmask_n", masks) + number("of_rule_name_n", f"sizeof {of}_entry_name / sizeof(char *)")
        + number("of_rule_sym_n", f"sizeof {of}_sym / sizeof(void *)") + number("of_rule_n", f"sizeof {of}s / sizeof(delta_rule)"),
        "link": number("of_nstmt", f"sizeof {language}_vstmtbl / sizeof(delta_stmt)") + listed("of_variants", "n") + listed("of_deflts", "d"),
        "sets": "".join(f"const of_span of_{a} = {{ {a}, sizeof {a} }};\n" for a in ("set_table", "act_table", "setent_store", "actent_store"))
        + "".join(f"const unsigned char *const *of_{a} = {a};\n" + number(f"of_{a}_n", f"sizeof {a} / sizeof {a}[0]") for a in ("setent_all", "actent_all"))
        + "const char *const *of_lfnames = lfnames;\n" + number("of_lfnames_n", "sizeof lfnames / sizeof lfnames[0]")
        + "const char *of_dictfile = dictfile;\n" + number("of_dictfile_bytes", "sizeof dictfile"),
    }
    files = []
    for name, text in texts.items():
        files.append(folder / f"told_{name}.c")
        files[-1].write_text(f'#include "delta_{name}_{language}.c"\n#include "pack.h"\n{text}')
    return files


def packed(tree: Path, language: str, work: Path, out: Path) -> str:
    module, folder = tree / "lang" / language, work / "programs" / language
    folder.mkdir(parents=True, exist_ok=True)
    flags = ["-O0", "-w", "-std=gnu99", "-fno-strict-aliasing", "-fsigned-char", "-fno-pie", "-Wno-implicit-function-declaration", "-DEVV_ARENA=1", f"-DTAG={language}"]
    headers = [HERE, module, tree / "src"]
    names = ["consts", "authored", "codepoints", "globals", "lang", "rules_none"]
    if language in IBM:
        flags.append("-DBASE=1")
    else:
        headers += [tree / "include", *sorted(p for p in (tree / "src").rglob("*") if p.is_dir())]
        names.append("builtin")
    sources = [*told(module, language, folder), HERE / "pack.c", module / f"eci_ini_{language}.c", *(module / f"delta_{n}_{language}.c" for n in names)]
    program, pack = folder / "pack", out / f"{language}.evl"
    # What the rules call in the engine is not here: only its places in the tables are read, nothing of it is run.
    run([*CC, *flags, *(f"-I{h}" for h in headers), *map(str, sources), "-o", str(program), "-no-pie", "-Wl,--unresolved-symbols=ignore-all"])
    run([str(program), str(pack)])
    return f"{pack} ({pack.stat().st_size} bytes)"


def tables(source: Path, out: Path) -> None:
    """The synthesizer's tables, as crates/auri-eloquence-engine/src/klatt/tables.rs reads them."""
    text = run(["git", "-C", str(source), "show", f"{LATER}:src/klatt/klatt_tables.c"])
    file = b"AURITAB\x01"
    found = re.findall(r"const (int16_t|int32_t) (klatt_\w+)\[(\d+)\] = \{(.*?)\};", text, re.S)
    if [name for _, name, _, _ in found] != [f"klatt_{n}" for n in ("fxl2", "tl_table", "tilt8", "tilt11", "flutter_sine", "EX8", "CO8", "EX11", "CO11")]:
        fail("klatt_tables.c has other tables")
    for kind, name, count, body in found:
        values = [int(v) for v in re.findall(r"-?\d+", body)]
        if len(values) != int(count):
            fail(f"{name} has {len(values)} values, not {count}")
        file += struct.pack(f"<I{len(values)}{'h' if kind == 'int16_t' else 'i'}", len(values), *values)
    (out / "klatt.tables").write_bytes(file)


def jobs() -> int:
    return int(os.environ.get("JOBS") or (os.cpu_count() or 2) // 2 or 1)


def main() -> None:
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    source, work, out = (Path(a).resolve() for a in sys.argv[1:4])
    languages = sys.argv[4:] or LANGUAGES
    if unknown := set(languages) - set(LANGUAGES):
        fail(f"no such language: {', '.join(sorted(unknown))}")
    out.mkdir(parents=True, exist_ok=True)
    tables(source, out)
    where = trees(source, work, languages)
    with ThreadPoolExecutor(jobs()) as pool:
        for line in pool.map(lambda l: packed(where[l], l, work, out), languages):
            print(line)


if __name__ == "__main__":
    main()
