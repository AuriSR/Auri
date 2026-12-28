//! The filesystems that are mounted, and how full they are: those that hold
//! the user's files, not the ones the kernel, containers and packages make up.

use crate::resources::{sayable, text, usage};
use auri_i18n::{Filesystem, FilesystemPlace, Usage};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long all of them together have to say how full they are. A server
/// that is gone may never answer, and the thread that asked it waits with it.
const ANSWER: Duration = Duration::from_secs(1);
/// The most that are reported.
const MOST: usize = 64;

/// The folders asked about that have not been answered for: they are not asked again.
pub(crate) type Asking = Arc<Mutex<HashSet<String>>>;

/// Types that are no storage.
const NO_STORAGE: &[&str] = &[
    "autofs",
    "binfmt_misc",
    "bpf",
    "cgroup",
    "cgroup2",
    "configfs",
    "debugfs",
    "devpts",
    "devtmpfs",
    "efivarfs",
    "fuse.doc",
    "fuse.gvfsd-fuse",
    "fuse.lxcfs",
    "fuse.portal",
    "fuse.revokefs-fuse",
    "fusectl",
    "hugetlbfs",
    "mqueue",
    "nfsd",
    "nsfs",
    "overlay",
    "proc",
    "pstore",
    "ramfs",
    "rpc_pipefs",
    "securityfs",
    "selinuxfs",
    "squashfs",
    "sunrpc",
    "sysfs",
    "tmpfs",
    "tracefs",
];

/// Types that are on another computer.
const NETWORK: &[&str] = &[
    "9p",
    "afs",
    "ceph",
    "cifs",
    "davfs",
    "fuse.curlftpfs",
    "fuse.glusterfs",
    "fuse.rclone",
    "fuse.s3fs",
    "fuse.sshfs",
    "glusterfs",
    "lustre",
    "ncpfs",
    "nfs",
    "nfs4",
    "smb3",
    "smbfs",
    "sshfs",
    "virtiofs",
];

/// Folders whose filesystems are not the user's.
const NOT_THE_USERS: &[&str] =
    &["/.vm", "/dev", "/proc", "/run/docker", "/snap", "/sys", "/var/lib/containerd", "/var/lib/containers", "/var/lib/docker"];

/// Where removable media are mounted.
const MEDIA: &[&str] = &["/media", "/run/media"];

#[derive(Clone, Debug, PartialEq, Eq)]
struct Mount {
    folder: String,
    kind: String,
    source: String,
}

/// The filesystems and how full they are; `None` when the kernel does not say what is mounted.
pub(crate) fn filesystems(root: &Path, asking: &Asking) -> Option<Vec<Filesystem>> {
    let mounts = chosen(mounts(&text(&root.join("proc/self/mountinfo"))?), &|source| removable(root, source));
    let usages = ask(mounts.iter().map(|(mount, _)| mount.folder.clone()).collect(), asking, ANSWER, how_full);
    let all = mounts.into_iter().map(|(mount, place)| {
        let usage = usages.get(&mount.folder).copied().flatten();
        Some(Filesystem { mounted_on: sayable(&mount.folder)?, kind: sayable(&mount.kind)?, place, usage })
    });
    Some(all.flatten().collect())
}

/// What is mounted, from `/proc/self/mountinfo`.
fn mounts(mountinfo: &str) -> Vec<Mount> {
    let of_line = |line: &str| {
        let (mount, filesystem) = line.split_once(" - ")?;
        let mut filesystem = filesystem.split(' ');
        Some(Mount { folder: unescaped(mount.split(' ').nth(4)?), kind: unescaped(filesystem.next()?), source: unescaped(filesystem.next()?) })
    };
    mountinfo.lines().filter_map(of_line).collect()
}

/// The kernel writes a space, a tab, a line's end and a backslash as `\` and three octal digits.
fn unescaped(field: &str) -> String {
    let mut bytes = Vec::with_capacity(field.len());
    let mut rest = field.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        let code =
            (first == b'\\').then(|| after.get(..3)).flatten().and_then(|digits| u8::from_str_radix(std::str::from_utf8(digits).ok()?, 8).ok());
        match code {
            Some(code) => {
                bytes.push(code);
                rest = &after[3..];
            }
            None => {
                bytes.push(first);
                rest = after;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn within(folder: &str, of: &str) -> bool {
    folder.strip_prefix(of).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Those that hold the user's files, each once, in the order they are said:
/// the root, the computer's own, removable ones, those on the network.
fn chosen(mounts: Vec<Mount>, removable: &dyn Fn(&str) -> bool) -> Vec<(Mount, FilesystemPlace)> {
    // What is mounted on a folder later hides what was there.
    let seen: HashMap<String, Mount> = mounts.into_iter().map(|mount| (mount.folder.clone(), mount)).collect();
    let mut each: HashMap<(String, String), (Mount, FilesystemPlace)> = HashMap::new();
    for mount in seen.into_values() {
        // davfs2 has no type of its own, but an address for a source.
        let address = mount.kind == "fuse" && mount.source.contains("://");
        let network = address || NETWORK.contains(&mount.kind.as_str());
        let device = mount.source.starts_with("/dev/") && !mount.source.starts_with("/dev/loop");
        let users = !NO_STORAGE.contains(&mount.kind.as_str()) && !NOT_THE_USERS.iter().any(|of| within(&mount.folder, of));
        if mount.folder != "/" && !(users && (network || device || mount.kind == "zfs")) {
            continue;
        }
        let place = if network {
            FilesystemPlace::Network
        } else if MEDIA.iter().any(|of| within(&mount.folder, of)) || (device && removable(&mount.source)) {
            FilesystemPlace::Removable
        } else {
            FilesystemPlace::Local
        };
        // One device may be mounted on many folders, as the subvolumes of
        // Btrfs are: it is one filesystem, by the shortest of them.
        let key = if network { (mount.source.clone(), mount.folder.clone()) } else { (mount.source.clone(), String::new()) };
        let shorter = |known: &Mount| (mount.folder.len(), &mount.folder) <= (known.folder.len(), &known.folder);
        if each.get(&key).is_none_or(|(known, _)| shorter(known)) {
            each.insert(key, (mount, place));
        }
    }
    let mut all: Vec<_> = each.into_values().collect();
    let order = |place: FilesystemPlace| match place {
        FilesystemPlace::Local => 0,
        FilesystemPlace::Removable => 1,
        FilesystemPlace::Network => 2,
    };
    all.sort_by(|(a, at), (b, bt)| (a.folder != "/", order(*at), &a.folder).cmp(&(b.folder != "/", order(*bt), &b.folder)));
    all.truncate(MOST);
    all
}

/// Whether the kernel says that a device can be taken out. A partition's word is that of its disk.
fn removable(root: &Path, source: &str) -> bool {
    let Some(device) = source.strip_prefix("/dev/") else { return false };
    // A name such as /dev/disk/by-label/STICK stands for another.
    let named = std::fs::canonicalize(root.join("dev").join(device)).ok();
    let name = named.as_deref().unwrap_or(Path::new(device)).file_name();
    let Some(folder) = name.and_then(|name| std::fs::canonicalize(root.join("sys/class/block").join(name)).ok()) else { return false };
    let disk = if folder.join("partition").exists() { folder.parent().unwrap_or(&folder) } else { &folder };
    text(&disk.join("removable")).as_deref() == Some("1")
}

/// How full each folder's filesystem is, as far as they answer in time.
fn ask(folders: Vec<String>, asking: &Asking, within: Duration, how_full: fn(&str) -> Option<Usage>) -> HashMap<String, Option<Usage>> {
    let until = Instant::now() + within;
    let (tell, told) = mpsc::channel();
    for folder in folders {
        if !asking.lock().unwrap_or_else(PoisonError::into_inner).insert(folder.clone()) {
            continue;
        }
        let (tell, asked, of) = (tell.clone(), asking.clone(), folder.clone());
        let thread = std::thread::Builder::new().name("auri-storage".into()).spawn(move || {
            let usage = how_full(&of);
            asked.lock().unwrap_or_else(PoisonError::into_inner).remove(&of);
            let _ = tell.send((of, usage));
        });
        if thread.is_err() {
            asking.lock().unwrap_or_else(PoisonError::into_inner).remove(&folder);
        }
    }
    drop(tell);
    let mut answers = HashMap::new();
    while let Ok((folder, usage)) = told.recv_timeout(until.saturating_duration_since(Instant::now())) {
        answers.insert(folder, usage);
    }
    answers
}

fn how_full(folder: &str) -> Option<Usage> {
    let told = rustix::fs::statvfs(folder).ok()?;
    if told.f_blocks == 0 {
        return None;
    }
    let bytes = |blocks: u64| blocks.saturating_mul(told.f_frsize);
    let used = told.f_blocks.saturating_sub(told.f_bfree);
    // In percent of what the user can have, as df counts: some is kept for the system.
    Some(usage(bytes(used), bytes(told.f_blocks), bytes(used.saturating_add(told.f_bavail))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resources::tests::Files;

    fn mount(folder: &str, kind: &str, source: &str) -> Mount {
        Mount { folder: folder.into(), kind: kind.into(), source: source.into() }
    }

    #[test]
    fn what_is_mounted_is_read_with_the_spaces_in_its_names() {
        let read = mounts(
            "34 2 0:31 /@ / rw,noatime shared:1 - btrfs /dev/mapper/root rw\n\
             90 34 8:17 / /run/media/ada/My\\040Stick rw - vfat /dev/sdb1 rw\n\
             91 34 0:50 / /mnt/a\\134b rw shared:2 master:1 - nfs4 nas:/files rw\nnonsense",
        );
        assert_eq!(
            read,
            [
                mount("/", "btrfs", "/dev/mapper/root"),
                mount("/run/media/ada/My Stick", "vfat", "/dev/sdb1"),
                mount("/mnt/a\\b", "nfs4", "nas:/files")
            ]
        );
        assert_eq!(unescaped("end\\04"), "end\\04", "what is no code stays");
    }

    #[test]
    fn only_filesystems_with_the_users_files_are_reported_each_once_the_root_first() {
        let all = vec![
            mount("/proc", "proc", "proc"),
            mount("/home", "btrfs", "/dev/mapper/root"),
            mount("/", "btrfs", "/dev/mapper/root"),
            mount("/var/log", "btrfs", "/dev/mapper/root"),
            mount("/mnt/nas", "autofs", "/etc/auto.nas"),
            mount("/mnt/nas", "nfs4", "nas:/files"),
            mount("/snap/core/1", "squashfs", "/dev/loop3"),
            mount("/snapshots", "ext4", "/dev/sdc1"),
            mount("/data/image", "ext4", "/dev/loop7"),
            mount("/run/media/ada/STICK", "vfat", "/dev/sdb1"),
            mount("/backup", "ext4", "/dev/sdd1"),
            mount("/boot", "vfat", "/dev/nvme0n1p1"),
            mount("/var/lib/docker/btrfs", "btrfs", "/dev/sde1"),
            mount("/tank", "zfs", "tank"),
            mount("/run/user/1000/doc", "fuse.portal", "portal"),
            mount("/mnt/web", "fuse", "https://cloud.example/files"),
            mount("/mnt/other", "fuse", "something"),
        ];
        let said: Vec<_> = chosen(all, &|source| source == "/dev/sdd1").into_iter().map(|(mount, place)| (mount.folder, place)).collect();
        use FilesystemPlace::*;
        let expected = [
            ("/", Local),
            ("/boot", Local),
            ("/snapshots", Local),
            ("/tank", Local),
            ("/backup", Removable),
            ("/run/media/ada/STICK", Removable),
            ("/mnt/nas", Network),
            ("/mnt/web", Network),
        ];
        assert_eq!(said, expected.map(|(folder, place)| (folder.to_string(), place)));
        // The root is reported whatever it is: in a container it is an overlay.
        assert_eq!(chosen(vec![mount("/", "overlay", "overlay")], &|_| false).len(), 1);
    }

    #[test]
    fn a_partition_is_removable_when_its_disk_is() {
        let files = Files::new("removable");
        files.write("sys/devices/usb/block/sdb/removable", "1");
        files.write("sys/devices/usb/block/sdb/sdb1/partition", "1");
        files.write("sys/devices/pci/block/sda/removable", "0");
        files.link("sys/class/block/sdb1", "sys/devices/usb/block/sdb/sdb1");
        files.link("sys/class/block/sda", "sys/devices/pci/block/sda");
        files.write("dev/sdb1", "");
        files.link("dev/disk/by-label/STICK", "dev/sdb1");
        assert!(removable(files.root(), "/dev/sdb1") && removable(files.root(), "/dev/disk/by-label/STICK"));
        assert!(!removable(files.root(), "/dev/sda") && !removable(files.root(), "/dev/sdz") && !removable(files.root(), "tank"));
    }

    #[test]
    fn a_filesystem_that_does_not_answer_holds_nothing_up_and_is_not_asked_again() {
        fn slow(folder: &str) -> Option<Usage> {
            if folder == "/gone" {
                std::thread::sleep(Duration::from_secs(20));
            }
            Some(usage(1, 2, 2))
        }
        let asking = Asking::default();
        let folders = || vec!["/".to_string(), "/gone".to_string()];
        for _ in 0..2 {
            let started = Instant::now();
            let answers = ask(folders(), &asking, Duration::from_millis(200), slow);
            assert!(started.elapsed() < Duration::from_secs(10));
            assert_eq!(answers.into_iter().collect::<Vec<_>>(), [("/".to_string(), Some(usage(1, 2, 2)))]);
            assert_eq!(asking.lock().unwrap().iter().collect::<Vec<_>>(), ["/gone"]);
        }
    }

    #[test]
    fn the_root_says_how_full_it_is() {
        let root = how_full("/").unwrap();
        assert!(root.total > 0 && root.used <= root.total && (0.0..=100.0).contains(&root.percent));
        assert_eq!(how_full("/no/such/folder"), None);
    }
}
