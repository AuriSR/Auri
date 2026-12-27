use super::*;

fn entry(pattern: &str, replacement: &str, kind: EntryKind, case_sensitive: bool) -> Dictionary {
    Dictionary::new(vec![Entry { pattern: pattern.into(), replacement: replacement.into(), comment: String::new(), case_sensitive, kind }])
}

#[test]
fn every_kind_matches_as_nvda_s_does() {
    assert_eq!(entry("cat", "dog", EntryKind::Anywhere, true).apply("cat concatenate"), "dog condogenate");
    assert_eq!(entry("cat", "dog", EntryKind::WholeWord, true).apply("cat concatenate cat."), "dog concatenate dog.");
    assert_eq!(entry("cat", "dog", EntryKind::PartOfWord, true).apply("cat concatenate cats"), "cat condogenate dogs");
    assert_eq!(entry("con", "kon", EntryKind::StartOfWord, true).apply("con concatenate"), "con koncatenate");
    assert_eq!(entry("ate", "8", EntryKind::EndOfWord, true).apply("ate concatenate"), "ate concaten8");
    assert_eq!(entry(r"(\d+)-(\d+)", r"\1 to \2", EntryKind::Regex, true).apply("pages 3-7"), "pages 3 to 7");
    assert_eq!(entry(r"(?P<y>\d{4})", r"year \g<y>", EntryKind::Regex, true).apply("in 1999"), "in year 1999");
    assert_eq!(entry("f?o", "X", EntryKind::Unix, true).apply("foo fxo bar"), "X X bar");
    assert_eq!(entry("[!a]b", "X", EntryKind::Unix, true).apply("ab cb"), "ab X");
    assert_eq!(entry("NVDA", "envida", EntryKind::WholeWord, false).apply("nvda and NVDA"), "envida and envida");
    assert_eq!(entry("NVDA", "envida", EntryKind::WholeWord, true).apply("nvda"), "nvda");
    // Outside a regular expression the replacement is taken as it is written.
    assert_eq!(entry("a", r"\1$1", EntryKind::Anywhere, true).apply("a"), r"\1$1");
}

#[test]
fn a_pattern_that_is_no_pattern_is_kept_and_not_applied() {
    let bad = Entry { pattern: "(".into(), replacement: "x".into(), comment: String::new(), case_sensitive: true, kind: EntryKind::Regex };
    assert!(bad.compile().is_err());
    let d = Dictionary::new(vec![bad]);
    assert_eq!(d.entries().len(), 1);
    assert_eq!(d.apply("(a)"), "(a)");
}

#[test]
fn nvda_s_file_format_is_read_and_written() {
    let text = "#the hash\n#sign\n\\#\thash\t1\t0\n\nNVDA\tenvida\t0\t2\n";
    let d = Dictionary::parse(text);
    assert_eq!(d.entries().len(), 2);
    assert_eq!(d.entries()[0].pattern, "#");
    assert_eq!(d.entries()[0].comment, "the hash sign");
    assert_eq!(d.entries()[1].kind, EntryKind::WholeWord);
    assert!(!d.entries()[1].case_sensitive);
    assert_eq!(Dictionary::parse(&d.render()).entries(), d.entries());
}

#[test]
fn the_built_in_dictionary_speaks_joined_words_apart() {
    let b = builtin();
    assert_eq!(b.apply("camelCase"), "camel Case");
    assert_eq!(b.apply("HTMLParser"), "HTML Parser");
    assert_eq!(b.apply("abc123"), "abc 123");
}

#[test]
fn an_entry_whose_pattern_is_no_pattern_is_left_out_when_a_file_is_read() {
    let d = Dictionary::parse("(\tx\t0\t1\nAda\tCountess\t0\t0\n");
    assert_eq!(d.entries().len(), 1, "the regular expression that does not compile is left out, as NVDA leaves it out");
    assert_eq!(d.apply("Ada"), "Countess");
}

#[test]
fn the_turkish_i_is_matched_as_python_matches_it_when_case_does_not_count() {
    let anywhere = |pattern: &str, case_sensitive: bool| Dictionary::new(vec![Entry { pattern: pattern.into(), replacement: "X".into(), comment: String::new(), case_sensitive, kind: EntryKind::Anywhere }]);
    assert_eq!(anywhere("istanbul", false).apply("İstanbul'da"), "X'da");
    assert_eq!(anywhere("ılık", false).apply("Ilık su"), "X su");
    assert_eq!(anywhere("istanbul", true).apply("İstanbul"), "İstanbul", "where case counts it is another letter");
}

#[test]
fn a_replacement_is_python_s_template() {
    let regex = |pattern: &str, replacement: &str| Entry { pattern: pattern.into(), replacement: replacement.into(), comment: String::new(), case_sensitive: true, kind: EntryKind::Regex };
    // \0 is the character 0, as in Python; made a space when spoken.
    assert_eq!(Dictionary::new(vec![regex(r"(\w+)", r"<\0>")]).apply("a"), "<\0>");
    // A group the pattern has not is refused, as Python refuses it.
    assert!(regex(r"(\w+)", r"\2").compile().is_err());
    assert!(regex(r"(?P<word>\w+)", r"\g<other>").compile().is_err());
    assert!(regex(r"(?P<word>\w+)", r"\g<word> \1").compile().is_ok());
}
