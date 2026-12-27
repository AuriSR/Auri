//! NVDA's Vision and Privacy settings: the screen curtain, the visual
//! highlight, and the recognition of what is on the screen.

/// The Screen Curtain, as NVDA's Privacy and Security settings have it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenCurtainSettings {
    /// The screen is black from when Auri starts.
    pub enabled: bool,
    /// Auri asks before it makes the screen black.
    pub warn_on_load: bool,
    /// A sound is played as it is made black and shown again.
    pub play_toggle_sounds: bool,
}

/// NVDA's Visual Highlight: frames drawn around where the user is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HighlightSettings {
    /// Frames are drawn.
    pub enabled: bool,
    /// Around the object that has the focus.
    pub focus: bool,
    /// Around the navigator object.
    pub navigator: bool,
    /// Around the browse mode cursor.
    pub browse_mode: bool,
}

/// NVDA's Windows OCR settings, for Tesseract.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OcrSettings {
    /// Tesseract's code of the language; empty: Auri's language.
    pub language: String,
    /// The result is recognized again while it is read.
    pub auto_refresh: bool,
    /// The result is read from start to end as it comes.
    pub auto_say_all: bool,
}

impl Default for HighlightSettings {
    fn default() -> Self {
        HighlightSettings { enabled: false, focus: true, navigator: true, browse_mode: true }
    }
}

impl Default for ScreenCurtainSettings {
    fn default() -> Self {
        ScreenCurtainSettings { enabled: false, warn_on_load: true, play_toggle_sounds: true }
    }
}
