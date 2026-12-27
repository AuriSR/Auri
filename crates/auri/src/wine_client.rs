//! Auri's client library for programs written for NVDA that bring none of
//! their own (`wine/client.c`), put where such a program looks for NVDA's:
//! the prefix's system directories, under NVDA's name and those Tolk looks
//! for. Never in place of a library that is not Auri's, and only Auri's is
//! taken out again.

use std::os::fd::{AsFd, BorrowedFd};
use std::path::Path;

use crate::wine_discovery::is_win32;
use crate::wine_prefix_files as files;

/// What Auri's library holds, by which it is told from another's.
const OURS: &[u8] = b"Auri's client library for programs written for NVDA";
/// A library read to be told apart, at most: one of Auri's is far smaller.
const MOST: usize = 16 * 1024 * 1024;

/// Where Auri's libraries go in a prefix: the directory, the names there, and the library of that size.
fn places(win32: bool) -> Vec<(&'static str, [&'static str; 2], &'static str)> {
    if win32 {
        return vec![("drive_c/windows/system32", ["nvdaControllerClient.dll", "nvdaControllerClient32.dll"], "nvdaControllerClient32.dll")];
    }
    vec![
        ("drive_c/windows/system32", ["nvdaControllerClient.dll", "nvdaControllerClient64.dll"], "nvdaControllerClient64.dll"),
        ("drive_c/windows/syswow64", ["nvdaControllerClient.dll", "nvdaControllerClient32.dll"], "nvdaControllerClient32.dll"),
    ]
}

fn is_ours(file: &[u8]) -> bool {
    file.windows(OURS.len()).any(|w| w == OURS)
}

/// The name of the file called `name` among `there`, as Windows finds it: the case of its letters aside.
fn named<'a>(there: &'a [String], name: &str) -> Option<&'a str> {
    there.iter().find(|n| *n == name).or_else(|| there.iter().find(|n| n.eq_ignore_ascii_case(name))).map(String::as_str)
}

/// Whether the file `name` in `dir` is one of Auri's libraries (a link or a pipe is none).
fn holds_ours(dir: BorrowedFd<'_>, name: &str) -> Option<Vec<u8>> {
    files::read(dir, name, MOST).ok().flatten().filter(|f| f.len() < MOST && is_ours(f))
}

/// Put Auri's libraries from `programs` in the prefix, or bring those there up to date. A prefix not made yet is left,
/// and one the user wants none in (`auri wine setup --no-client`).
pub(crate) fn stage(prefix: &Path, programs: &Path) {
    if crate::wine_records::NO_CLIENT.has(prefix) {
        return;
    }
    if let Ok(base) = files::open(prefix) {
        stage_at(base.as_fd(), is_win32(prefix), programs);
    }
}

/// As [`stage`], in the prefix opened as `base`.
pub(crate) fn stage_at(base: BorrowedFd<'_>, win32: bool, programs: &Path) {
    for (dir, names, from) in places(win32) {
        let Ok(ours) = std::fs::read(programs.join(from)) else { continue };
        let Ok(dir) = files::directory(base, dir, false) else { continue };
        let there = files::names(dir.as_fd());
        for name in names {
            let to = match named(&there, name) {
                None => name,
                Some(there) => match holds_ours(dir.as_fd(), there) {
                    Some(file) if file != ours => there,
                    _ => continue,
                },
            };
            if let Err(e) = files::write(dir.as_fd(), to, &ours, 0o644) {
                tracing::debug!(error = %e, file = to, "Auri's client library for programs written for NVDA could not be put in a prefix");
            }
        }
    }
}

/// Take Auri's libraries out of the prefix opened as `base`, and no other.
pub(crate) fn unstage_at(base: BorrowedFd<'_>, win32: bool) {
    for (dir, names, _) in places(win32) {
        let Ok(dir) = files::directory(base, dir, false) else { continue };
        let there = files::names(dir.as_fd());
        for name in names.iter().filter_map(|name| named(&there, name)) {
            if holds_ours(dir.as_fd(), name).is_some() {
                let _ = files::remove(dir.as_fd(), name);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auri_s_library_goes_where_none_is_and_never_in_place_of_another_s() {
        let root = std::env::temp_dir().join(format!("auri-wine-client-{}", std::process::id()));
        let (prefix, programs) = (root.join("pfx"), root.join("programs"));
        let (system32, syswow64) = (prefix.join("drive_c/windows/system32"), prefix.join("drive_c/windows/syswow64"));
        for dir in [&system32, &syswow64, &programs] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(prefix.join("system.reg"), "WINE REGISTRY Version 2\n#arch=win64\n").unwrap();
        let ours = |bits: &str| [b"MZ ".as_slice(), OURS, bits.as_bytes()].concat();
        std::fs::write(programs.join("nvdaControllerClient64.dll"), ours("64")).unwrap();
        std::fs::write(programs.join("nvdaControllerClient32.dll"), ours("32")).unwrap();
        // Another's, under another case: left as it is.
        std::fs::write(syswow64.join("NVDAControllerClient32.dll"), b"MZ another's").unwrap();
        // An older one of Auri's: brought up to date.
        std::fs::write(system32.join("nvdaControllerClient.dll"), ours("old")).unwrap();
        stage(&prefix, &programs);
        assert_eq!(std::fs::read(system32.join("nvdaControllerClient.dll")).unwrap(), ours("64"));
        assert_eq!(std::fs::read(system32.join("nvdaControllerClient64.dll")).unwrap(), ours("64"));
        assert_eq!(std::fs::read(syswow64.join("nvdaControllerClient.dll")).unwrap(), ours("32"));
        assert_eq!(std::fs::read(syswow64.join("NVDAControllerClient32.dll")).unwrap(), b"MZ another's");
        assert!(!syswow64.join("nvdaControllerClient32.dll").exists());
        unstage_at(files::open(&prefix).unwrap().as_fd(), false);
        let left: Vec<_> = [&system32, &syswow64].iter().flat_map(|d| std::fs::read_dir(d).unwrap().flatten().map(|e| e.file_name())).collect();
        assert_eq!(left, ["NVDAControllerClient32.dll"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn links_left_in_the_prefix_are_not_followed() {
        let root = std::env::temp_dir().join(format!("auri-wine-client-links-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (prefix, programs, elsewhere) = (root.join("pfx"), root.join("programs"), root.join("elsewhere"));
        let system32 = prefix.join("drive_c/windows/system32");
        for dir in [&system32, &programs, &elsewhere] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(prefix.join("system.reg"), "WINE REGISTRY Version 2\n#arch=win64\n").unwrap();
        std::fs::write(programs.join("nvdaControllerClient64.dll"), [b"MZ ".as_slice(), OURS].concat()).unwrap();
        std::fs::write(programs.join("nvdaControllerClient32.dll"), [b"MZ ".as_slice(), OURS].concat()).unwrap();
        std::fs::write(elsewhere.join("precious"), "the user's").unwrap();
        // Where a file was once written before it was put in place, and a system directory that leads out.
        std::os::unix::fs::symlink(elsewhere.join("precious"), system32.join(".nvdaControllerClient.dll.auri-new")).unwrap();
        std::os::unix::fs::symlink(elsewhere.join("precious"), system32.join(".nvdaControllerClient64.dll.auri-new")).unwrap();
        std::os::unix::fs::symlink(&elsewhere, prefix.join("drive_c/windows/syswow64")).unwrap();
        stage(&prefix, &programs);
        assert_eq!(std::fs::read(elsewhere.join("precious")).unwrap(), b"the user's");
        assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 1);
        assert!(is_ours(&std::fs::read(system32.join("nvdaControllerClient64.dll")).unwrap()));
        let _ = std::fs::remove_dir_all(&root);
    }
}
