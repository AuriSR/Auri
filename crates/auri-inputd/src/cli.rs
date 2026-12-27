//! What the two binaries have in common: their options, their log, and the
//! question whether the process is root.

use tracing::Level;

/// The options of a command line: each with its value, or with nothing if
/// it takes none. `valued` names those that take a value, as `--name value`
/// or `--name=value`; `plain` those that do not.
pub fn options(args: impl IntoIterator<Item = String>, valued: &[&str], plain: &[&str]) -> Result<Vec<(String, String)>, String> {
    let mut args = args.into_iter();
    let mut found = Vec::new();
    while let Some(arg) = args.next() {
        let (name, attached) = match arg.split_once('=') {
            Some((name, value)) => (name.to_owned(), Some(value.to_owned())),
            None => (arg, None),
        };
        if plain.contains(&name.as_str()) && attached.is_none() {
            found.push((name, String::new()));
        } else if valued.contains(&name.as_str()) {
            let value = attached.or_else(|| args.next()).ok_or_else(|| format!("{name} needs a value"))?;
            found.push((name, value));
        } else {
            return Err(format!("unknown option: {name}"));
        }
    }
    Ok(found)
}

/// A level of the log by its name.
pub fn level(name: &str) -> Result<Level, String> {
    name.parse().map_err(|_| format!("no log level: {name} (error, warn, info, debug, trace)"))
}

/// Sends the log to standard error, where the service manager collects it.
/// No line of it, at any level, names a key.
pub fn log_to_stderr(level: Level) {
    tracing_subscriber::fmt().with_writer(std::io::stderr).with_max_level(level).init();
}

/// Whether the process whose `/proc/PID/status` this is runs as root, by
/// any of its user ids. `None`: the text does not say.
pub fn is_root(status: &str) -> Option<bool> {
    let ids = status.lines().find_map(|line| line.strip_prefix("Uid:"))?;
    let ids: Vec<u32> = ids.split_ascii_whitespace().map(str::parse).collect::<Result<_, _>>().ok()?;
    (!ids.is_empty()).then(|| ids.contains(&0))
}

/// Whether this process runs as root. If that cannot be found out, it is
/// taken to: the helper would rather not start than start with more power
/// than it was meant to have.
pub fn runs_as_root() -> bool {
    std::fs::read_to_string("/proc/self/status").ok().and_then(|status| is_root(&status)).unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn options_are_read_with_their_values_either_way_they_are_written() {
        let found = options(words("--socket /run/s --log-level=debug --help"), &["--socket", "--log-level"], &["--help"]);
        assert_eq!(found, Ok(vec![("--socket".into(), "/run/s".into()), ("--log-level".into(), "debug".into()), ("--help".into(), String::new())]));
        assert_eq!(options(words(""), &["--socket"], &[]), Ok(vec![]));
        for wrong in ["--socket", "--sock x", "x", "--help=yes", "--log-level"] {
            assert!(options(words(wrong), &["--socket", "--log-level"], &["--help"]).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_level_of_the_log_is_known_by_its_name() {
        assert_eq!(level("info"), Ok(Level::INFO));
        assert_eq!(level("TRACE"), Ok(Level::TRACE));
        assert!(level("loud").is_err());
    }

    #[test]
    fn root_is_told_by_any_of_the_ids_of_the_process() {
        let status = |uids: &str| format!("Name:\tauri-inputd\nUmask:\t0022\nUid:\t{uids}\nGid:\t985\t985\t985\t985\n");
        assert_eq!(is_root(&status("971\t971\t971\t971")), Some(false));
        assert_eq!(is_root(&status("0\t0\t0\t0")), Some(true));
        assert_eq!(is_root(&status("971\t0\t971\t971")), Some(true), "root in effect is root");
        assert_eq!(is_root(&status("971\t971\t0\t971")), Some(true), "root to return to is root");
        assert_eq!(is_root("Name:\tx\n"), None);
        assert_eq!(is_root(&status("")), None);
        assert_eq!(is_root(&status("many")), None);
        assert!(!runs_as_root(), "the tests are not run as root");
    }
}
