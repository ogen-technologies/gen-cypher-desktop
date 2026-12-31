//! Rules for retiring a plaintext name. All checks use the already open
//! descriptors and run again before removal. They never change permissions.
use crate::{
    error::*,
    storage::{self, Directory},
};
use std::{
    fs::{File, Metadata},
    os::unix::{fs::MetadataExt, io::AsRawFd},
    path::Path,
};

impl Directory {
    pub fn safe_replace(&self, source: &File) -> Result<()> {
        let d = self.0.metadata()?;
        let m = source.metadata()?;
        let uid = unsafe { libc::geteuid() };
        check(m.nlink() != 0, CHANGED)?;
        check(m.nlink() == 1, SOURCE_LINKS)?;
        check(m.uid() == uid, SOURCE_OWNER)?;
        check(d.uid() == uid, DIRECTORY_OWNER)?;
        check(d.mode() & 0o002 == 0, SHARED_DIRECTORY)?;
        check(m.mode() & 0o002 == 0, SHARED_SOURCE)?;
        if (d.mode() | m.mode()) & 0o020 != 0 {
            let gid = unsafe { libc::getegid() };
            for (file, meta) in [(&self.0, &d), (source, &m)] {
                if meta.mode() & 0o020 != 0 {
                    check_group_write(file, meta, gid)?;
                }
            }
            check(private_group(uid, gid), UNSAFE_REPLACEMENT)?;
        }
        check(
            unsafe { libc::flock(source.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0,
            SOURCE_BUSY,
        )
    }
}

fn check_group_write(file: &File, meta: &Metadata, gid: u32) -> Result<()> {
    check(meta.gid() == gid, UNSAFE_REPLACEMENT)?;
    // Only make the user-private-group exception on local Unix filesystems.
    let mut info = std::mem::MaybeUninit::uninit();
    check(
        unsafe { libc::fstatfs(file.as_raw_fd(), info.as_mut_ptr()) } == 0
            && matches!(
                unsafe { info.assume_init() }.f_type,
                libc::EXT4_SUPER_MAGIC
                    | libc::BTRFS_SUPER_MAGIC
                    | libc::XFS_SUPER_MAGIC
                    | libc::TMPFS_MAGIC
                    | libc::F2FS_SUPER_MAGIC
                    | libc::OVERLAYFS_SUPER_MAGIC
            ),
        UNSAFE_REPLACEMENT,
    )?;
    // With an extended access ACL, the group bits describe its mask. A named
    // user or another group may be able to write regardless of the owning GID.
    let acl = unsafe {
        libc::fgetxattr(
            file.as_raw_fd(),
            c"system.posix_acl_access".as_ptr(),
            std::ptr::null_mut(),
            0,
        )
    };
    check(
        acl < 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ENODATA),
        REPLACEMENT_ACL,
    )
}

// Avoid account enumeration over the network. Support the standard local
// Ubuntu configuration, including a dormant SSSD provider. Unknown account
// sources, active domains and unreadable files keep the conservative refusal.
fn local_sources(config: &str) -> bool {
    let mut databases = std::collections::HashSet::new();
    for line in config.lines() {
        let Some((db, rest)) = line.split('#').next().unwrap_or("").split_once(':') else {
            continue;
        };
        let db = db.trim();
        if !matches!(db, "passwd" | "group" | "initgroups") {
            continue;
        }
        let mut sources = rest.split_whitespace();
        if !databases.insert(db) || sources.next() != Some("files") {
            return false;
        }
        for source in sources {
            match source {
                "systemd" => (),
                "sss"
                    if ["/var/lib/sss/pipes/nss", "/etc/sssd/sssd.conf"]
                        .iter()
                        .all(|p| matches!(Path::new(p).try_exists(), Ok(false))) => {}
                _ => return false,
            }
        }
    }
    databases.contains("passwd") && databases.contains("group")
}

pub(crate) fn private_group(uid: u32, gid: u32) -> bool {
    fn config(path: &str) -> Option<String> {
        String::from_utf8(storage::small(Path::new(path), 1024 * 1024).ok()?).ok()
    }
    uid == gid
        && (1000..=60000).contains(&uid)
        && config("/etc/nsswitch.conf").is_some_and(|s| local_sources(&s))
        && config("/etc/passwd")
            .zip(config("/etc/group"))
            .is_some_and(|(users, groups)| sole_member(uid, &users, &groups) == Some(true))
}

// A group with an empty member list can still be shared as another user's
// primary group. Check both account databases and reject duplicate records.
fn sole_member(uid: u32, users: &str, groups: &str) -> Option<bool> {
    let records = |line: &&str| !line.is_empty() && !line.starts_with('#');
    let mut owner = None;
    for line in users.lines().filter(records) {
        let mut fields = line.split(':');
        let name = fields.next()?;
        let user = fields.nth(1)?.parse::<u32>().ok()?;
        let primary = fields.next()?.parse::<u32>().ok()?;
        if (primary == uid || user == uid)
            && (user != uid || primary != uid || name.is_empty() || owner.replace(name).is_some())
        {
            return Some(false);
        }
    }
    let owner = owner?;
    let mut found = false;
    for line in groups.lines().filter(records) {
        let mut fields = line.split(':');
        let name = fields.next()?;
        let password = fields.next()?;
        let gid = fields.next()?.parse::<u32>().ok()?;
        let members = fields.next()?;
        if gid == uid || name == owner {
            if found
                || name != owner
                || gid != uid
                || !matches!(password, "x" | "!" | "*")
                || (!members.is_empty() && members != owner)
                || fields.next().is_some()
            {
                return Some(false);
            }
            found = true;
        }
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_primary_group_requires_both_account_databases() {
        let user = "alice:x:1000:1000::/:/bin/sh";
        let group = "alice:x:1000:";
        assert_eq!(sole_member(1000, user, group), Some(true));
        assert_eq!(sole_member(1000, user, "alice:x:1000:alice"), Some(true));
        for other in [
            "alice:x:1000:bob",
            "alice:x:1000:alice,bob",
            "staff:x:1000:",
            "alice:x:51:",
            "alice:x:1000:\nother:x:1000:",
            "alice::1000:",
        ] {
            assert_ne!(sole_member(1000, user, other), Some(true));
        }
        for other in [
            "bob:x:1001:1000::/:/bin/sh",
            "alice:x:1000:1001::/:/bin/sh",
            "invalid",
        ] {
            assert_ne!(
                sole_member(1000, &format!("{user}\n{other}"), group),
                Some(true)
            );
        }
        assert!(local_sources("passwd: files systemd\ngroup: files"));
        for other in [
            "group: files ldap",
            "group: files\ninitgroups: nis",
            "group: files\ngroup: compat",
            "",
        ] {
            assert!(!local_sources(&format!("passwd: files\n{other}")));
        }
    }

    #[test]
    fn extended_acl_mask_is_not_mistaken_for_a_personal_group() {
        let root = tempfile::tempdir().unwrap();
        let dir = Directory::new(root.path()).unwrap();
        let source = tempfile::NamedTempFile::new_in(root.path()).unwrap();
        // Linux POSIX ACL xattr v2. An explicit rwx mask gives the directory
        // mode 0775, though the owning group only has r-x.
        let mut acl = 2u32.to_le_bytes().to_vec();
        for (tag, mode) in [(1u16, 7u16), (4, 5), (16, 7), (32, 5)] {
            acl.extend(tag.to_le_bytes());
            acl.extend(mode.to_le_bytes());
            acl.extend(u32::MAX.to_le_bytes());
        }
        let result = unsafe {
            libc::fsetxattr(
                dir.0.as_raw_fd(),
                c"system.posix_acl_access".as_ptr(),
                acl.as_ptr().cast(),
                acl.len(),
                0,
            )
        };
        if result != 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::EOPNOTSUPP) {
            eprintln!("ACL fixture unavailable on this filesystem");
            return;
        }
        assert_eq!(result, 0);
        assert_eq!(dir.0.metadata().unwrap().mode() & 0o777, 0o775);
        assert_eq!(dir.safe_replace(source.as_file()), Err(REPLACEMENT_ACL));
    }

    #[test]
    fn shared_writes_and_busy_files_keep_distinct_diagnostics() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let dir = Directory::new(root.path()).unwrap();
        let file = tempfile::NamedTempFile::new_in(root.path()).unwrap();
        let second = File::open(file.path()).unwrap();
        dir.0
            .set_permissions(std::fs::Permissions::from_mode(0o777))
            .unwrap();
        assert_eq!(dir.safe_replace(&second), Err(SHARED_DIRECTORY));
        dir.0
            .set_permissions(std::fs::Permissions::from_mode(0o700))
            .unwrap();
        second
            .set_permissions(std::fs::Permissions::from_mode(0o606))
            .unwrap();
        assert_eq!(dir.safe_replace(&second), Err(SHARED_SOURCE));
        second
            .set_permissions(std::fs::Permissions::from_mode(0o600))
            .unwrap();
        dir.safe_replace(file.as_file()).unwrap();
        assert_eq!(dir.safe_replace(&second), Err(SOURCE_BUSY));
    }
}
