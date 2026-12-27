//! An add-on's manifest, `addon.toml`: what NVDA's `manifest.ini` says of
//! an add-on, and what the add-on asks to be allowed.
//!
//! ```toml
//! id = "clock"
//! name = "Clock"
//! description = "Says the time in words."
//! author = "Someone <someone@example.org>"
//! version = "1.2.0"
//! url = "https://example.org/clock"
//! minimum_auri_version = "0.1.0"
//! api = 1
//! permissions = ["screen"]
//!
//! [locale.tr]
//! name = "Saat"
//! description = "Saati sözcüklerle söyler."
//! ```

use auri_addon::proto::{self, permission};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The name of the manifest in an add-on's directory and in its bundle.
pub const MANIFEST_FILE: &str = "addon.toml";
/// The longest a manifest may be, in bytes.
pub const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
const MAX_NAME: usize = 100;
const MAX_TEXT: usize = 4000;

/// What a manifest says in another language (NVDA's translated manifest).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Translated {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changelog: Option<String>,
}

/// An add-on's manifest.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    /// What names the add-on to Auri and in its files (NVDA's `name`).
    pub id: String,
    /// What it is called to the user (NVDA's `summary`).
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The oldest Auri it runs with (NVDA's `minimumNVDAVersion`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum_auri_version: Option<String>,
    /// The version of the add-on interface it was built for.
    #[serde(default = "first_api")]
    pub api: u32,
    /// What it asks to be allowed: see [`permission`].
    #[serde(default)]
    pub permissions: Vec<String>,
    /// What changed in this version (NVDA's `changelog`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changelog: Option<String>,
    /// The name of its documentation in `doc/<language>/` (NVDA's `docFileName`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    /// Its program is run once when the add-on was installed, and once
    /// before it is removed (NVDA's `installTasks`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub install_tasks: bool,
    /// Its name and description in other languages, by language code.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub locale: BTreeMap<String, Translated>,
}

fn first_api() -> u32 {
    1
}

/// Why a manifest cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ManifestError {
    /// Not TOML, or not a manifest: what the parser said.
    Syntax(String),
    /// A value that cannot be: which, and why.
    Invalid { key: &'static str, why: String },
}

impl std::fmt::Display for ManifestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ManifestError::Syntax(why) => write!(f, "{MANIFEST_FILE} cannot be read: {why}"),
            ManifestError::Invalid { key, why } => write!(f, "{MANIFEST_FILE}: {key} {why}"),
        }
    }
}

impl std::error::Error for ManifestError {}

fn invalid(key: &'static str, why: impl Into<String>) -> ManifestError {
    ManifestError::Invalid { key, why: why.into() }
}

/// A version as its numbers: "1.2.0" is [1, 2, 0]. `None` when it is not
/// one to four numbers joined by dots.
pub fn version_numbers(version: &str) -> Option<Vec<u64>> {
    let parts: Vec<&str> = version.split('.').collect();
    if parts.len() > 4 {
        return None;
    }
    // Digits and nothing else: no sign, no space around them.
    let number = |part: &&str| if part.is_empty() || part.len() > 9 || !part.bytes().all(|b| b.is_ascii_digit()) { None } else { part.parse().ok() };
    parts.iter().map(number).collect()
}

/// The numbers of Auri's own version, which may say more after them
/// ("0.2.0-beta.1" is [0, 2, 0]).
fn auri_numbers(auri: &str) -> Vec<u64> {
    let numbers = auri.split(['-', '+']).next().unwrap_or_default();
    version_numbers(numbers).unwrap_or_default()
}

/// Whether version `a` is older than `b`: number by number, a missing one counting as zero.
pub fn older(a: &[u64], b: &[u64]) -> bool {
    let at = |v: &[u64], i: usize| v.get(i).copied().unwrap_or(0);
    (0..a.len().max(b.len())).map(|i| at(a, i).cmp(&at(b, i))).find(|o| o.is_ne()).is_some_and(|o| o.is_lt())
}

/// A text a person reads, kept from saying more than it should: no control
/// characters but line breaks in a text of several lines, and no longer than `max`.
fn readable(key: &'static str, text: &str, max: usize, lines: bool) -> Result<(), ManifestError> {
    if text.chars().count() > max {
        return Err(invalid(key, format!("is longer than {max} characters")));
    }
    if text.chars().any(|c| c.is_control() && !(lines && c == '\n')) {
        return Err(invalid(key, "holds control characters"));
    }
    Ok(())
}

impl Manifest {
    /// Read a manifest and check it.
    pub fn parse(text: &str) -> Result<Manifest, ManifestError> {
        let manifest: Manifest = toml::from_str(text).map_err(|e| ManifestError::Syntax(e.message().to_string()))?;
        manifest.check()?;
        Ok(manifest)
    }

    /// The manifest as its file.
    pub fn render(&self) -> String {
        toml::to_string(self).unwrap_or_default()
    }

    fn check(&self) -> Result<(), ManifestError> {
        if !proto::is_identifier(&self.id) {
            return Err(invalid("id", "must be lower case letters, digits and hyphens, beginning with a letter, at most 48 characters"));
        }
        if self.name.trim().is_empty() {
            return Err(invalid("name", "is empty"));
        }
        readable("name", &self.name, MAX_NAME, false)?;
        readable("description", &self.description, MAX_TEXT, true)?;
        readable("author", &self.author, MAX_NAME * 2, false)?;
        if version_numbers(&self.version).is_none() {
            return Err(invalid("version", "must be one to four numbers joined by dots, as in 1.2.0"));
        }
        if let Some(url) = &self.url {
            readable("url", url, 500, false)?;
            if !(url.starts_with("https://") || url.starts_with("http://")) {
                return Err(invalid("url", "must begin with https:// or http://"));
            }
        }
        if self.minimum_auri_version.as_deref().is_some_and(|v| version_numbers(v).is_none()) {
            return Err(invalid("minimum_auri_version", "must be numbers joined by dots, as in 0.1.0"));
        }
        if self.api == 0 {
            return Err(invalid("api", "must be 1 or more"));
        }
        for (i, wanted) in self.permissions.iter().enumerate() {
            if !permission::ALL.contains(&wanted.as_str()) {
                return Err(invalid("permissions", format!("names {wanted:?}, which is none of {}", permission::ALL.join(", "))));
            }
            if self.permissions[..i].contains(wanted) {
                return Err(invalid("permissions", format!("names {wanted:?} twice")));
            }
        }
        if let Some(changelog) = &self.changelog {
            readable("changelog", changelog, MAX_TEXT, true)?;
        }
        if let Some(doc) = &self.doc {
            let plain = !doc.is_empty() && doc.len() <= 64 && doc.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) && !doc.starts_with('.');
            if !plain {
                return Err(invalid("doc", "must be a plain file name, as in readme.md"));
            }
        }
        for (language, words) in &self.locale {
            let code = language.len() <= 8 && !language.is_empty() && language.chars().all(|c| c.is_ascii_alphabetic() || c == '_');
            if !code {
                return Err(invalid("locale", format!("names {language:?}, which is no language code")));
            }
            if let Some(name) = &words.name {
                readable("locale", name, MAX_NAME, false)?;
            }
            for text in [&words.description, &words.changelog].into_iter().flatten() {
                readable("locale", text, MAX_TEXT, true)?;
            }
        }
        Ok(())
    }

    fn translated(&self, language: &str) -> Option<&Translated> {
        self.locale.get(language)
    }

    /// What the add-on is called, in `language` when the manifest says it in it.
    pub fn name_in(&self, language: &str) -> &str {
        self.translated(language).and_then(|t| t.name.as_deref()).filter(|n| !n.trim().is_empty()).unwrap_or(&self.name)
    }

    /// What the add-on does, in `language` when the manifest says it in it.
    pub fn description_in(&self, language: &str) -> &str {
        self.translated(language).and_then(|t| t.description.as_deref()).unwrap_or(&self.description)
    }

    /// What changed in this version, in `language` when the manifest says it in it.
    pub fn changelog_in(&self, language: &str) -> Option<&str> {
        self.translated(language).and_then(|t| t.changelog.as_deref()).or(self.changelog.as_deref())
    }

    /// Whether the add-on asks for `permission`.
    pub fn allows(&self, permission: &str) -> bool {
        // What needs no permission is named by an empty one.
        permission.is_empty() || self.permissions.iter().any(|p| p == permission)
    }
}

/// Whether an add-on can run in this Auri (NVDA's compatibility of an add-on).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Compatibility {
    Compatible,
    /// It needs an Auri at least this new (NVDA: "An updated version of NVDA is required").
    NeedsNewerAuri { minimum: String },
    /// It was built for an add-on interface newer than this Auri's.
    NeedsNewerInterface { api: u32 },
    /// It was built for an add-on interface this Auri no longer speaks
    /// (NVDA: "An updated version of this add-on is required").
    TooOld { api: u32 },
    /// It brings no program for this computer's processor.
    NoProgram { processor: String },
}

impl Compatibility {
    pub fn is_compatible(&self) -> bool {
        *self == Compatibility::Compatible
    }
}

impl Manifest {
    /// Whether the add-on runs in the Auri of version `auri`; `has_program`:
    /// it brings a program for this computer.
    pub fn compatibility(&self, auri: &str, has_program: bool) -> Compatibility {
        let current = auri_numbers(auri);
        if let Some(minimum) = self.minimum_auri_version.as_deref() {
            if version_numbers(minimum).is_some_and(|m| older(&current, &m)) {
                return Compatibility::NeedsNewerAuri { minimum: minimum.to_string() };
            }
        }
        if self.api > proto::API {
            return Compatibility::NeedsNewerInterface { api: self.api };
        }
        if self.api < proto::API_BACK_COMPAT_TO {
            return Compatibility::TooOld { api: self.api };
        }
        if !has_program {
            return Compatibility::NoProgram { processor: std::env::consts::ARCH.to_string() };
        }
        Compatibility::Compatible
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLOCK: &str = r#"
id = "clock"
name = "Clock"
description = "Says the time in words."
author = "Someone <someone@example.org>"
version = "1.2.0"
url = "https://example.org/clock"
minimum_auri_version = "0.1.0"
permissions = ["screen", "speech"]
doc = "readme.md"

[locale.tr]
name = "Saat"
description = "Saati sözcüklerle söyler."
"#;

    #[test]
    fn a_manifest_is_read_checked_and_written_back() {
        let m = Manifest::parse(CLOCK).expect("a manifest");
        assert_eq!((m.id.as_str(), m.api, m.version.as_str()), ("clock", 1, "1.2.0"));
        assert_eq!((m.name_in("en"), m.name_in("tr"), m.name_in("de")), ("Clock", "Saat", "Clock"));
        assert_eq!(m.description_in("tr"), "Saati sözcüklerle söyler.");
        assert_eq!(m.changelog_in("tr"), None);
        assert!(m.allows("screen") && !m.allows("clipboard"));
        assert_eq!(Manifest::parse(&m.render()).expect("written back"), m);
        // The least a manifest holds.
        let least = Manifest::parse("id = \"a\"\nname = \"A\"\nversion = \"1\"").expect("the least");
        assert!(least.permissions.is_empty() && least.url.is_none());
    }

    #[test]
    fn what_cannot_be_is_refused_by_its_key() {
        let with = |from: &str, to: &str| Manifest::parse(&CLOCK.replace(from, to));
        let key = |r: Result<Manifest, ManifestError>| match r {
            Err(ManifestError::Invalid { key, .. }) => key,
            other => panic!("{other:?}"),
        };
        assert_eq!(key(with("id = \"clock\"", "id = \"../clock\"")), "id");
        assert_eq!(key(with("id = \"clock\"", "id = \"Clock\"")), "id");
        assert_eq!(key(with("name = \"Clock\"", "name = \" \"")), "name");
        assert_eq!(key(with("name = \"Clock\"", "name = \"a\\u001bb\"")), "name");
        assert_eq!(key(with("version = \"1.2.0\"", "version = \"1.2-beta\"")), "version");
        assert_eq!(key(with("https://example.org/clock", "javascript:alert(1)")), "url");
        assert_eq!(key(with("\"0.1.0\"", "\"soon\"")), "minimum_auri_version");
        assert_eq!(key(with("[\"screen\", \"speech\"]", "[\"screen\", \"everything\"]")), "permissions");
        assert_eq!(key(with("[\"screen\", \"speech\"]", "[\"screen\", \"screen\"]")), "permissions");
        assert_eq!(key(with("doc = \"readme.md\"", "doc = \"../../etc/passwd\"")), "doc");
        assert_eq!(key(with("[locale.tr]", "[locale.\"../x\"]")), "locale");
        assert_eq!(key(with("minimum_auri_version", "api = 0\nminimum_auri_version")), "api");
        assert!(matches!(Manifest::parse("id = "), Err(ManifestError::Syntax(_))));
        assert!(matches!(Manifest::parse("name = \"A\"\nversion = \"1\""), Err(ManifestError::Syntax(_))), "no id");
    }

    #[test]
    fn versions_compare_number_by_number() {
        assert_eq!(version_numbers("1.2.0"), Some(vec![1, 2, 0]));
        assert_eq!(version_numbers("2026.3"), Some(vec![2026, 3]));
        for bad in ["", "1.", ".1", "1.x", "1.2.3.4.5", "-1", "+1", "1.+2", " 1.0", "1.0\n", "1.2-beta", "99999999999"] {
            assert_eq!(version_numbers(bad), None, "{bad}");
        }
        assert!(older(&[0, 1, 0], &[0, 2]));
        assert!(older(&[0, 9, 9], &[1]));
        assert!(!older(&[1, 0], &[1, 0, 0]));
        assert!(!older(&[1, 0, 1], &[1]));
    }

    #[test]
    fn an_add_on_runs_in_an_auri_new_enough_that_speaks_its_interface() {
        let m = Manifest::parse(CLOCK).expect("a manifest");
        assert_eq!(m.compatibility("0.1.0", true), Compatibility::Compatible);
        assert_eq!(m.compatibility("0.0.9", true), Compatibility::NeedsNewerAuri { minimum: "0.1.0".into() });
        // An Auri whose version says more after its numbers is of those numbers.
        assert_eq!(m.compatibility("0.1.0-beta.1", true), Compatibility::Compatible);
        assert_eq!(m.compatibility("0.0.9+build", true), Compatibility::NeedsNewerAuri { minimum: "0.1.0".into() });
        assert_eq!(m.compatibility("0.1.0", false), Compatibility::NoProgram { processor: std::env::consts::ARCH.into() });
        let newer = Manifest { api: proto::API + 1, ..m.clone() };
        assert_eq!(newer.compatibility("9.0.0", true), Compatibility::NeedsNewerInterface { api: proto::API + 1 });
        assert!(!newer.compatibility("9.0.0", true).is_compatible());
    }
}
