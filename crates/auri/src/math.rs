//! What reads formulas for the state owner: MathCAT (`auri-math`), asked
//! with the settings of mathematics.

use auri_control::MathSettings;
use auri_core::{MathReader, MathWords};
use auri_math::{CopyAs, Math, MathError, Preferences, Read};
use futures_util::future::BoxFuture;
use futures_util::FutureExt;
use std::sync::Arc;

#[derive(Default)]
pub struct MathCat(Arc<Math>);

fn preferences(s: &MathSettings) -> Preferences {
    Preferences {
        language: auri_math::language_for(&s.language).into(),
        speech_style: s.speech_style.clone(),
        verbosity: s.speech_verbosity.clone(),
        navigation_mode: s.navigation_mode.clone(),
        navigation_verbosity: s.navigation_verbosity.clone(),
        auto_zoom_out: s.auto_zoom_out,
        braille_code: s.braille_code.clone(),
    }
}

fn words(read: Result<Read, MathError>, preferences: Preferences) -> Option<MathWords> {
    match read {
        Ok(read) => Some(MathWords { speech: read.speech, language: preferences.language, braille: read.braille }),
        Err(error) => {
            // MathCAT's words may hold the formula: what a page says is not kept in the journal.
            let why = if matches!(error, MathError::Engine(_)) { "MathCAT could not read it".into() } else { error.to_string() };
            tracing::debug!(why, "a formula was not read");
            None
        }
    }
}

impl MathReader for MathCat {
    fn read(&self, mathml: Arc<str>, settings: MathSettings) -> BoxFuture<'static, Option<MathWords>> {
        let (math, preferences) = (self.0.clone(), preferences(&settings));
        async move { words(math.read(&mathml, &preferences).await, preferences) }.boxed()
    }

    fn open(&self, mathml: Arc<str>, settings: MathSettings) -> BoxFuture<'static, Option<MathWords>> {
        let (math, preferences) = (self.0.clone(), preferences(&settings));
        async move { words(math.open(&mathml, &preferences).await, preferences) }.boxed()
    }

    fn navigate(&self, command: &'static str, settings: MathSettings) -> BoxFuture<'static, Option<MathWords>> {
        let (math, preferences) = (self.0.clone(), preferences(&settings));
        async move { words(math.navigate(command, &preferences).await, preferences) }.boxed()
    }

    fn copied(&self, settings: MathSettings) -> BoxFuture<'static, Option<String>> {
        let (math, preferences) = (self.0.clone(), preferences(&settings));
        let copy_as = match settings.copy_as.as_str() {
            "LaTeX" => CopyAs::Latex,
            "ASCIIMath" => CopyAs::AsciiMath,
            "Speech" => CopyAs::Speech,
            _ => CopyAs::MathMl,
        };
        async move { math.copied(copy_as, &preferences).await.ok() }.boxed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn every_value_of_the_settings_is_one_mathcat_takes() {
        let reader = MathCat::default();
        let half: Arc<str> = "<math><mfrac><mi>a</mi><mi>b</mi></mfrac></math>".into();
        let base = MathSettings { language: "en".into(), braille_code: "Nemeth".into(), ..Default::default() };
        for spec in auri_config::specs().iter().filter(|s| s.key.starts_with("math.")) {
            let auri_config::Kind::Choice(values) = spec.kind else { continue };
            for value in values.iter().filter(|v| **v != "auto") {
                let mut settings = base.clone();
                let field = match spec.key {
                    "math.language" => &mut settings.language,
                    "math.speech_style" => &mut settings.speech_style,
                    "math.speech_verbosity" => &mut settings.speech_verbosity,
                    "math.navigation_mode" => &mut settings.navigation_mode,
                    "math.navigation_verbosity" => &mut settings.navigation_verbosity,
                    "math.copy_as" => &mut settings.copy_as,
                    "math.braille_code" => &mut settings.braille_code,
                    other => panic!("{other} is not known here"),
                };
                *field = value.to_string();
                let read = reader.read(half.clone(), settings.clone()).await.unwrap_or_else(|| panic!("{}: {value}", spec.key));
                assert!(!read.speech.is_empty() && !read.braille.is_empty(), "{}: {value}: {read:?}", spec.key);
                if spec.key == "math.language" {
                    assert_eq!(read.language, *value);
                }
                if spec.key == "math.copy_as" {
                    reader.open(half.clone(), settings.clone()).await.unwrap();
                    assert!(reader.copied(settings).await.is_some_and(|c| c.contains('a')), "{value}");
                }
            }
        }
    }
}
