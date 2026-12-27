//! Versions of Auri, as far as updates need them.

/// A released version, `1.2.3`. One before its release (`1.2.3-rc.1`) is no version an update leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

impl Version {
    /// Exactly three numbers. The text comes from outside and becomes part of paths and of what is said.
    pub fn parse(text: &str) -> Option<Version> {
        let mut numbers = text.split('.').map(|n| {
            let written = !n.is_empty() && n.len() <= 6 && n.bytes().all(|b| b.is_ascii_digit()) && (n.len() == 1 || !n.starts_with('0'));
            written.then(|| n.parse().ok()).flatten()
        });
        let version = Version([numbers.next()??, numbers.next()??, numbers.next()??]);
        numbers.next().is_none().then_some(version)
    }

    /// Whether this is newer than the Auri that calls itself `running`. One before its release is older than it.
    pub fn is_newer_than(self, running: &str) -> bool {
        let (numbers, trial) = running.split_once(['-', '+']).map_or((running, false), |(numbers, _)| (numbers, running.contains('-')));
        Version::parse(numbers).is_some_and(|running| self > running || (trial && self == running))
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [major, minor, patch] = self.0;
        write!(f, "{major}.{minor}.{patch}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_three_numbers_and_nothing_else() {
        assert_eq!(Version::parse("1.10.0").unwrap().to_string(), "1.10.0");
        for no in ["", "1", "1.2", "1.2.3.4", "1.2.x", "1.2.3-rc.1", " 1.2.3", "01.2.3", "1.2.+3", "1..3", "1.2.9999999", "../../x.1.2"] {
            assert_eq!(Version::parse(no), None, "{no}");
        }
    }

    #[test]
    fn a_newer_version_is_told_by_its_numbers_and_a_release_from_its_trial() {
        let newer = |new: &str, running: &str| Version::parse(new).unwrap().is_newer_than(running);
        assert!(newer("1.10.0", "1.9.9") && newer("2.0.0", "1.99.0") && newer("1.1.0", "1.1.0-rc.1"));
        assert!(!newer("1.0.0", "1.0.0") && !newer("1.0.0", "1.0.1") && !newer("1.0.9", "1.1.0-rc.1"));
        // What is no version is not updated: nobody knows from what.
        assert!(!newer("1.0.0", "") && !newer("1.0.0", "one"));
    }
}
