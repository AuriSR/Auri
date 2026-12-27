//! Speech as NVDA sends it between computers: a sequence of strings and of
//! commands, each command a pair of its class name and its fields, as
//! NVDA's serializer writes `[ClassName, {fields}]`. The computer that gets
//! the sequence makes the commands anew from their fields, so a command
//! Auri sends carries every field NVDA reads of it.
//!
//! Auri says text in parts, each in its own language or in the voice's;
//! that is the one command it sends (`LangChangeCommand`). Of what it gets,
//! the language and spelling (`CharacterModeCommand`) are kept; breaks,
//! index marks and changes of pitch, rate and volume are passed by.

use serde_json::{json, Value};

/// One stretch of speech that came from another computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub text: String,
    /// Its language (as Auri writes them, "tr", "en-US"); `None`: the voice's own.
    pub language: Option<String>,
    /// To be spelled, one character after another.
    pub spell: bool,
}

/// NVDA writes a language with an underscore ("en_US"), Auri with a dash.
fn to_nvda(language: &str) -> String {
    language.replace('-', "_")
}

fn from_nvda(language: &str) -> String {
    language.replace('_', "-")
}

/// The sequence for text said in parts, each in a language or in the voice's.
pub fn encode(parts: &[(String, Option<String>)]) -> Vec<Value> {
    let mut sequence = Vec::new();
    let mut current: Option<&str> = None;
    for (text, language) in parts {
        let language = language.as_deref().filter(|l| !l.is_empty());
        if language != current {
            sequence.push(match language {
                Some(l) => json!(["LangChangeCommand", { "lang": to_nvda(l), "isDefault": false }]),
                None => json!(["LangChangeCommand", { "lang": null, "isDefault": true }]),
            });
            current = language;
        }
        if !text.is_empty() {
            sequence.push(Value::String(text.clone()));
        }
    }
    if current.is_some() {
        sequence.push(json!(["LangChangeCommand", { "lang": null, "isDefault": true }]));
    }
    sequence
}

/// The most characters said of one message of another computer: what is
/// past them is left out, so that no computer holds Auri up with its speech.
pub const MAX_SPOKEN: usize = 10_000;
/// The most characters of it spelled, each of which becomes its name.
pub const MAX_SPELLED: usize = 1_000;

/// The parts of a sequence another computer sent, in order; text of one
/// language and one way of saying it is kept together. At most
/// [`MAX_SPOKEN`] characters of it.
pub fn decode(sequence: &[Value]) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    let mut language: Option<String> = None;
    let mut spell = false;
    let mut left = MAX_SPOKEN;
    let mut push = |text: &str, language: &Option<String>, spell: bool| {
        if text.trim().is_empty() {
            return;
        }
        let joins = matches!(parts.last(), Some(last) if last.language == *language && last.spell == spell);
        // The space that joins it counts too.
        let room = left.saturating_sub(usize::from(joins));
        if room == 0 {
            return;
        }
        let text = match text.char_indices().nth(room) {
            Some((end, _)) => &text[..end],
            None => text,
        };
        left -= text.chars().count() + usize::from(joins);
        match parts.last_mut() {
            Some(last) if joins => {
                last.text.push(' ');
                last.text.push_str(text);
            }
            _ => parts.push(Part { text: text.to_string(), language: language.clone(), spell }),
        }
    };
    for item in sequence {
        match item {
            Value::String(text) => push(text, &language, spell),
            Value::Array(pair) => {
                let (Some(name), fields) = (pair.first().and_then(Value::as_str), pair.get(1)) else { continue };
                let field = |n: &str| fields.and_then(|f| f.get(n));
                match name {
                    "LangChangeCommand" => language = field("lang").and_then(Value::as_str).filter(|l| !l.is_empty()).map(from_nvda),
                    "CharacterModeCommand" => spell = field("state").and_then(Value::as_bool).unwrap_or(false),
                    // Said in its place: what the phonemes stand for, when NVDA gives it.
                    "PhonemeCommand" => {
                        if let Some(text) = field("text").and_then(Value::as_str) {
                            push(text, &language, spell);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_in_the_voices_language_is_strings_alone() {
        assert_eq!(encode(&[("Save, button".into(), None)]), vec![json!("Save, button")]);
    }

    #[test]
    fn a_part_in_a_language_of_its_own_is_set_apart_as_nvda_sets_it() {
        let parts = vec![("Read".into(), None), ("Merhaba".into(), Some("tr".into())), ("done".into(), None)];
        assert_eq!(
            encode(&parts),
            vec![
                json!("Read"),
                json!(["LangChangeCommand", {"lang": "tr", "isDefault": false}]),
                json!("Merhaba"),
                json!(["LangChangeCommand", {"lang": null, "isDefault": true}]),
                json!("done"),
            ]
        );
        assert_eq!(encode(&[("Hi".into(), Some("en-US".into()))])[0], json!(["LangChangeCommand", {"lang": "en_US", "isDefault": false}]));
    }

    #[test]
    fn what_nvda_sends_is_read_into_parts() {
        // NVDA reading a capital letter: pitch up, spelled, pitch back.
        let sequence = vec![
            json!("Edit"),
            json!(["PitchCommand", {"_offset": 30, "_multiplier": 1, "isDefault": false}]),
            json!(["CharacterModeCommand", {"state": true, "isDefault": false}]),
            json!("A"),
            json!(["CharacterModeCommand", {"state": false, "isDefault": true}]),
            json!(["LangChangeCommand", {"lang": "tr_TR", "isDefault": false}]),
            json!("şimdi"),
            json!(["IndexCommand", {"index": 3}]),
            json!(["EndUtteranceCommand", {}]),
            json!(["SomethingNew", {"x": 1}]),
            json!(42),
        ];
        assert_eq!(
            decode(&sequence),
            vec![
                Part { text: "Edit".into(), language: None, spell: false },
                Part { text: "A".into(), language: None, spell: true },
                Part { text: "şimdi".into(), language: Some("tr-TR".into()), spell: false },
            ]
        );
    }

    #[test]
    fn no_more_than_so_much_of_one_message_is_said() {
        let long = "!".repeat(1024 * 1024);
        let parts = decode(&[json!(["CharacterModeCommand", {"state": true}]), json!(long)]);
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].text.chars().count(), MAX_SPOKEN);
        assert!(parts[0].spell);
        // Many short strings count as much as one long one, their spaces too.
        let many: Vec<Value> = (0..50_000).map(|_| json!("ab")).collect();
        let parts = decode(&many);
        assert!(parts[0].text.chars().count() <= MAX_SPOKEN, "{}", parts[0].text.len());
        // What is past the end is not said, and characters are never cut in half.
        let parts = decode(&[json!("ş".repeat(MAX_SPOKEN - 1)), json!(["LangChangeCommand", {"lang": "tr"}]), json!("şimdi")]);
        assert_eq!(parts.iter().map(|p| p.text.chars().count()).sum::<usize>(), MAX_SPOKEN);
        assert_eq!(parts[1].text, "ş");
    }

    #[test]
    fn what_auri_sends_reads_back_as_it_was() {
        let parts = vec![("one".into(), Some("de".into())), ("two".into(), None)];
        let back: Vec<(String, Option<String>)> = decode(&encode(&parts)).into_iter().map(|p| (p.text, p.language)).collect();
        assert_eq!(back, parts);
    }
}
