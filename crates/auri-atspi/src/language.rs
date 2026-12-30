//! The language of what an object says, as the browsers give it: the
//! attribute `language` of its text (Chromium and Firefox give the
//! language of the element, inherited from the one around it that names
//! it with `lang`), and otherwise its locale (`Accessible.Locale`, which
//! Firefox gives as the language too, and Chromium as the locale of the
//! program, which is no language of content). Measured with Chromium 157
//! and Firefox: Chromium gives a page that names no language the language
//! of its own interface; Firefox gives none.

use super::*;

impl AtspiProvider {
    /// The language of what `n` says. One question, and a second for an
    /// object without text; `None` when the application names none, or
    /// names the locale of the program.
    pub(in crate::provider) async fn language_of(&self, n: &NodeId) -> AxResult<Option<String>> {
        let path = crate::calls::bus_path(&n.path);
        match self.caller.call::<_, HashMap<String, String>>(&n.app, path, IFACE_TEXT, "GetDefaultAttributes", &()).await {
            Ok(attributes) => {
                if let Some(language) = attributes.get("language").and_then(|l| content_language(l)) {
                    return Ok(Some(language));
                }
            }
            Err(e @ (AxError::Gone | AxError::Unresponsive)) => return Err(e),
            Err(_) => {}
        }
        let locale = self.caller.property(&n.app, path, IFACE_ACCESSIBLE, "Locale").await?;
        let locale = String::try_from(locale).map_err(|e| AxError::Application(e.to_string()))?;
        Ok(content_language(&locale))
    }
}

/// A language tag of content, or `None`: no tag, or the locale a program
/// runs in rather than a language of content (`C`, `POSIX`, `tr_TR.UTF-8`,
/// `en_US@euro`), which Chromium gives objects of no language.
pub(super) fn content_language(locale: &str) -> Option<String> {
    let locale = locale.trim();
    let of_program = locale.eq_ignore_ascii_case("c") || locale.eq_ignore_ascii_case("posix") || locale.contains(['.', '_', '@']);
    let tag = locale.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && locale.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
    // A tag for private use names no language: Firefox says x-western of a page that gives none.
    let private = locale.get(..2).is_some_and(|start| start.eq_ignore_ascii_case("x-"));
    (!locale.is_empty() && !of_program && !private && tag).then(|| locale.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_of_content_is_a_tag_and_not_the_locale_of_the_program() {
        assert_eq!(content_language("en"), Some("en".into()));
        assert_eq!(content_language(" en-US "), Some("en-US".into()));
        assert_eq!(content_language("zh-Hant-TW"), Some("zh-Hant-TW".into()));
        for of_program in ["", "C", "POSIX", "tr_TR.UTF-8", "en_US", "de_DE@euro", "en US", "1x", "x-western", "X-unicode"] {
            assert_eq!(content_language(of_program), None, "{of_program:?}");
        }
    }
}
