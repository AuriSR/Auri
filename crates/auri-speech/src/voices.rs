//! The voices of a synthesizer, as the speech server lists them and as
//! they are chosen from.

/// One voice of a synthesizer, as the speech server lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceInfo {
    pub name: String,
    pub language: String,
    pub variant: String,
}

/// What a synthesizer's voices are chosen from: its voices, and the variants
/// that those which have variants can be spoken in. eSpeak NG has a hundred
/// variants of each of its voices, and the speech server lists every pair
/// as a voice of its own ("Turkish+Alex"): fifteen thousand entries for a
/// hundred and forty voices.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VoiceChoice {
    /// The voices, in the order they are listed in.
    pub voices: Vec<VoiceInfo>,
    /// For each voice, whether it can be spoken in the variants.
    pub varied: Vec<bool>,
    /// The variants, by name.
    pub variants: Vec<String>,
}

/// The name a voice is set with when it is spoken in a variant, as the
/// speech server lists the pair.
pub fn varied_name(voice: &str, variant: &str) -> String {
    format!("{voice}+{variant}")
}

/// The voices of a list with the variants taken out of it. An entry is a
/// voice in a variant when it names its variant, ends in it, and the voice
/// without it is listed too; every other entry is a voice.
pub fn by_variant(listed: Vec<VoiceInfo>) -> VoiceChoice {
    let names: std::collections::HashSet<&str> = listed.iter().map(|v| v.name.as_str()).collect();
    let base_of = |v: &VoiceInfo| -> Option<usize> {
        if v.variant.is_empty() || v.variant == "none" {
            return None;
        }
        let base = v.name.strip_suffix(v.variant.as_str())?.strip_suffix('+')?;
        (!base.is_empty() && names.contains(base)).then_some(base.len())
    };
    let bases: Vec<Option<usize>> = listed.iter().map(base_of).collect();
    let mut varied: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut variants: Vec<&str> = Vec::new();
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for (v, base) in listed.iter().zip(&bases) {
        if let Some(length) = base {
            varied.insert(&v.name[..*length]);
            if seen.insert(v.variant.as_str()) {
                variants.push(v.variant.as_str());
            }
        }
    }
    variants.sort_by_key(|v| v.to_lowercase());
    let variants: Vec<String> = variants.into_iter().map(str::to_string).collect();
    let has: Vec<bool> = listed.iter().zip(&bases).filter(|(_, base)| base.is_none()).map(|(v, _)| varied.contains(v.name.as_str())).collect();
    let voices = listed.iter().zip(&bases).filter(|(_, base)| base.is_none()).map(|(v, _)| v.clone()).collect();
    VoiceChoice { voices, varied: has, variants }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(name: &str, language: &str, variant: &str) -> VoiceInfo {
        VoiceInfo { name: name.into(), language: language.into(), variant: variant.into() }
    }

    #[test]
    fn the_variants_of_the_voices_are_taken_out_of_the_list_of_voices() {
        let listed = vec![
            voice("Afrikaans", "af", "none"),
            voice("Afrikaans+max", "af", "max"),
            voice("Afrikaans+Alex", "af", "Alex"),
            voice("Cherokee ", "chr", "none"),
            voice("Cherokee +Alex", "chr", "Alex"),
            voice("Turkish", "tr", "none"),
            voice("Turkish+Alex", "tr", "Alex"),
            voice("Turkish+max", "tr", "max"),
            // No voice without the variant is listed: a voice of its own.
            voice("Robot+deep", "en", "deep"),
            // A voice that names a variant it does not end in.
            voice("Anna", "de", "female1"),
            voice("mbrola-tr1", "tr", ""),
        ];
        let choice = by_variant(listed);
        assert_eq!(
            choice.voices.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(),
            ["Afrikaans", "Cherokee ", "Turkish", "Robot+deep", "Anna", "mbrola-tr1"]
        );
        assert_eq!(choice.varied, [true, true, true, false, false, false]);
        assert_eq!(choice.variants, ["Alex", "max"]);
        assert_eq!(by_variant(Vec::new()), VoiceChoice::default());
    }
}
