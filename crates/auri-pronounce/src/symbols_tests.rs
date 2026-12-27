use super::*;

#[test]
fn nvda_s_files_are_read_whole() {
    for locale in ["en", "tr"] {
        let table = builtin(locale).unwrap();
        assert!(table.complex.len() >= 9, "{locale}: {}", table.complex.len());
        assert!(table.symbols.len() > 150, "{locale}: {}", table.symbols.len());
    }
    let tr = builtin("tr").unwrap();
    let dot = tr.get(". sentence ending").unwrap();
    assert_eq!((dot.replacement.as_deref(), dot.level, dot.preserve), (Some("nokta"), Some(SymbolLevel::All), Some(Preserve::Always)));
    // An empty replacement is one, "-" is none.
    assert_eq!(tr.get("decimal point").unwrap().replacement.as_deref(), Some(""));
    // Escapes of identifiers.
    assert_eq!(tr.get("#").unwrap().replacement.as_deref(), Some("diyez"));
    assert_eq!(tr.get("\t").unwrap().replacement.as_deref(), Some("sekme"));
    assert_eq!(tr.get("\0").unwrap().display_name.as_deref(), Some("null"));
}

#[test]
fn a_user_s_file_is_written_back_as_it_was_read() {
    let text = "symbols:\n\\#\tkare\tsome\n§\tparagraf\t-\talways\t# section sign\n~\tyaklaşık\n";
    let table = SymbolTable::parse(text);
    assert_eq!(table.symbols.len(), 3);
    assert_eq!(table.get("§").unwrap().level, None);
    assert_eq!(table.render(), text);
    assert_eq!(SymbolTable::parse(&table.render()), table);
}

#[test]
fn the_first_source_that_gives_a_field_gives_it() {
    // In NVDA's files a line that starts with "#" is a comment: the symbol is written "\#".
    let user = SymbolTable::parse("symbols:\n\\#\tkare\n");
    let own = builtin("tr").unwrap();
    let english = builtin("en").unwrap();
    let computed = compute(&[&user, &own, &english]);
    let hash = computed.iter().find(|s| s.identifier == "#").unwrap();
    assert_eq!((hash.replacement.as_str(), hash.level), ("kare", SymbolLevel::Some), "the level comes from Turkish's");
    // Complex symbols come first, with their patterns.
    assert!(computed[0].pattern.is_some());
    assert_eq!(SymbolLevel::All.next(), SymbolLevel::None);
    assert_eq!(SymbolLevel::None.next(), SymbolLevel::Some);
}

#[test]
fn of_a_symbol_a_file_has_twice_the_last_line_counts() {
    // NVDA reads its files into dictionaries: the Turkish one names these twice.
    let tr = builtin("tr").unwrap();
    for (identifier, replacement, level) in [("⇐", "gerektirir", SymbolLevel::None), ("،", "virgül", SymbolLevel::Some), ("؛", "Noktalı virgül", SymbolLevel::Some)] {
        let symbol = tr.get(identifier).unwrap();
        assert_eq!((symbol.replacement.as_deref(), symbol.level), (Some(replacement), Some(level)));
        assert_eq!(tr.symbols.iter().filter(|s| s.identifier == identifier).count(), 1);
    }
    // All of the line: what it leaves out is not taken from the first.
    let twice = SymbolTable::parse("complexSymbols:\nx\ta\ny\tb\nx\tc\nsymbols:\n§\tone\tall\talways\n~\ttilde\n§\ttwo\n");
    assert_eq!(twice.complex, [("x".to_string(), "c".to_string()), ("y".to_string(), "b".to_string())]);
    assert_eq!(twice.symbols.iter().map(|s| s.identifier.as_str()).collect::<Vec<_>>(), ["§", "~"]);
    assert_eq!((twice.symbols[0].replacement.as_deref(), twice.symbols[0].level, twice.symbols[0].preserve), (Some("two"), None, None));
}
