//! A release, as its list of checksums tells it.

use crate::{Installation, Kind, Version};
use serde::{Deserialize, Serialize};

/// A file of a release.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct File {
    pub name: String,
    /// The SHA-256 of its content, in small hexadecimal digits.
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    files: Vec<File>,
}

/// A name that can stand in a path and in a command as it is.
pub(crate) fn is_plain(name: &str) -> bool {
    !name.starts_with(['.', '-']) && !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// A SHA-256 as `sha256sum` writes it.
pub(crate) fn is_checksum(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl Release {
    /// The release whose `SHA256SUMS` reads `sums`; `None`: it is no release of Auri.
    pub fn parse(sums: &str) -> Option<Release> {
        let files: Vec<File> = sums
            .lines()
            .filter_map(|line| line.split_once(' '))
            .map(|(sha256, name)| (sha256, name.trim_start_matches([' ', '*'])))
            .filter(|(sha256, name)| is_checksum(sha256) && is_plain(name))
            .map(|(sha256, name)| File { name: name.into(), sha256: sha256.into() })
            .collect();
        let archive = |file: &File| Version::parse(file.name.strip_prefix("auri-")?.split_once("-linux-")?.0);
        let version = files.iter().find_map(archive)?;
        Some(Release { version, files })
    }

    /// The file that says what is new; a release may have none.
    pub(crate) fn changelog(&self) -> Option<&File> {
        self.files.iter().find(|f| f.name == crate::changes::FILE)
    }

    /// What `installation` is updated with; `None`: this release has nothing for it (another processor).
    pub fn files_for(&self, installation: &Installation) -> Option<Vec<File>> {
        let version = self.version;
        let arch = std::env::consts::ARCH;
        let deb = match arch {
            "x86_64" => "amd64",
            "aarch64" => "arm64",
            other => other,
        };
        let package = |name: &str| match installation.kind {
            Kind::Deb => format!("{name}_{version}_{deb}.deb"),
            Kind::Rpm => format!("{name}-{version}-1.{arch}.rpm"),
            _ => format!("{name}-{version}-1-{arch}.pkg.tar.zst"),
        };
        let names = match installation.kind {
            Kind::Installer => vec![format!("auri-{version}-linux-{arch}.tar.gz"), "install.sh".into()],
            _ if installation.key_helper => vec![package("auri"), package("auri-inputd")],
            _ => vec![package("auri")],
        };
        names.iter().map(|name| self.files.iter().find(|f| f.name == *name).cloned()).collect()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The list of a release `version`, with the names version 1.0.0 had.
    pub(crate) fn sums(version: &str) -> String {
        let names = [
            "auri-V-1-x86_64.pkg.tar.zst",
            "auri-V-1.aarch64.rpm",
            "auri-V-1.x86_64.rpm",
            "auri-V-linux-aarch64.tar.gz",
            "auri-V-linux-x86_64.tar.gz",
            "auri-inputd-V-1-x86_64.pkg.tar.zst",
            "auri-inputd-V-1.aarch64.rpm",
            "auri-inputd-V-1.x86_64.rpm",
            "auri-inputd_V_amd64.deb",
            "auri-inputd_V_arm64.deb",
            "auri_V_amd64.deb",
            "auri_V_arm64.deb",
            "install.sh",
            "PKGBUILD",
            "CHANGELOG.md",
        ];
        names.iter().enumerate().map(|(n, name)| format!("{n:064x}  {}\n", name.replace('V', version))).collect()
    }

    #[test]
    fn the_checksums_of_a_release_name_its_version_and_the_files_for_each_way_of_installing() {
        let release = Release::parse(&sums("1.2.0")).unwrap();
        assert_eq!(release.version.to_string(), "1.2.0");
        let names = |kind, key_helper| -> Vec<String> {
            let installation = Installation { kind, prefix: "/usr".into(), key_helper, foreign_helper: None };
            release.files_for(&installation).unwrap().into_iter().map(|f| f.name).collect()
        };
        if std::env::consts::ARCH == "x86_64" {
            assert_eq!(names(Kind::Installer, true), ["auri-1.2.0-linux-x86_64.tar.gz", "install.sh"]);
            assert_eq!(names(Kind::Deb, true), ["auri_1.2.0_amd64.deb", "auri-inputd_1.2.0_amd64.deb"]);
            assert_eq!(names(Kind::Rpm, false), ["auri-1.2.0-1.x86_64.rpm"]);
            assert_eq!(names(Kind::Arch, true), ["auri-1.2.0-1-x86_64.pkg.tar.zst", "auri-inputd-1.2.0-1-x86_64.pkg.tar.zst"]);
        }
        // A file that is missing from the release: there is no update for this Auri.
        let without = sums("1.2.0").lines().filter(|l| !l.ends_with(".sh")).collect::<Vec<_>>().join("\n");
        let installation = Installation { kind: Kind::Installer, prefix: "/x".into(), key_helper: false, foreign_helper: None };
        assert_eq!(Release::parse(&without).unwrap().files_for(&installation), None);
    }

    #[test]
    fn what_is_no_list_of_a_release_is_no_release() {
        let sum = "0".repeat(64);
        for no in [String::new(), "<html>Not found</html>".into(), format!("{sum}  notes.txt"), format!("{sum}  auri-1.2.0-rc.1-linux-x86_64.tar.gz")]
        {
            assert_eq!(Release::parse(&no), None, "{no}");
        }
        // A name that would lead out of its folder, or be an option, is no file; nor is one without a checksum.
        let odd = format!("{sum}  auri-1.2.0-linux-x86_64.tar.gz\n{sum}  ../x\n{sum}  -y\n{}  y\nabc  z\n", "G".repeat(64));
        assert_eq!(Release::parse(&odd).unwrap().files.len(), 1);
    }
}
