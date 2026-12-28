# Translating Auri

This page is for everyone who wants to improve Auri's words in their language
or bring a new language to Auri. You do not need to write programs, and you do
not need to build Auri to hear your work.

## What there is

Auri is written in English. Every other language is one file in the folder
[`po/`](https://github.com/whoknowsla/Auri/tree/main/po) of the repository,
named after the language: `po/de.po` for German, `po/pt_BR.po` for the
Portuguese of Brazil. The file holds everything Auri says and shows: roles and
states, messages, the names of keys and commands, the menu, the windows, the
settings with their explanations, and the short words for braille displays.

Turkish was written by the people who make Auri. The other languages came to
Auri in version 1.2.0 in two ways, and the note above each text says which:

- `NVDA`: the text is from NVDA's translation into the language, made by its
  translators. `Orca` and `iso-codes` mark texts from those projects.
- `machine`: the text was translated by a language model and no person who
  speaks the language has read it yet.

So the texts marked `machine` are where your eyes and ears are needed most.
When you have read one and it is good, or you made it good, delete the note.

Texts of NVDA with a mistake in them were corrected, and are marked `machine`
as well. NVDA's translations are under the GNU General Public License, version
2 or later, those of Orca and iso-codes under the GNU Lesser General Public
License, version 2.1 or later. The names of their translators are in the files
of those projects.

What is not in these files: the names of characters and symbols, which come
from NVDA's symbol files of the language; the user guide, which is written in
English and Turkish; and the output of the command line, which is in English.

## Working on a file

The files have gettext's PO format. A program such as
[Poedit](https://poedit.net), Gtranslator or Lokalize opens them, and so does
any text editor. An entry looks like this:

```po
# machine
#. A value of the setting "Speech mode"
#: auri-i18n/src/settings.rs
msgctxt "speech mode"
msgid "off"
msgstr "aus"
```

`msgid` is the English text and `msgstr` yours. A line with `#.` tells you
what the text is for, `#:` names the place in the source, and `msgctxt` tells
apart two texts that are the same word in English and may be two words in your
language. Change only `msgstr`, and the notes that begin with `#` and a space.

An empty `msgstr` is allowed: Auri then says that text in English. So is an
entry you mark as unsure (`#, fuzzy`): it is not used.

## What to keep to

- **The words of NVDA.** People who used NVDA know its words. Its translation
  of your language is in NVDA's repository, in
  `source/locale/LANGUAGE/LC_MESSAGES/nvda.po`. Auri's review cursor is called
  Auri Cursor and its modifier the Auri key; everything else has NVDA's name.
- **Values.** `{name}` stands for something Auri puts in: a name, a number, a
  key. Keep each one exactly as it is written, without translating the word
  between the braces. You may change their order. Leave none out and make none
  up.
- **No endings on a value.** You do not know which word will stand there, so
  no ending of it, and no word beside it, may depend on that. If "from
  {application}" needs a different ending for each name in your language, say
  it another way: "application: {application}".
- **The clock.** Where the English has `{hour12}`, you can write `{hour24}`
  and leave out what stands for morning and afternoon.
- **Numbers.** A text that counts has several forms, `msgstr[0]`, `msgstr[1]`
  and so on. Which number takes which form is said by `Plural-Forms` at the
  top of the file.
- **Access keys.** An underscore stands before the letter that Alt reaches a
  button or a field with: `_Settings`. Put exactly one before a letter of your
  word where the English has one, and never two of the same letter in one
  window.
- **Line breaks.** `\n` is one. Keep as many as there are.
- **Short is better.** Most of these texts are heard hundreds of times a day,
  often at high speed. Roles, states and messages should be as short as your
  language lets them be. Explanations of settings may take the words they need.
- **Braille abbreviations** (`msgctxt "braille"`) stand on displays of 14 to
  40 cells. Use those that readers of your language know, NVDA's where it has
  them.

## Hearing your work

Put the file into the folder `translations` beside Auri's configuration file,
under its own name:

```text
~/.config/auri/translations/de.po
```

Then start Auri again. If Auri does not speak your language yet, choose it
under "Auri language" in the General settings. What the file has goes before
what Auri brought along; what it leaves out stays as it was. So the file can
be the whole one, or only the few entries you work on, with the header.

To find what is wrong in it, run:

```sh
auri config check
```

It names the line and the fault: a value that is missing or not in the English
text, an access key too many, too few forms of a number. An entry with a fault
is not used, and the English text or Auri's own translation is said instead.

Delete the file when your translation has come with a new version of Auri.
Otherwise you go on hearing the old one.

## Sending it

Open a pull request with the changed file, or, if you do not work with Git,
open an [issue](https://github.com/whoknowsla/Auri/issues) and attach the file
to it. Say whether you use a screen reader in this language: what sounds right
to someone who listens to it all day counts most. Write your name into the
first lines of the file if you want it there.

What you send is under Auri's license, the GNU General Public License, version
3 or later.

## A new language

Open an issue and name the language. If you can build Auri, it is three steps:

1. Add a row to `languages!` in `crates/auri-i18n/src/spoken.rs`: the name of
   the variant, NVDA's code of the language, its English name and its own. Add
   Tesseract's code to `tesseract` below it, and the language to
   `right_to_left` if it is written that way.
2. Write `po/CODE.po` with only a header. Copy it from another language and set
   `Language` and `Plural-Forms`; the
   [Unicode list](https://www.unicode.org/cldr/charts/latest/supplemental/language_plural_rules.html)
   shows the rules.
3. Run `AURI_WRITE_CATALOGS=1 cargo test -p auri catalogs`. It fills the file
   with every text that is to be translated.

Add the default braille table to `table_for_language` in
`crates/auri-braille/src/translate.rs`, and the words of buttons that delete,
send or buy to `crates/auri-agent/src/policy_words.rs`, so that
[Auri Agent](agent.md) asks before it presses them.

## For those who change the program

English stands in the source, in `auri-i18n` and in the tables of
`auri-rules`, and it is what a translation is found by. A text is written in
one of these ways:

- `get(language, "No links")`, or `fixed("No links")` where a function has
  that closure.
- `say!(language, "{name} is not responding", name)` for a text with values.
- `count!(language, n, "1 item", "{count} items")` for one that counts.
- `context!("date", "May")` in place of the text, for a word that means
  several things in English.
- A row in one of the tables listed in `crates/auri-i18n/src/template.rs`.

A comment `// Translators: …` in the line above goes into the files.

After you add or change a text, write the files anew and add the Turkish:

```sh
AURI_WRITE_CATALOGS=1 cargo test -p auri catalogs
```

This writes the template `po/auri.pot` from the source, and brings every
language in step with it: new texts are added without a translation, texts that
are gone are removed, and where only a few words changed the old translation
stays, marked as unsure. The same tests without the variable are part of the
usual run. They fail when a file is out of step, when a translation has a
fault, and when Turkish is not complete. The other languages may have gaps.

`build.rs` of `auri-i18n` puts all languages into the program as plain text,
in the order of the English texts. `catalog.rs` splits the one that is spoken
when it is first needed, so a language nobody uses costs no memory.
