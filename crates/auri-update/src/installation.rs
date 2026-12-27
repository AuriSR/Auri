//! How the Auri that runs was installed.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The file, under the prefix, that says how Auri was installed (written by `scripts/stage.sh`).
const MARK: &str = "lib/auri/installed-as";
/// Where the installer puts the key helper, whatever the prefix.
pub(crate) const HELPER: &str = "/usr/local/bin/auri-inputd";
/// Where the packages have it.
pub(crate) const PACKAGED_HELPER: &str = "/usr/bin/auri-inputd";

/// What installed it, and updates it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// `packaging/install.sh`.
    Installer,
    Deb,
    Rpm,
    Arch,
}

impl Kind {
    pub fn parse(word: &str) -> Option<Kind> {
        Some(match word {
            "installer" => Kind::Installer,
            "deb" => Kind::Deb,
            "rpm" => Kind::Rpm,
            "arch" => Kind::Arch,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Installer => "installer",
            Kind::Deb => "deb",
            Kind::Rpm => "rpm",
            Kind::Arch => "arch",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installation {
    pub kind: Kind,
    /// Auri is `prefix/bin/auri`.
    pub prefix: PathBuf,
    /// The key helper is installed the same way, and is updated with it.
    pub key_helper: bool,
    /// An Auri of the installer beside a key helper of a package, which only the package manager updates.
    pub foreign_helper: Option<PathBuf>,
}

/// A system that is replaced as a whole, or whose programs are read only: its packages are put on it by a tool of its
/// own, and used after a restart.
fn is_sealed() -> bool {
    let read_only = rustix::fs::statvfs("/usr").is_ok_and(|fs| fs.f_flag.contains(rustix::fs::StatVfsMountFlags::RDONLY));
    read_only || Path::new("/run/ostree-booted").exists()
}

impl Installation {
    /// The installation this program is of; `None`: one that is not updated from here.
    pub fn running() -> Option<Installation> {
        let program = std::env::current_exe().ok()?;
        let found = Installation::of(&program)?;
        (found.kind == Kind::Installer || !is_sealed()).then_some(found)
    }

    fn of(program: &Path) -> Option<Installation> {
        let prefix = program.parent()?.parent()?;
        let kind = Kind::parse(std::fs::read_to_string(prefix.join(MARK)).ok()?.trim())?;
        let packaged = Path::new(PACKAGED_HELPER).exists();
        let key_helper = if kind == Kind::Installer { Path::new(HELPER).exists() && !packaged } else { packaged };
        let foreign_helper = (kind == Kind::Installer && packaged).then(|| PACKAGED_HELPER.into());
        Some(Installation { kind, prefix: prefix.to_path_buf(), key_helper, foreign_helper })
    }

    /// Auri's program in it.
    pub fn program(&self) -> PathBuf {
        self.prefix.join("bin/auri")
    }

    /// Root is asked to update an Auri in the folder of a user, whose files would become root's.
    pub fn is_of_another_user(&self) -> bool {
        use std::os::unix::fs::MetadataExt;
        let owner = || std::fs::metadata(self.prefix.join("bin")).map(|folder| folder.uid());
        self.kind == Kind::Installer && rustix::process::geteuid().is_root() && owner().is_ok_and(|uid| uid != 0)
    }

    /// Only the administrator may write there.
    pub(crate) fn needs_root(&self) -> bool {
        self.kind != Kind::Installer || rustix::fs::access(self.prefix.join("bin"), rustix::fs::Access::WRITE_OK).is_err()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_auri_without_a_mark_is_not_updated_from_here() {
        let prefix = std::env::temp_dir().join(format!("auri-installation-{}", std::process::id()));
        let program = prefix.join("bin/auri");
        std::fs::create_dir_all(prefix.join("lib/auri")).unwrap();
        std::fs::create_dir_all(prefix.join("bin")).unwrap();
        assert_eq!(Installation::of(&program), None);
        // One a later Auri may write, and this one does not know.
        std::fs::write(prefix.join(MARK), "flatpak\n").unwrap();
        assert_eq!(Installation::of(&program), None);
        std::fs::write(prefix.join(MARK), "installer\n").unwrap();
        let found = Installation::of(&program).unwrap();
        assert_eq!((found.kind, found.prefix.as_path(), found.program()), (Kind::Installer, prefix.as_path(), program.clone()));
        assert!(!found.needs_root(), "the user's own folder");
        std::fs::write(prefix.join(MARK), "deb\n").unwrap();
        assert!(Installation::of(&program).unwrap().needs_root(), "a package, wherever it is");
        std::fs::remove_dir_all(prefix).unwrap();
        for kind in [Kind::Installer, Kind::Deb, Kind::Rpm, Kind::Arch] {
            assert_eq!(Kind::parse(kind.name()), Some(kind));
        }
    }
}
