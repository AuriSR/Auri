# Auri's documentation

There are two books.

- The user guide, in [English](user-guide/en/SUMMARY.md) and
  [Turkish](user-guide/tr/SUMMARY.md), is for people who use Auri. The program
  contains it as one page and opens it from its Help menu.
- The [developer guide](developer/SUMMARY.md) is for people who change Auri.

Both are Markdown and can be read here. The developer guide can also be built
into a website with [mdBook](https://rust-lang.github.io/mdBook/):

```sh
mdbook build docs/developer      # writes target/book/developer/index.html
```

`python3 scripts/check-docs.py` checks that every page is listed, that every
link leads somewhere, and that the files the developer guide names exist.

## Writing

A page says what Auri does today. Look it up in the code before you write it
down, and put what is missing on the user guide's limitations page.

The user guide exists twice, and the build fails when the two languages do not
have the same headings. The tables of settings and keys in it are written from
the program's own tables; do not edit them by hand
([testing](developer/testing.md#tests-that-keep-a-file) says how).

Write short sentences for someone who listens. Name keys and controls as Auri
says them. Leave out what the reader can already see in the sentence before.
