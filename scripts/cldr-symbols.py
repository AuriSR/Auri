#!/usr/bin/env python3
"""Make the Unicode CLDR symbol files of auri-pronounce from the CLDR's annotations.

NVDA speaks emoji and many other characters by the names the Unicode CLDR
gives them for text to speech, from a symbols file of its own for each
language (`cldr.dic`), at the level "none" for English, so that they are
heard whatever the symbol level, and at English's level for every other
language. This makes the same files, for the same languages.

    scripts/cldr-symbols.py --cldr-common <cldr>/common --version 49

<cldr> is a release of https://github.com/unicode-org/cldr (or a
distribution's package of its common directory, such as Debian's
unicode-cldr-core); only common/annotations and common/annotationsDerived
are read.
"""

import argparse
import sys
from pathlib import Path
from xml.etree import ElementTree

#: The CLDR locales each locale of NVDA's is made from: the first's names,
#: then each next one's over them (NVDA's choices). A locale that is not
#: here is its own.
LOCALES = {
    "af_ZA": ("af",),
    "en": ("en_001", "en"),
    "es_CO": ("es_419",),
    "nb_NO": ("no",),
    "nn_NO": ("nn",),
    "pt_BR": ("pt",),
    "pt_PT": ("pt", "pt_PT"),
    "zh_CN": ("zh",),
    "zh_HK": ("zh", "zh_Hant_HK"),
    "zh_TW": ("zh", "zh_Hant"),
}
#: The others NVDA has the CLDR's names of.
OWN = (
    "am ar as be bg bn bs ca ckb cs da de de_CH el es fa fi fr ga gl gu he hi hr hu id is it ja ka kn ko kok ky "
    "lb lt mk ml mn mni my ne nl pa pl ro ru sk sl so sq sr sv ta te th tr uk ur vi"
).split()
LOCALES |= {locale: (locale,) for locale in OWN}

DATA = Path(__file__).resolve().parent.parent / "crates" / "auri-pronounce" / "data" / "locale"


def names(common: Path, locales: tuple[str, ...]) -> dict[str, str]:
    """The text-to-speech name of each character or sequence, without colons (NVDA's rule)."""
    found: dict[str, str] = {}
    for directory in ("annotations", "annotationsDerived"):
        for locale in locales:
            source = common / directory / f"{locale}.xml"
            if not source.is_file():
                sys.exit(f"cldr-symbols: {source} is missing")
            for element in ElementTree.parse(source).iter("annotation"):
                if element.attrib.get("type") == "tts" and element.text:
                    found[element.attrib["cp"]] = element.text.replace(":", "").strip()
    return found


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--cldr-common", type=Path, required=True, help="the CLDR's common directory")
    parser.add_argument("--version", required=True, help="the CLDR release, written into the files, e.g. 49")
    args = parser.parse_args()
    for language, locales in sorted(LOCALES.items()):
        level = "none" if language == "en" else "-"
        found = names(args.cldr_common, locales)
        lines = [
            f"# Unicode CLDR {args.version}: the text-to-speech names of {', '.join(locales)}.",
            "# Made by scripts/cldr-symbols.py; do not edit.",
            "symbols:",
        ]
        # A line that begins with # is a comment to NVDA's reader too: such a symbol is left out, as NVDA leaves it.
        lines += [f"{cp}\t{name}\t{level}" for cp, name in found.items() if not cp.startswith("#") and "\t" not in cp + name]
        (DATA / language).mkdir(parents=True, exist_ok=True)
        (DATA / language / "cldr.dic").write_text("\n".join(lines) + "\n", encoding="utf-8")
        print(f"{language}: {len(lines) - 3} symbols")


if __name__ == "__main__":
    main()
