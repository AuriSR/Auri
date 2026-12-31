//! Reading the configuration file.
//!
//! Every way a file can be wrong ends in a running Auri: a bad value falls
//! back to its default, an unknown setting is ignored, a file that cannot be
//! parsed is moved aside. What happened is reported, never silently absorbed.

use crate::schema::{is_section, lookup, specs, Kind, Spec, Value, MAX_KEPT, MAX_NAME, MAX_PATH, MAX_TEXT, MAX_WORD, SCHEMA_VERSION};
use crate::settings::{defaults, Settings};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Largest file that is read. A configuration is a few hundred bytes.
pub(crate) const MAX_FILE_BYTES: u64 = 1024 * 1024;

/// What kind of trouble a file gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProblemKind {
    /// A setting has a value it cannot have. Its default is used.
    Invalid,
    /// A setting or section this program does not know. It is ignored.
    Unknown,
    /// The file was written by a newer Auri.
    Newer,
    /// The file could not be read or parsed at all. The defaults are used.
    Unreadable,
}

/// One thing that was wrong with the file, in words for the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// The setting (`section.name`), or empty when the file as a whole is meant.
    pub key: String,
    pub kind: ProblemKind,
    pub message: String,
}

/// The result of reading a configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loaded {
    pub settings: Settings,
    pub problems: Vec<Problem>,
    /// The settings whose value was taken from the file.
    pub from_file: Vec<&'static str>,
    /// Where a file that could not be parsed was moved to.
    pub set_aside: Option<PathBuf>,
    /// The file was deliberately not read.
    pub safe_mode: bool,
}

impl Loaded {
    fn defaults() -> Self {
        Loaded { settings: Settings::default(), problems: Vec::new(), from_file: Vec::new(), set_aside: None, safe_mode: false }
    }

    fn unreadable(message: String, set_aside: Option<PathBuf>) -> Self {
        let problem = Problem { key: String::new(), kind: ProblemKind::Unreadable, message };
        Loaded { problems: vec![problem], set_aside, ..Loaded::defaults() }
    }
}

/// The text is not TOML.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError(pub String);

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ParseError {}

/// The defaults, with no file read: for a start that must not depend on one.
pub fn safe_mode() -> Loaded {
    Loaded { safe_mode: true, ..Loaded::defaults() }
}

/// Read the configuration at `path`. Never fails: a missing file gives the
/// defaults; a file that cannot be parsed is moved aside and gives the
/// defaults with a report.
pub fn load(path: &Path) -> Loaded {
    read_and_parse(path).unwrap_or_else(|why| broken(path, &why))
}

/// Read the configuration at `path` as [`load`] does, but only look: a file
/// that cannot be parsed is reported and stays where it is. For commands that
/// examine a configuration without starting Auri.
pub fn inspect(path: &Path) -> Loaded {
    read_and_parse(path).unwrap_or_else(|why| {
        Loaded::unreadable(format!("The configuration file could not be understood ({why}). Auri would start with the default settings."), None)
    })
}

/// The configuration, or why the file's content can never be one.
fn read_and_parse(path: &Path) -> Result<Loaded, String> {
    let text = match read(path) {
        Ok(Some(text)) => text,
        Ok(None) => return Ok(Loaded::defaults()),
        Err(Unreadable::Leave(message)) => return Ok(Loaded::unreadable(message, None)),
        Err(Unreadable::Broken(message)) => return Err(message),
    };
    parse(&text).map_err(|e| e.0)
}

fn broken(path: &Path, why: &str) -> Loaded {
    let aside = set_aside(path);
    let message = match &aside {
        Some(to) => {
            format!("The configuration file could not be understood ({why}). It was kept as {} and the default settings are used.", to.display())
        }
        None => format!("The configuration file could not be understood ({why}). The default settings are used."),
    };
    Loaded::unreadable(message, aside)
}

enum Unreadable {
    /// Not something to move: leave it where it is.
    Leave(String),
    /// Content that can never be a configuration: move it aside.
    Broken(String),
}

fn read(path: &Path) -> Result<Option<String>, Unreadable> {
    read_text(path).map_err(|why| match why {
        NotRead::Io(e) => Unreadable::Leave(format!("The configuration file could not be read ({e}). The default settings are used.")),
        NotRead::NotAFile => Unreadable::Leave("The configuration path is not a file. The default settings are used.".into()),
        NotRead::TooLarge => {
            Unreadable::Leave("The configuration file is too large to be one and was not read. The default settings are used.".into())
        }
        NotRead::NotText => Unreadable::Broken("it is not text".into()),
    })
}

/// Why the text of one of Auri's files was not taken.
pub(crate) enum NotRead {
    /// It could not be read.
    Io(std::io::Error),
    /// The path names something other than a file.
    NotAFile,
    /// It is larger than [`MAX_FILE_BYTES`].
    TooLarge,
    /// It is not text.
    NotText,
}

/// The text of the file at `path`, taken as every reader and every writer
/// of Auri's files takes it: `None` when there is no file, and nothing
/// that is not a file, larger than [`MAX_FILE_BYTES`] or not text. A link
/// is followed to the file it names.
pub(crate) fn read_text(path: &Path) -> Result<Option<String>, NotRead> {
    use std::io::Read as _;
    // Looked at before it is opened: opening a pipe would wait for a writer.
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(NotRead::Io(e)),
    };
    if !meta.is_file() {
        return Err(NotRead::NotAFile);
    }
    if meta.len() > MAX_FILE_BYTES {
        return Err(NotRead::TooLarge);
    }
    // A file that grows while it is read is still not taken past the limit.
    let mut bytes = Vec::new();
    std::fs::File::open(path).and_then(|file| file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)).map_err(NotRead::Io)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(NotRead::TooLarge);
    }
    String::from_utf8(bytes).map(Some).map_err(|_| NotRead::NotText)
}

/// Move a file that cannot be parsed out of the way, under a name that says
/// when. Nothing is ever overwritten or deleted.
pub(crate) fn set_aside(path: &Path) -> Option<PathBuf> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let name = path.file_name()?.to_string_lossy().into_owned();
    for attempt in 1..=100u32 {
        let suffix = if attempt == 1 { format!("{name}.broken-{stamp}") } else { format!("{name}.broken-{stamp}-{attempt}") };
        let target = path.with_file_name(suffix);
        if target.exists() {
            continue;
        }
        return std::fs::rename(path, &target).ok().map(|()| target);
    }
    None
}

/// The configuration in `text` as it is copied for Auri on the login screen
/// (`auri login-screen`), which everyone who signs in hears: Remote Access,
/// which holds the key of a session, is left out. Fails when the text is not
/// TOML.
pub fn without_remote_access(text: &str) -> Result<String, ParseError> {
    let mut document: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| ParseError(e.message().to_string()))?;
    document.remove("remote");
    // And no agent works for whoever stands at the login screen.
    document.remove("agent");
    Ok(document.to_string())
}

/// Read configuration text. Fails only when the text is not TOML; everything
/// else is reported in the result and leaves the affected setting at its default.
pub fn parse(text: &str) -> Result<Loaded, ParseError> {
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| ParseError(e.message().to_string()))?;
    let mut values = defaults();
    let mut problems = Vec::new();
    let mut from_file = Vec::new();
    let (mut old_punctuation, mut old_progress_bars) = (None, None);
    let mut old_capitals: Option<String> = None;
    for (name, value) in &table {
        if name == "schema_version" {
            match value.as_integer() {
                Some(v) if v > SCHEMA_VERSION => problems.push(Problem {
                    key: name.clone(),
                    kind: ProblemKind::Newer,
                    message: format!(
                        "The configuration file was written by a newer Auri (file format {v}; this Auri knows {SCHEMA_VERSION}). Settings it does not know are ignored."
                    ),
                }),
                Some(v) if v >= 1 => {}
                _ => problems.push(invalid(name, "must be a whole number, 1 or more; it is ignored".into())),
            }
            continue;
        }
        if !is_section(name) {
            problems.push(Problem { key: name.clone(), kind: ProblemKind::Unknown, message: "is not something Auri knows; it is ignored".into() });
            continue;
        }
        let Some(section) = value.as_table() else {
            problems.push(invalid(name, "must be a section, written [like this]; it is ignored".into()));
            continue;
        };
        for (setting, value) in section {
            let key = format!("{name}.{setting}");
            let Some(spec) = lookup(&key) else {
                match key.as_str() {
                    "speech.punctuation" => old_punctuation = Some(value.clone()),
                    "presentation.progress_bars" => old_progress_bars = value.as_bool(),
                    "speech.capitals" => old_capitals = value.as_str().map(str::to_string),
                    _ => {}
                }
                // One Auri had: ignored without a word, and left out at the next save.
                if !crate::schema::removed(&key) {
                    problems.push(Problem { key, kind: ProblemKind::Unknown, message: "is not a setting Auri knows; it is ignored".into() });
                }
                continue;
            };
            let (accepted, complaint) = validate(spec, value);
            if let Some(message) = complaint {
                problems.push(invalid(spec.key, message));
            }
            if let Some(v) = accepted {
                values.insert(spec.key, v);
                from_file.push(spec.key);
            }
        }
    }
    // The punctuation of the speech server had the names of NVDA's symbol
    // levels: a file from before them keeps its level.
    // Whether progress bars were said became NVDA's progress bar output: one
    // that was not said stays so.
    let progress = old_progress_bars.map(|on| toml::Value::String(if on { "speak" } else { "off" }.into()));
    // How the speech server told capitals became NVDA's ways of telling one
    // that is spelled: the word stays the word, the sound the beep, and
    // none of them no change of the pitch either.
    let capitals = match old_capitals.as_deref() {
        Some("spell") => Some(("speech.say_cap_for_capitals", toml::Value::Boolean(true))),
        Some("icon") => Some(("speech.beep_for_capitals", toml::Value::Boolean(true))),
        Some("none") => Some(("speech.capital_pitch_change", toml::Value::Integer(0))),
        _ => None,
    };
    let (capitals_key, capitals) = capitals.map_or(("speech.capital_pitch_change", None), |(key, value)| (key, Some(value)));
    for (old, key) in [(old_punctuation, "speech.symbol_level"), (progress, "presentation.progress_bar_output"), (capitals, capitals_key)] {
        let (Some(old), Some(spec)) = (old, lookup(key)) else { continue };
        if !from_file.contains(&spec.key) {
            if let (Some(value), None) = validate(spec, &old) {
                values.insert(spec.key, value);
                from_file.push(spec.key);
            }
        }
    }
    Ok(Loaded { settings: Settings::from_values(&values), problems, from_file, set_aside: None, safe_mode: false })
}

fn invalid(key: &str, message: String) -> Problem {
    Problem { key: key.to_string(), kind: ProblemKind::Invalid, message }
}

/// Check one value against its setting. Returns the value to use (`None`: the
/// default stays) and what to tell the user (`None`: nothing was wrong).
fn validate(spec: &Spec, value: &toml::Value) -> (Option<Value>, Option<String>) {
    let default = show(&spec.default_value());
    match spec.kind {
        Kind::Bool => match value.as_bool() {
            Some(b) => (Some(Value::Bool(b)), None),
            None => (None, Some(format!("must be true or false; using {default}"))),
        },
        Kind::Integer { min, max } => match value.as_integer() {
            Some(i) if (min..=max).contains(&i) => (Some(Value::Integer(i)), None),
            Some(i) => (None, Some(format!("{i} is not between {min} and {max}; using {default}"))),
            None => (None, Some(format!("must be a whole number between {min} and {max}; using {default}"))),
        },
        Kind::Word => match value.as_str() {
            Some(w) if is_word(w) => (Some(Value::Text(w.to_string())), None),
            _ => (None, Some(format!("must be one word of at most {MAX_WORD} letters, digits, hyphens, underscores or dots; left unset"))),
        },
        Kind::Name => {
            // Two kinds of names are more than a name: a text of the user's own may be longer, and an address must be one.
            let (most, address) = match spec.key {
                "agent.instructions" => (MAX_TEXT, false),
                "agent.openai_address" | "agent.ollama_address" => (MAX_NAME, true),
                _ => (MAX_NAME, false),
            };
            match value.as_str() {
                Some(n) if is_name(n, most) && address && !is_address(n) => {
                    (None, Some("must begin with https:// (http:// only for this computer, as http://localhost:11434); left unset".to_string()))
                }
                Some(n) if is_name(n, most) => (Some(Value::Text(n.to_string())), None),
                _ => (None, Some(format!("must be one line of at most {most} characters; left unset"))),
            }
        }
        Kind::Folder => match value.as_str() {
            Some(f) if is_name(f, MAX_PATH) && (f.starts_with('/') || f == "~" || f.starts_with("~/")) => (Some(Value::Text(f.to_string())), None),
            _ => (None, Some(format!("must be the whole path of a folder, at most {MAX_PATH} characters, as /home/me/Documents or ~/Documents; left unset"))),
        },
        Kind::Choice(options) => match value.as_str() {
            Some(c) if options.contains(&c) => (Some(Value::Text(c.to_string())), None),
            Some(c) => (None, Some(format!("{c:?} is not one of {}; using {default}", options.join(", ")))),
            None => (None, Some(format!("must be one of {}; using {default}", options.join(", ")))),
        },
        Kind::Choices(options) | Kind::AnyOf(options) => {
            let may_be_empty = matches!(spec.kind, Kind::AnyOf(_));
            let Some(list) = value.as_array() else {
                return (None, Some(format!("must be a list of {}; using {default}", options.join(", "))));
            };
            let mut taken: Vec<String> = Vec::new();
            let mut refused: Vec<String> = Vec::new();
            for entry in list {
                match entry.as_str() {
                    Some(e) if options.contains(&e) => {
                        if !taken.iter().any(|t| t == e) {
                            taken.push(e.to_string());
                        }
                    }
                    Some(e) => refused.push(format!("{:?}", e.chars().take(MAX_WORD).collect::<String>())),
                    None => refused.push("an entry that is not text".into()),
                }
            }
            if taken.is_empty() && !(may_be_empty && refused.is_empty()) {
                let why = if refused.is_empty() { "is empty".to_string() } else { format!("has no usable entry ({} refused)", refused.join(", ")) };
                return (None, Some(format!("{why}; using {default}")));
            }
            let complaint = (!refused.is_empty()).then(|| format!("{} is not one of {}; left out", refused.join(", "), options.join(", ")));
            (Some(Value::List(taken)), complaint)
        }
        Kind::Kept => {
            let names = value.as_array().map(|list| list.iter().map(|e| e.as_str().filter(|n| is_name(n, MAX_NAME)).map(str::to_string)).collect::<Option<Vec<_>>>());
            match names.flatten() {
                Some(names) if names.len() <= MAX_KEPT => (Some(Value::List(names)), None),
                _ => (None, Some(format!("must be a list of at most {MAX_KEPT} texts of one line; using {default}"))),
            }
        }
    }
}

/// A value that is safe to hand to another program on a line of its protocol.
fn is_word(w: &str) -> bool {
    !w.is_empty() && w.len() <= MAX_WORD && w.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// A name that is safe to hand to another program on a line of its protocol.
fn is_name(n: &str, most: usize) -> bool {
    !n.trim().is_empty() && n.chars().count() <= most && !n.chars().any(char::is_control)
}

/// Whether an address is one a key may be sent to: over https, or to this
/// computer. Checked again, and exactly, where it is asked (the agent's
/// own rule); here a mistyped one is told when it is set.
fn is_address(a: &str) -> bool {
    let a = a.trim().to_ascii_lowercase();
    let here = |rest: &str| ["localhost", "127.0.0.1", "[::1]"].iter().any(|host| rest.strip_prefix(host).is_some_and(|after| after.is_empty() || after.starts_with([':', '/'])));
    a.strip_prefix("https://").is_some_and(|rest| !rest.is_empty()) || a.strip_prefix("http://").is_some_and(here)
}

/// Check a value that did not come from a file (the settings window sent
/// it) against the setting `key`. Returns the value to use, or what is
/// wrong with it. Unlike a value in a file, a wrong one is refused: nothing
/// falls back to a default.
pub fn check(key: &str, value: &Value) -> Result<(&'static Spec, Value), String> {
    let spec = lookup(key).ok_or_else(|| "is not a setting Auri knows".to_string())?;
    let as_toml = match value {
        Value::Bool(b) => toml::Value::Boolean(*b),
        Value::Integer(i) => toml::Value::Integer(*i),
        Value::Text(t) => toml::Value::String(t.clone()),
        Value::List(l) => toml::Value::Array(l.iter().cloned().map(toml::Value::String).collect()),
        // Only a setting that may be unset can be: a word, a name or a folder.
        Value::Unset => {
            return match spec.kind {
                Kind::Word | Kind::Name | Kind::Folder => Ok((spec, Value::Unset)),
                _ => Err("cannot be unset".into()),
            }
        }
    };
    match validate(spec, &as_toml) {
        (Some(accepted), None) => Ok((spec, accepted)),
        (_, Some(complaint)) => Err(complaint.split("; ").next().unwrap_or(&complaint).to_string()),
        (None, None) => Err("cannot be used".into()),
    }
}

/// A value as it is written in the file.
pub fn show(value: &Value) -> String {
    match value {
        Value::Bool(b) => b.to_string(),
        Value::Integer(i) => i.to_string(),
        Value::Text(t) => format!("{t:?}"),
        Value::List(l) => format!("[{}]", l.iter().map(|e| format!("{e:?}")).collect::<Vec<_>>().join(", ")),
        Value::Unset => "nothing".into(),
    }
}

/// A complete configuration file that sets every setting to its default, each
/// with its description: what `auri config default` prints.
pub fn default_file() -> String {
    let mut out = String::from(
        "# Auri configuration.\n# Only what differs from the default needs to be in this file; a setting that is\n# missing has the value shown here.\n",
    );
    let _ = writeln!(out, "schema_version = {SCHEMA_VERSION}");
    let mut section = "";
    for spec in specs() {
        if spec.section() != section {
            section = spec.section();
            let _ = writeln!(out, "\n[{section}]");
        }
        let _ = writeln!(out, "# {}", spec.description);
        match spec.default_value() {
            // A setting without a default value is shown as a comment.
            Value::Unset => {
                let _ = writeln!(out, "# {} = \"\"", spec.name());
            }
            value => {
                let _ = writeln!(out, "{} = {}", spec.name(), show(&value));
            }
        }
    }
    out
}

/// Where the configuration file is: `$XDG_CONFIG_HOME/auri/config.toml`, or
/// under `~/.config` when that is not set. `None` when neither is known.
pub fn config_path() -> Option<PathBuf> {
    base_dir("XDG_CONFIG_HOME", ".config").map(|d| d.join("auri").join("config.toml"))
}

/// Where Auri keeps what it remembers between runs: `$XDG_STATE_HOME/auri`,
/// or under `~/.local/state`.
pub fn state_dir() -> Option<PathBuf> {
    base_dir("XDG_STATE_HOME", ".local/state").map(|d| d.join("auri"))
}

/// Where the folder a setting names ([`Kind::Folder`]) is.
pub fn folder(named: &str) -> Option<PathBuf> {
    match named.strip_prefix('~') {
        Some(rest) => std::env::var_os("HOME").map(PathBuf::from).filter(|home| home.is_absolute()).map(|home| home.join(rest.trim_start_matches('/'))),
        None => Some(PathBuf::from(named)).filter(|folder| folder.is_absolute()),
    }
}

fn base_dir(variable: &str, under_home: &str) -> Option<PathBuf> {
    // The specification asks for absolute paths and tells programs to ignore relative ones.
    let absolute = |v: std::ffi::OsString| Some(PathBuf::from(v)).filter(|p| p.is_absolute());
    std::env::var_os(variable).and_then(absolute).or_else(|| std::env::var_os("HOME").and_then(absolute).map(|h| h.join(under_home)))
}

/// Keep a copy of a configuration file that was read without any problem, as
/// `config.last-good.toml` in `state`: what to go back to when a later edit
/// goes wrong. Written beside its final name and moved into place, so a copy
/// is never half written. The copy is its owner's alone, whoever may read
/// the file: it may hold the key of a Remote Access session.
pub fn keep_last_good(config: &Path, state: &Path) -> std::io::Result<PathBuf> {
    use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
    std::fs::create_dir_all(state)?;
    let target = state.join("config.last-good.toml");
    let partial = state.join(format!("config.last-good.toml.{}.partial", std::process::id()));
    let copied = (|| {
        let mut from = std::fs::File::open(config)?;
        let mut to = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&partial)?;
        to.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        std::io::copy(&mut from, &mut to)?;
        std::fs::rename(&partial, &target)
    })();
    copied.inspect_err(|_| {
        let _ = std::fs::remove_file(&partial);
    })?;
    Ok(target)
}
