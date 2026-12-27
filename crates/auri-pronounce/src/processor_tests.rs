use super::*;
use crate::symbols::{builtin, cldr, compute, english_supplement, SymbolTable};

/// NVDA's way: one pattern of all the symbols. What the processor finds is held against it.
struct OnePattern {
    regex: Regex,
    simple: HashMap<String, Computed>,
    complex: Vec<(usize, Computed)>,
}

impl OnePattern {
    fn new(symbols: Vec<Computed>) -> OnePattern {
        let escaped = |c: char| if c.is_alphanumeric() { c.to_string() } else { format!("\\x{{{:x}}}", c as u32) };
        let (complex, simple): (Vec<Computed>, Vec<Computed>) = symbols.into_iter().partition(|s| s.pattern.is_some());
        let class: String = simple.iter().filter(|s| s.identifier.chars().count() == 1).flat_map(|s| s.identifier.chars()).map(escaped).collect();
        let mut multi: Vec<&str> = simple.iter().map(|s| s.identifier.as_str()).filter(|i| i.chars().count() > 1).collect();
        multi.sort_by_key(|i| std::cmp::Reverse(i.chars().count()));
        let mut patterns: Vec<String> = complex.iter().enumerate().map(|(i, s)| format!("(?P<c{i}>{})", as_python(s.pattern.as_deref().unwrap()))).collect();
        patterns.push(as_python("(?P<rstripSpace>  +$)"));
        patterns.push(format!("(?P<repeated>(?P<repTmp>[{class}])(?P=repTmp){{3,}})"));
        let several: String = multi.iter().map(|m| m.chars().map(escaped).collect::<String>() + "|").collect();
        patterns.push(format!("(?P<simple>{several}[{class}])"));
        let regex = Regex::new(&patterns.join("|")).unwrap();
        let names: Vec<Option<String>> = regex.capture_names().map(|n| n.map(str::to_string)).collect();
        let group = |i: usize| names.iter().position(|n| n.as_deref() == Some(&format!("c{i}"))).unwrap();
        let complex = complex.into_iter().enumerate().map(|(i, s)| (group(i), s)).collect();
        OnePattern { regex, simple: simple.into_iter().map(|s| (s.identifier.clone(), s)).collect(), complex }
    }

    fn process(&self, text: &str, level: SymbolLevel) -> String {
        let mut out = String::new();
        let mut last = 0;
        for caps in self.regex.captures_iter(text) {
            let caps = caps.unwrap();
            let whole = caps.get(0).unwrap();
            out.push_str(&text[last..whole.start()]);
            out.push_str(&self.replace(&caps, whole.as_str(), level));
            last = whole.end();
        }
        out + &text[last..]
    }

    fn replace(&self, caps: &Captures<'_>, text: &str, level: SymbolLevel) -> String {
        if caps.name("rstripSpace").is_some() {
            return String::new();
        }
        if caps.name("repeated").is_some() {
            let symbol = &self.simple[&text[..text.chars().next().unwrap().len_utf8()]];
            return match symbol.preserve {
                _ if level >= symbol.level => format!("  {} {} ", text.chars().count(), symbol.replacement),
                Preserve::Always | Preserve::NoRep => text.to_string(),
                Preserve::Never => " ".to_string(),
            };
        }
        let (symbol, replacement) = match self.complex.iter().find(|(index, _)| caps.get(*index).is_some()) {
            Some((index, symbol)) => (symbol, groups_replaced(caps, *index, &symbol.replacement)),
            None => (&self.simple[text], self.simple[text].replacement.clone()),
        };
        let kept = symbol.preserve == Preserve::Always || (symbol.preserve == Preserve::NoRep && level < symbol.level);
        let suffix = if kept { text } else { " " };
        if level >= symbol.level && !replacement.is_empty() {
            format!(" {replacement}{suffix}")
        } else {
            suffix.to_string()
        }
    }
}

fn symbols(locale: &str) -> Vec<Computed> {
    // A user's symbols of several characters, one the beginning of another, and letters among them.
    let user = SymbolTable::parse("symbols:\n->\tarrow\tsome\n->>\tlong arrow\tmost\talways\nkm\tkilometres\tnone\n...\tellipsis\tall\tnorep\nz\tzed\tall\n");
    let (own, english) = (builtin(locale).unwrap(), builtin("en").unwrap());
    compute(&[&user, &own, &cldr(locale).unwrap(), &english, &cldr("en").unwrap(), &english_supplement()])
}

/// Numbers that are the same every time (a linear congruential generator).
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % n
    }
}

const LEVELS: [SymbolLevel; 5] = [SymbolLevel::None, SymbolLevel::Some, SymbolLevel::Most, SymbolLevel::All, SymbolLevel::Char];

/// Both ways for a language, and its simple symbols.
fn both(locale: &str) -> (SymbolProcessor, OnePattern, Vec<String>) {
    let all = symbols(locale);
    let simple = all.iter().filter(|s| s.pattern.is_none()).map(|s| s.identifier.clone()).collect();
    (SymbolProcessor::new(all.clone()).unwrap(), OnePattern::new(all), simple)
}

/// Each symbol among letters, by itself and four times, and texts where the two ways could part.
fn the_same_for_each_symbol(locale: &str) {
    let (new, old, simple) = both(locale);
    for text in [
        "", " ", "   ", "a", "Merhaba, dünya!  ", "\"Really?\" (yes...) -5 £-3.50 10.5 .5 it's rock 'n' roll", "a....b.....c", "----", "---", "a->b->>c->>>",
        "zzzz zzz km 5km kmm", "wait; then: go. End", "👋🏽👋👋👋👋👋🏽", "🏳\u{200d}🌈🏳", "🇹🇷🇹🇷🇹", "1\u{20e3}#\u{20e3}", "x  \n", "....  ", "é!’)", "!!!!)", "?!?!?!?!",
    ] {
        for level in LEVELS {
            assert_eq!(new.process(text, level), old.process(text, level), "{locale} {level:?} {text:?}");
        }
    }
    for some in simple.chunks(25) {
        let text: String = some.iter().map(|symbol| format!("a{symbol}b {symbol} {}x", symbol.repeat(4))).collect();
        assert_eq!(new.process(&text, SymbolLevel::All), old.process(&text, SymbolLevel::All), "{locale} {some:?}");
    }
}

/// Texts of whatever comes together.
fn the_same_for_any_text(locale: &str, seed: u64) {
    let (new, old, simple) = both(locale);
    let common = [" ", "  ", "a", "word", "7", ".", ",", "-", "'", "\"", "!", "?", ":", ";", "(", ")", "$", "\n", "\u{200d}", "\u{20e3}", "🏽", "ş", "->"];
    let mut numbers = Numbers(seed);
    for _ in 0..750 {
        let mut text = String::new();
        for _ in 0..numbers.below(12) + 1 {
            let piece = if numbers.below(3) == 0 { simple[numbers.below(simple.len())].as_str() } else { common[numbers.below(common.len())] };
            text.push_str(&piece.repeat(if numbers.below(5) == 0 { numbers.below(6) } else { 1 }));
        }
        let level = LEVELS[numbers.below(LEVELS.len())];
        assert_eq!(new.process(&text, level), old.process(&text, level), "{locale} {level:?} {text:?}");
    }
}

#[test]
fn a_pattern_that_matches_between_two_characters_does_not_end_the_search() {
    let table = SymbolTable::parse("complexSymbols:\nmeets\t(?<=x)(?=y)\nend\t(?<=b)\\.\nsymbols:\nmeets\tmeets\tnone\nend\tdot\tnone\n,\tcomma\tnone\n");
    let (new, old) = (SymbolProcessor::new(compute(&[&table])).unwrap(), OnePattern::new(compute(&[&table])));
    assert_eq!(new.process("xy, ab. xy", SymbolLevel::Some), "x meets y comma  ab dot  x meets y");
    for text in ["xy", "xyxy", "x", "ab.xy,", ",xy", "xy  "] {
        assert_eq!(new.process(text, SymbolLevel::Some), old.process(text, SymbolLevel::Some), "{text:?}");
    }
}

#[test]
fn each_english_symbol_is_found_as_one_pattern_of_all_finds_it() {
    the_same_for_each_symbol("en");
}

#[test]
fn each_turkish_symbol_is_found_as_one_pattern_of_all_finds_it() {
    the_same_for_each_symbol("tr");
}

#[test]
fn symbols_are_found_in_any_text_as_one_pattern_of_all_finds_them() {
    the_same_for_any_text("en", 7);
}

#[test]
fn symbols_are_found_in_any_turkish_text_as_one_pattern_of_all_finds_them() {
    the_same_for_any_text("tr", 11);
}

#[test]
fn a_pattern_finds_what_python_finds_with_it() {
    let table = builtin("en").unwrap();
    let processor = SymbolProcessor::new(compute(&[&table])).unwrap();
    // A mark written onto a letter is no word character: the apostrophe after it is not in a word, the dash is a minus.
    assert_eq!(processor.process("e\u{301}'s", SymbolLevel::Some), "e\u{301} s");
    assert_eq!(processor.process("it's", SymbolLevel::Some), "it's");
    assert_eq!(processor.process("e\u{301}-5", SymbolLevel::Some), "e\u{301} minus 5");
    // The blanks at the end of a text go also where a line break ends it.
    assert_eq!(processor.process("end   \n", SymbolLevel::Some), "end ");
    assert_eq!(as_python(r"[$£]\$\w[^\W_]$"), r"[$£]\$[\p{L}\p{N}_][^[^\p{L}\p{N}_]_](?=\n?\z)");
    // A bracket that closes where a class opens is one of its characters.
    assert_eq!(as_python(r"[]$]$[^]\w]"), r"[\]$](?=\n?\z)[^\][\p{L}\p{N}_]]");
    assert!(Regex::new(&as_python(r"[]$]$[^]\w]")).is_ok());
}
