use super::*;
use crate::Language::{English, Turkish};

#[test]
fn a_text_is_said_in_the_language_and_in_english_where_the_language_has_none() {
    assert_eq!(get(English, "Browse mode"), "Browse mode");
    assert_eq!(get(Turkish, "Browse mode"), "Tarama kipi");
    assert_eq!(get(Turkish, "Nobody translated this"), "Nobody translated this");
    assert_eq!(translated(Turkish, "What an add-on says"), "What an add-on says");
}

#[test]
fn a_context_tells_apart_what_is_one_word_in_english_and_is_never_said() {
    assert_eq!(get(English, crate::context!("date", "May")), "May");
    assert_eq!(get(Turkish, crate::context!("date", "May")), "Mayıs");
    assert_eq!(get(Turkish, crate::context!("no such context", "May")), "May");
    assert_eq!((get_in(English, "key", "Tab"), get_in(Turkish, "key", "Tab")), ("Tab", "sekme"));
}

#[test]
fn values_are_put_in_once_and_text_from_an_application_is_not_a_format() {
    assert_eq!(filled("{name} on, {name}", &[("name", &"{name} {other}")]), "{name} {other} on, {name} {other}");
    assert_eq!(filled("a } b { c {unknown} {}", &[("name", &1)]), "a } b { c {unknown} {}");
    assert_eq!(filled("{{name}", &[("name", &"x")]), "{x");
}

#[test]
fn a_count_has_the_form_the_language_needs() {
    let deleted = |language, count: i32| crate::count!(language, count, "1 character deleted", "{count} characters deleted");
    assert_eq!((deleted(English, 1), deleted(English, 0), deleted(English, 7)), ("1 character deleted".into(), "0 characters deleted".into(), "7 characters deleted".into()));
    assert_eq!((deleted(Turkish, 1), deleted(Turkish, 7)), ("1 karakter silindi".into(), "7 karakter silindi".into()));
}

#[test]
fn the_rule_for_numbers_is_read_as_catalogs_write_it() {
    let forms = |rule: &str, numbers: &[u64]| {
        let plurals = Plurals::parse(rule).expect("the rule can be read");
        numbers.iter().map(|n| plurals.form(*n)).collect::<Vec<_>>()
    };
    assert_eq!(forms("nplurals=2; plural=(n != 1);", &[0, 1, 2]), [1, 0, 1]);
    assert_eq!(forms("nplurals=2; plural=n>1;", &[0, 1, 2]), [0, 0, 1]);
    assert_eq!(forms("nplurals=1; plural=0;", &[0, 1, 2]), [0, 0, 0]);
    let russian = "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);";
    assert_eq!(forms(russian, &[1, 2, 5, 11, 12, 21, 22, 25, 101, 111]), [0, 1, 2, 2, 2, 0, 1, 2, 0, 2]);
    let arabic = "nplurals=6; plural=n==0 ? 0 : n==1 ? 1 : n==2 ? 2 : n%100>=3 && n%100<=10 ? 3 : n%100>=11 ? 4 : 5;";
    assert_eq!(forms(arabic, &[0, 1, 2, 3, 11, 100, 102, 103]), [0, 1, 2, 3, 4, 5, 5, 3]);
    // One that names a form the language does not have, or divides by nothing, is harmless.
    assert_eq!(forms("nplurals=2; plural=n;", &[9]), [1]);
    assert_eq!(forms("nplurals=2; plural=n%0;", &[9]), [0]);
    for broken in ["", "nplurals=2;", "nplurals=0; plural=0;", "nplurals=2; plural=(n;", "nplurals=2; plural=m;", "nplurals=2; plural=n n;"] {
        assert_eq!(Plurals::parse(broken), None, "{broken}");
    }
    assert_eq!(Plurals::parse(&format!("nplurals=2; plural={}n{};", "(".repeat(5000), ")".repeat(5000))), None);
}

const FILE: &str = r##"# Somebody <somebody@example.org>
msgid ""
msgstr ""
"Language: tr\n"
"Plural-Forms: nplurals=2; plural=(n != 1);\n"

#. Said when it starts.
#: auri-i18n/src/wording.rs
msgid "Auri ready"
msgstr "Auri \"burada\""

# not sure
#, fuzzy
msgid "Auri exiting"
msgstr "belki"

msgctxt "date"
msgid "May"
msgstr ""
"Ma"
"yıs"

msgid "{name} is not responding"
msgstr "yanıt vermiyor"

msgid "Yes"
msgstr "{answer}"

msgid "_Send"
msgstr "Gönder"

msgid "1 character deleted"
msgid_plural "{count} characters deleted"
msgstr[0] "bir karakter silindi"
msgstr[1] "{count} karakter silindi"

#~ msgid "gone"
#~ msgstr "gitti"
"##;

#[test]
fn a_catalog_is_read_and_written_as_it_was() {
    let catalog = po::parse(FILE).expect("it can be read");
    assert_eq!(catalog.entries.len(), 7);
    assert_eq!(catalog.field("Plural-Forms"), Some("nplurals=2; plural=(n != 1);"));
    assert_eq!(catalog.entries[0].translations, ["Auri \"burada\""]);
    assert_eq!(catalog.entries[0].explained, ["Said when it starts."]);
    assert!(catalog.entries[1].fuzzy && catalog.entries[1].notes == ["not sure"]);
    assert_eq!((catalog.entries[2].key().as_str(), catalog.entries[2].translations[0].as_str()), ("date\u{4}May", "Mayıs"));
    let again = po::parse(&po::write(&catalog)).expect("what is written can be read");
    let texts = |c: &po::Catalog| c.entries.iter().map(|e| (e.key(), e.translations.clone(), e.notes.clone(), e.fuzzy)).collect::<Vec<_>>();
    assert_eq!(texts(&again), texts(&catalog));
    assert_eq!(po::write(&again), po::write(&catalog));
    assert!(po::parse("msgid \"a\"\nmsgid \"b\"\n\n").is_err_and(|e| e.contains("line 3")));
    assert!(po::parse("msgid a\n").is_err());
}

#[test]
fn a_translator_hears_the_own_file_and_is_told_what_is_wrong_in_it() {
    let (plurals, texts, faults) = from_source(FILE, Turkish);
    assert_eq!(plurals.forms, 2);
    assert_eq!(texts.get("Auri ready").map(String::as_str), Some("Auri \"burada\""));
    assert_eq!(texts.get("1 character deleted").map(String::as_str), Some("bir karakter silindi\u{1}{count} karakter silindi"));
    // What is unsure is not said, and neither is what would lose a value or make one up.
    assert!(["Auri exiting", "{name} is not responding", "Yes", "_Send"].iter().all(|key| !texts.contains_key(*key)));
    assert_eq!(faults.len(), 3, "{faults:?}");
    assert!(faults[0].ends_with("{name} is missing") && faults[1].contains("{answer} is not in the English text") && faults[2].contains("one _"));
    let (_, texts, faults) = from_source("this is no catalog", Turkish);
    assert!(texts.is_empty() && faults.len() == 1);
    let folder = std::env::temp_dir().join(format!("auri-translations-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("tr.po"), FILE).unwrap();
    assert!(read_own(&folder, Turkish).is_some_and(|(_, texts, _)| texts.len() == 3));
    assert!(read_own(&folder, English).is_none());
    std::fs::write(folder.join("xx.po"), FILE).unwrap();
    std::fs::write(folder.join("notes.txt"), "no catalog").unwrap();
    let told = super::faults(&folder);
    assert_eq!(told.iter().map(|(path, faults)| (path.file_name().unwrap().to_str().unwrap(), faults.len())).collect::<Vec<_>>(), [("tr.po", 3), ("xx.po", 1)]);
    assert!(super::faults(&folder.join("missing")).is_empty());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn the_hour_may_be_said_by_either_clock() {
    let entry = |translation: &str| po::Entry { text: "{hour12}:{minute} PM".into(), translations: vec![translation.into()], ..Default::default() };
    assert_eq!(entry("{hour24}:{minute}").fault(1), None);
    assert_eq!(entry("{hour12}.{minute}").fault(1), None);
    assert!(entry("{minute}").fault(1).is_some() && entry("{hour24}").fault(1).is_some());
}

#[test]
fn every_language_is_built_in_under_its_code() {
    for language in Language::ALL.into_iter().filter(|l| *l != English) {
        assert!(texts(language).is_some(), "{language:?} has no file in po/, or its Plural-Forms cannot be read");
    }
    assert_eq!(BUILT.len(), Language::ALL.len() - 1, "a file in po/ has no row in spoken.rs");
}

#[test]
fn the_language_of_a_session_is_known_by_its_locale() {
    let of = |locale| Language::from_locale(locale).map(Language::code);
    assert_eq!(of("tr_TR.UTF-8"), Some("tr"));
    assert_eq!(of("de_AT@euro"), Some("de"));
    assert_eq!((of("pt_BR.UTF-8"), of("pt-br"), of("pt"), of("pt_AO")), (Some("pt_BR"), Some("pt_BR"), Some("pt_PT"), Some("pt_PT")));
    assert_eq!((of("zh_CN.GB18030"), of("zh_HK"), of("zh-Hant-TW"), of("zh")), (Some("zh_CN"), Some("zh_TW"), Some("zh_TW"), Some("zh_CN")));
    assert_eq!((of("nn_NO"), of("no"), of("nb_NO.UTF-8")), (Some("nb_NO"), Some("nb_NO"), Some("nb_NO")));
    assert_eq!((of("C.UTF-8"), of("POSIX"), of("eo"), of("")), (None, None, None, None));
}

#[test]
fn a_language_is_named_so_that_its_speakers_find_it() {
    assert_eq!(English.named_in(English), "English");
    assert_eq!(Turkish.named_in(English), "Turkish (Türkçe)");
    assert_eq!(English.named_in(Turkish), "İngilizce (English)");
}
