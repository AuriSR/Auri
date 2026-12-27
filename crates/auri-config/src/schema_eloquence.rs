//! The settings only Eloquence has, beside the voice settings every
//! synthesizer has: how its voices sound, what it does with a text, and the
//! sound it makes.

use super::{Fixed, Kind, Spec};

const fn spec(key: &'static str, kind: Kind, default: Fixed, description: &'static str) -> Spec {
    Spec { key, kind, default, description }
}

/// Of what each voice has a value of its own: 0 leaves it.
const AROUND: Kind = Kind::Integer { min: -100, max: 100 };

pub(super) const SPECS: &[Spec] = &[
    spec("speech.head_size", AROUND, Fixed::Integer(0), "Eloquence: how large a head the voice sounds like, from -100 (smallest) to 100 (largest). 0: as the voice has it."),
    spec("speech.roughness", AROUND, Fixed::Integer(0), "Eloquence: how rough the voice sounds, from -100 (not at all) to 100. 0: as the voice has it."),
    spec("speech.breathiness", AROUND, Fixed::Integer(0), "Eloquence: how breathy the voice sounds, from -100 (not at all) to 100. 0: as the voice has it."),
    spec("speech.expand_abbreviations", Kind::Bool, Fixed::Bool(false), "Whether Eloquence speaks abbreviations as what they stand for, for example Dr. as doctor."),
    spec("speech.phrase_prediction", Kind::Bool, Fixed::Bool(false), "Whether Eloquence makes pauses of its own between the phrases of a long sentence."),
    spec(
        "speech.shorten_pauses",
        Kind::Choice(&["never", "end", "always"]),
        Fixed::Text("end"),
        "Which pauses Eloquence makes short: none (never), the one at the end of a text that ends in no punctuation mark (end), or those at punctuation marks too (always).",
    ),
    spec(
        "speech.voice_tags",
        Kind::Bool,
        Fixed::Bool(false),
        "Whether a backquote in a text begins one of Eloquence's own commands, which change how it speaks. Otherwise it is a blank.",
    ),
    spec(
        "speech.sample_rate",
        Kind::Choice(&["8000", "11025", "16000", "22050", "32000", "44100", "48000"]),
        Fixed::Text("11025"),
        "How many samples a second Eloquence makes its sound of. 11025 is its own; its voices sound the same above it, unless wideband is on.",
    ),
    spec("speech.wideband", Kind::Bool, Fixed::Bool(false), "Whether Eloquence adds high tones to its voices, where its sample rate is above 11025."),
];
