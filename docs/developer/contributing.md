# Contributing

This page says how to propose a change and what it is measured against. To
improve Auri's words in your language, read [Translating Auri](translating.md)
instead: it asks for no programming.

## Before you write code

For a fault, open an issue with the version (`auri version`), the desktop and
session type, the application, the keys you pressed, what Auri said and what
you expected. The lines `auri output` prints are what is most useful. Read
them first: they contain what was on your screen.

For something new, open an issue before you write it. Two questions are asked
of every feature:

- What does NVDA do? Read its source, not only its guide. If it has the
  feature, Auri's follows it: the same keys, the same wording, the same order.
- If NVDA has no answer because the thing exists on Linux only, what does Orca
  do?

A change that departs from both needs a reason that a user would accept.

## The change

Branch from `main`. Keep a branch to one subject. Commit subjects follow
[Conventional Commits](https://www.conventionalcommits.org/): a type, an
optional part of the program, and what is different for the user.

```text
fix(browse): a list of links is read to its end
feat(braille): the cursor can blink more slowly
docs(guide): how to choose a voice for each language
```

The body says why. What the code does can be read in the code.

## What the code looks like

- Everything Auri says comes from `auri-i18n`, and is
  [translated](translating.md) from there. A sentence is written whole, with
  places for what varies. Never put a sentence together from translated pieces.
- Handlers of events read first and change state afterwards. See
  [the state owner](architecture.md#the-state-owner).
- A question to another program has a deadline. A queue has a limit.
- What could not be read is not said. Use the silent result, not a message.
- Text from an application is data. It is never used as a format, a path or a
  command, and it does not go into the log.
- `unsafe` is forbidden in the workspace.
- A comment says why, or what surprised somebody. It does not repeat the line
  below it.
- Files stay under about 500 lines.

Run `rustfmt` on files you add. Do not reformat files you only change a line
of: the tree is not formatted throughout, and the difference would hide your
change.

## What comes with it

- **A test that fails without the change.** For most of Auri that is a test in
  the crate, against the tree in memory. See [testing](testing.md) for which
  kind fits.
- **The user guide,** in English and in Turkish, if a user notices the change.
  If you do not write Turkish, say so in the pull request and leave the
  English text in the Turkish page. The build fails when the two do not have
  the same headings.
- **The files in `po/`,** written anew if you added or changed a text, with the
  Turkish if you write it. The other languages are for their translators.
- **This book,** if you changed something a page describes.
- **A line in `CHANGELOG.md`** under "Unreleased", written for users.

Before you open the pull request:

```sh
scripts/check.sh
```

It runs the formatter on new files, Clippy, all tests and the checks of the
documentation. Say in the pull request what you tried by hand, in which
application and on which desktop. If the change is about something you see and
not hear, ask someone who uses a screen reader every day to try it.

## Security

Do not open an issue for a fault that lets somebody read protected text, take
the keyboard or run commands. `SECURITY.md` says how to report it.

## License

Auri is under the GNU General Public License, version 3 or later. What you
contribute is under the same license. Code you take from elsewhere must allow
that, and its origin is named where it is used. NVDA's texts, symbol tables
and tests that Auri uses are named that way.
