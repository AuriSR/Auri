//! Whether programs may be run from the add-ons kept in a store: its
//! directories are the user's own, and nobody else can write to them, nor
//! put another directory in the place of one on the way to them. It is
//! asked every time the add-ons are looked at or changed, not once: a
//! directory that is not there yet is made then, as the user's alone, so
//! that nobody else can make it later.
//!
//! A directory the group may write to is the user's alone too when that
//! group is the user's own private one (as where every user has a group of
//! their name, and directories are made writable by it): the user's primary
//! group, of the user's name, which nobody else is in.

use crate::store::Store;
use std::fs;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::Path;

/// Writable by others, and by the group.
const OTHERS_WRITE: u32 = 0o002;
const GROUP_WRITE: u32 = 0o020;
/// Only the owner of an entry may take it away or rename it.
const STICKY: u32 = 0o1000;

impl Store {
    /// Whether the add-ons of this store may be run and changed; their
    /// directory is made, as the user's alone, when it is not there.
    pub fn own(&self) -> bool {
        let Ok(me) = fs::metadata("/proc/self").map(|m| m.uid()) else { return false };
        let read = |file: &str| fs::read_to_string(file).unwrap_or_default();
        self.owned(me, private_group(me, &read("/etc/passwd"), &read("/etc/group")))
    }

    /// [`Store::own`], for user `me` whose private group is `private`.
    fn owned(&self, me: u32, private: Option<u32>) -> bool {
        let addons = self.dir();
        let (Some(root), Some(name)) = (addons.parent(), addons.file_name()) else { return false };
        let made = |dir: &Path, recursive: bool| match fs::DirBuilder::new().recursive(recursive).mode(0o700).create(dir) {
            Ok(()) => true,
            Err(e) => e.kind() == std::io::ErrorKind::AlreadyExists,
        };
        // Nobody but the user may write to it: not others, nor a group but the user's private one.
        let closed = |m: &fs::Metadata| m.mode() & OTHERS_WRITE == 0 && (m.mode() & GROUP_WRITE == 0 || Some(m.gid()) == private);
        let alone = |dir: &Path| fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir() && m.uid() == me && closed(&m));
        // The directories on the way are root's or the user's; one others may write to
        // keeps what is in it as its owner left it only when it is sticky (as /tmp).
        let on_the_way = |dir: &Path| fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir() && (m.uid() == me || m.uid() == 0) && (closed(&m) || m.mode() & STICKY != 0));
        if !made(root, true) {
            return false;
        }
        // Where the links lead is what is read.
        let Ok(real) = fs::canonicalize(root) else { return false };
        // Nothing is made in a directory that is not the user's alone.
        if !alone(&real) || !real.ancestors().skip(1).all(on_the_way) {
            return false;
        }
        let addons = real.join(name);
        made(&addons, false) && alone(&addons)
    }
}

/// The private group of user `uid`, from `/etc/passwd` and `/etc/group` as `passwd` and `group`: the user's
/// primary group when it has the user's name, and no other user is in it, as a member or by their primary group.
fn private_group(uid: u32, passwd: &str, group: &str) -> Option<u32> {
    let users: Vec<(&str, u32, u32)> = passwd
        .lines()
        .filter_map(|line| {
            let mut fields = line.split(':');
            let name = fields.next()?;
            let (uid, gid) = (fields.nth(1)?.parse().ok()?, fields.next()?.parse().ok()?);
            Some((name, uid, gid))
        })
        .collect();
    let &(name, _, gid) = users.iter().find(|(_, u, _)| *u == uid)?;
    if users.iter().any(|(_, u, g)| *g == gid && *u != uid) {
        return None;
    }
    let mut named = group.lines().map(|line| line.split(':').collect::<Vec<_>>()).filter(|f| f.get(2).and_then(|g| g.parse::<u32>().ok()) == Some(gid));
    let fields = named.next()?;
    let members = fields.get(3).copied().unwrap_or_default();
    let alone = members.split(',').all(|m| m.trim().is_empty() || m.trim() == name);
    (named.next().is_none() && fields[0] == name && alone).then_some(gid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundle::tests::Scratch;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_store_not_there_yet_is_made_as_the_users_alone() {
        let scratch = Scratch::new("trust-made");
        let store = Store::new(scratch.0.join("missing/config"));
        assert!(store.own());
        for dir in [scratch.0.join("missing"), scratch.0.join("missing/config"), store.dir()] {
            assert_eq!(fs::metadata(&dir).expect("made").permissions().mode() & 0o777, 0o700, "{}", dir.display());
        }
    }

    #[test]
    fn a_store_others_can_write_to_is_not_the_users() {
        let scratch = Scratch::new("trust-open");
        let store = Store::new(scratch.0.join("config"));
        assert!(store.own());
        let set = |dir: &Path, mode: u32| fs::set_permissions(dir, fs::Permissions::from_mode(mode)).expect("mode");
        // The add-ons' directory, then the one it is in, then one on the way, writable by others.
        set(&store.dir(), 0o777);
        assert!(!store.own());
        set(&store.dir(), 0o720);
        let me = fs::metadata("/proc/self").unwrap().uid();
        let gid = fs::metadata(store.dir()).unwrap().gid();
        assert!(!store.owned(me, None), "writable by a group that is not the user's private one");
        assert!(!store.owned(me, Some(gid + 1)), "writable by another group");
        set(&store.dir(), 0o700);
        assert!(store.own());
        set(&scratch.0.join("config"), 0o757);
        assert!(!store.own());
        set(&scratch.0.join("config"), 0o700);
        set(&scratch.0, 0o777);
        assert!(!store.own(), "another could put a directory of theirs in its place");
        set(&scratch.0, 0o1777);
        assert!(store.own(), "a sticky directory keeps what is in it as its owner left it");
        set(&scratch.0, 0o755);
    }

    #[test]
    fn a_store_the_users_private_group_can_write_to_is_the_users() {
        let scratch = Scratch::new("trust-group");
        let store = Store::new(scratch.0.join("config"));
        let me = fs::metadata("/proc/self").unwrap().uid();
        let gid = fs::metadata(&scratch.0).unwrap().gid();
        assert!(store.owned(me, Some(gid)));
        // As made where the umask is 002: the add-ons' directory and the one it is in.
        for dir in [store.dir(), scratch.0.join("config")] {
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o775)).expect("mode");
        }
        assert!(store.owned(me, Some(gid)), "writable by the user's private group");
        assert!(!store.owned(me, None), "writable by a group of others");
        // Others may never write to it.
        fs::set_permissions(store.dir(), fs::Permissions::from_mode(0o777)).expect("mode");
        assert!(!store.owned(me, Some(gid)));
    }

    #[test]
    fn a_private_group_has_the_users_name_and_nobody_else_in_it() {
        let passwd = "root:x:0:0::/root:/bin/bash\neve:x:1000:1000::/home/eve:/bin/bash\nana:x:1001:100::/home/ana:/bin/sh\nbo:x:1002:100::/home/bo:/bin/sh\n";
        let group = "root:x:0:\nusers:x:100:\neve:x:1000:\nwheel:x:998:eve\n";
        assert_eq!(private_group(1000, passwd, group), Some(1000));
        assert_eq!(private_group(1000, passwd, "root:x:0:\neve:x:1000:eve\n"), Some(1000), "the user listed in it");
        assert_eq!(private_group(1000, passwd, "eve:x:1000:eve,ana\n"), None, "another in it");
        assert_eq!(private_group(1000, passwd, "staff:x:1000:\n"), None, "not of the user's name");
        assert_eq!(private_group(1000, passwd, "root:x:0:\n"), None, "not there");
        // A group users share as their primary one.
        assert_eq!(private_group(1001, passwd, "ana:x:100:\n"), None);
        let shared = format!("{passwd}carl:x:1003:1000::/home/carl:/bin/sh\n");
        assert_eq!(private_group(1000, &shared, group), None, "another's primary group too");
        assert_eq!(private_group(4242, passwd, group), None, "a user not in the file");
    }

    #[test]
    fn an_add_ons_directory_that_is_a_link_is_not_the_users() {
        let scratch = Scratch::new("trust-link");
        let elsewhere = scratch.0.join("elsewhere");
        fs::create_dir_all(&elsewhere).expect("made");
        fs::create_dir_all(scratch.0.join("config")).expect("made");
        std::os::unix::fs::symlink(&elsewhere, scratch.0.join("config/addons")).expect("link");
        assert!(!Store::new(scratch.0.join("config")).own());
    }

    #[test]
    fn nothing_is_made_in_a_directory_others_can_write_to() {
        let scratch = Scratch::new("trust-shared");
        fs::set_permissions(&scratch.0, fs::Permissions::from_mode(0o1777)).expect("mode");
        let store = Store::new(scratch.0.clone());
        assert!(!store.own());
        assert!(!store.dir().exists());
        fs::set_permissions(&scratch.0, fs::Permissions::from_mode(0o755)).expect("mode");
    }

    /// A store another user could have planted between Auri's start and a
    /// later look runs nothing, and cannot be changed.
    #[test]
    fn a_store_others_came_to_write_to_after_it_was_trusted_runs_nothing() {
        let scratch = Scratch::new("trust-later");
        let store = Store::new(scratch.0.join("config"));
        assert!(store.own());
        let source = crate::bundle::tests::lay_out(&scratch.0, "clock", "1.0.0");
        store.install(&source, "0.1.0").expect("installed");
        assert_eq!(store.installed("0.1.0").0.len(), 1);
        fs::set_permissions(store.dir(), fs::Permissions::from_mode(0o777)).expect("mode");
        assert_eq!(store.installed("0.1.0"), (Vec::new(), Vec::new()));
        assert!(matches!(store.set_enabled("clock", false), Err(crate::StoreError::Io(_))));
        assert!(store.install(&source, "0.1.0").is_err());
        fs::set_permissions(store.dir(), fs::Permissions::from_mode(0o700)).expect("mode");
    }
}
