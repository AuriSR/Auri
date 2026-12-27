//! Auri's own files in a Wine prefix (`wine_setup.rs`, `wine_client.rs`), which a program in a container may own:
//! written, read and taken away without following a link the program left there, so that nothing Auri does in a
//! prefix reaches past it. The prefix is opened once (no link itself, whatever links are above it), each directory
//! below it is opened from the one above, the user's and no link; a file is read only when it is one (a pipe would
//! never end); a file is written under a name made for it alone, put in place within its directory, and is then
//! the file written, or the writing failed.

use rustix::fs::{AtFlags, FileType, Mode, OFlags, ResolveFlags};
use rustix::io::Errno;
use std::io::{Read, Write};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

const DIRECTORY: OFlags = OFlags::RDONLY.union(OFlags::DIRECTORY).union(OFlags::NOFOLLOW).union(OFlags::CLOEXEC);

/// A prefix, opened: the place may be reached through links (`~/.steam`), but is no link itself.
pub(crate) fn open(prefix: &Path) -> std::io::Result<OwnedFd> {
    Ok(rustix::fs::open(prefix, DIRECTORY, Mode::empty())?)
}

/// The directory `path` (parts apart by `/`) below `base`: each part a directory of the user's and no link, made
/// where it is not there when `make`.
pub(crate) fn directory(base: BorrowedFd<'_>, path: &str, make: bool) -> std::io::Result<OwnedFd> {
    let user = rustix::process::geteuid().as_raw();
    let mut at = rustix::io::dup(base)?;
    for part in path.split('/').filter(|p| !p.is_empty()) {
        if part == "." || part == ".." {
            return Err(std::io::Error::other("a part that leaves the directory"));
        }
        let next = match rustix::fs::openat(&at, part, DIRECTORY, Mode::empty()) {
            Err(Errno::NOENT) if make => {
                match rustix::fs::mkdirat(&at, part, Mode::from_raw_mode(0o777)) {
                    Ok(()) | Err(Errno::EXIST) => {}
                    Err(e) => return Err(e.into()),
                }
                rustix::fs::openat(&at, part, DIRECTORY, Mode::empty())?
            }
            opened => opened?,
        };
        if rustix::fs::fstat(&next)?.st_uid != user {
            return Err(std::io::Error::other("a directory not the user's"));
        }
        at = next;
    }
    Ok(at)
}

/// What the file `name` in `dir` holds, its first `most` bytes at most; none when there is no such file. What is
/// no file (a link, a pipe, a directory) is an error, and is not read from.
pub(crate) fn read(dir: BorrowedFd<'_>, name: &str, most: usize) -> std::io::Result<Option<Vec<u8>>> {
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::CLOEXEC;
    let file = match rustix::fs::openat(dir, name, flags, Mode::empty()) {
        Err(Errno::NOENT) => return Ok(None),
        opened => opened?,
    };
    if FileType::from_raw_mode(rustix::fs::fstat(&file)?.st_mode) != FileType::RegularFile {
        return Err(std::io::Error::other("not a file"));
    }
    let mut bytes = Vec::new();
    std::fs::File::from(file).take(most as u64).read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

/// Put `bytes` in `dir` as `name`, with `mode`, in place of whatever is there (a link only taken away).
pub(crate) fn write(dir: BorrowedFd<'_>, name: &str, bytes: &[u8], mode: u32) -> std::io::Result<()> {
    let (temporary, file) = fresh(dir, name)?;
    let mut file = std::fs::File::from(file);
    let made = (|| -> std::io::Result<rustix::fs::Stat> {
        file.write_all(bytes)?;
        rustix::fs::fchmod(&file, Mode::from_raw_mode(mode))?;
        rustix::fs::renameat(dir, &temporary, dir, name)?;
        Ok(rustix::fs::fstat(&file)?)
    })();
    let made = match made {
        Ok(made) => made,
        Err(e) => {
            let _ = rustix::fs::unlinkat(dir, &temporary, AtFlags::empty());
            return Err(e);
        }
    };
    // What is there now is what was written, not something put there meanwhile.
    let there = rustix::fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)?;
    if (there.st_dev, there.st_ino) != (made.st_dev, made.st_ino) {
        return Err(std::io::Error::other("the file written was replaced"));
    }
    Ok(())
}

/// A file made for writing `name` alone, under a name no other file has (one there already, a link too, is never
/// opened).
fn fresh(dir: BorrowedFd<'_>, name: &str) -> std::io::Result<(String, OwnedFd)> {
    static MADE: AtomicU32 = AtomicU32::new(0);
    let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let mut tries = 0;
    loop {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
        let temporary = format!(".{name}.auri-{}-{}-{nanos:x}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed));
        match rustix::fs::openat(dir, temporary.as_str(), flags, Mode::from_raw_mode(0o600)) {
            Ok(file) => return Ok((temporary, file)),
            Err(Errno::EXIST) if tries < 8 => tries += 1,
            Err(e) => return Err(e.into()),
        }
    }
}

/// Take `name` out of `dir` (a link itself, never what it leads to); none there is no error.
pub(crate) fn remove(dir: BorrowedFd<'_>, name: &str) -> std::io::Result<()> {
    match rustix::fs::unlinkat(dir, name, AtFlags::empty()) {
        Ok(()) | Err(Errno::NOENT) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// The names in `dir`.
pub(crate) fn names(dir: BorrowedFd<'_>) -> Vec<String> {
    let Ok(listed) = rustix::fs::Dir::read_from(dir) else { return Vec::new() };
    listed.flatten().filter_map(|e| e.file_name().to_str().ok().map(str::to_string)).filter(|n| n != "." && n != "..").collect()
}

/// A path to `dir` as it was opened, whatever has been done since to the paths above it.
pub(crate) fn path_of(dir: &OwnedFd) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", dir.as_raw_fd()))
}

/// Whether `dir` is the directory that process `pid` sees at `path`, its links followed within what it sees (not
/// out of it, as a link through `/proc/<pid>/root` would be followed).
pub(crate) fn seen_by(dir: BorrowedFd<'_>, pid: u32, path: &Path) -> bool {
    let at = OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC;
    let Ok(root) = rustix::fs::open(format!("/proc/{pid}/root"), at, Mode::empty()) else { return false };
    let Ok(inside) = rustix::fs::openat2(&root, path, at, Mode::empty(), ResolveFlags::IN_ROOT | ResolveFlags::NO_MAGICLINKS) else {
        return false;
    };
    match (rustix::fs::fstat(dir), rustix::fs::fstat(inside.as_fd())) {
        (Ok(a), Ok(b)) => (a.st_dev, a.st_ino) == (b.st_dev, b.st_ino),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("auri-prefix-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("pfx/drive_c")).unwrap();
        std::fs::create_dir_all(root.join("elsewhere")).unwrap();
        root
    }

    #[test]
    fn a_link_left_in_a_prefix_is_never_followed() {
        let root = root("links");
        let (pfx, elsewhere) = (root.join("pfx"), root.join("elsewhere"));
        std::fs::write(elsewhere.join("precious"), "the user's").unwrap();
        // A directory that is a link, on the way down: not gone into, and nothing is made past it.
        std::os::unix::fs::symlink(&elsewhere, pfx.join("drive_c/ProgramData")).unwrap();
        let base = open(&pfx).unwrap();
        assert!(directory(base.as_fd(), "drive_c/ProgramData/Auri", true).is_err());
        assert!(!elsewhere.join("Auri").exists());
        // A file that is a link: replaced by the file written, what it led to left as it was.
        let dir = directory(base.as_fd(), "drive_c/Auri", true).unwrap();
        std::os::unix::fs::symlink(elsewhere.join("precious"), pfx.join("drive_c/Auri/wine.json")).unwrap();
        assert!(read(dir.as_fd(), "wine.json", 100).is_err());
        write(dir.as_fd(), "wine.json", b"bridge", 0o600).unwrap();
        assert_eq!(std::fs::read(elsewhere.join("precious")).unwrap(), b"the user's");
        assert_eq!(std::fs::read(pfx.join("drive_c/Auri/wine.json")).unwrap(), b"bridge");
        assert_eq!(std::fs::metadata(pfx.join("drive_c/Auri/wine.json")).unwrap().permissions().mode() & 0o777, 0o600);
        // Taken away: the link, never what it leads to.
        std::os::unix::fs::symlink(elsewhere.join("precious"), pfx.join("drive_c/Auri/old.json")).unwrap();
        remove(dir.as_fd(), "old.json").unwrap();
        assert!(elsewhere.join("precious").exists() && !pfx.join("drive_c/Auri/old.json").exists());
        assert_eq!(names(dir.as_fd()), ["wine.json"]);
        // The prefix itself a link: not opened.
        std::os::unix::fs::symlink(&elsewhere, root.join("pfx-link")).unwrap();
        assert!(open(&root.join("pfx-link")).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_pipe_is_not_read_and_a_file_is_read_no_further_than_asked() {
        let root = root("pipe");
        let dir = open(&root.join("pfx")).unwrap();
        let fifo = root.join("pfx/host.exe");
        assert!(std::process::Command::new("mkfifo").arg(&fifo).status().unwrap().success());
        // At once, not waiting for a writer that never comes.
        let started = std::time::Instant::now();
        assert!(read(dir.as_fd(), "host.exe", 100).is_err());
        assert!(started.elapsed() < std::time::Duration::from_secs(1));
        write(dir.as_fd(), "host.exe", b"MZ host", 0o755).unwrap();
        assert_eq!(read(dir.as_fd(), "host.exe", 2).unwrap().as_deref(), Some(&b"MZ"[..]));
        assert_eq!(read(dir.as_fd(), "missing", 2).unwrap(), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_directory_is_the_one_a_process_sees_there() {
        let root = root("seen");
        let pfx = open(&root.join("pfx")).unwrap();
        assert!(seen_by(pfx.as_fd(), std::process::id(), &root.join("pfx")));
        assert!(!seen_by(pfx.as_fd(), std::process::id(), &root.join("elsewhere")));
        let _ = std::fs::remove_dir_all(&root);
    }
}
