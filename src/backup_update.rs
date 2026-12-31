//! Updating a complete portable keyring is a separate, native-only operation.
//! The existing backup remains recoverable until readback of its replacement.
use super::Ring;
use crate::{
    envelope::{BUNDLE, MAX_INPUT},
    error::*,
    storage::{self, Directory, Stamp},
};
use std::{
    ffi::CString,
    fs::{self, File},
    io::Write,
    os::unix::{
        ffi::OsStrExt,
        fs::{FileExt, MetadataExt},
    },
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

// A concurrent fork can keep a duplicate descriptor until exec. Release our
// flock at the end of the transaction even while that duplicate is still open.
struct BackupFile(File);

impl std::ops::Deref for BackupFile {
    type Target = File;
    fn deref(&self) -> &File {
        &self.0
    }
}

impl Drop for BackupFile {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

struct Destination {
    directory: Directory,
    target: PathBuf,
    old: BackupFile,
    expected: Stamp,
}

fn matches_file(path: &Path, file: &File) -> bool {
    matches!((fs::symlink_metadata(path), file.metadata()), (Ok(a), Ok(b))
        if a.is_file() && a.nlink() == 1 && storage::stamp(&a) == storage::stamp(&b))
}

// An exchange can move ctime forward. All other fields must be unchanged,
// and the complete new stamp must remain stable through finalization.
fn exchanged_stamp(file: &File, before: Stamp) -> Result<Stamp> {
    let after = storage::stamp(&file.metadata().map_err(|_| BUNDLE_RECOVERY)?);
    let (dev, ino, size, seconds, nanos, _, _) = before;
    check(
        after == (dev, ino, size, seconds, nanos, after.5, after.6),
        BUNDLE_RECOVERY,
    )?;
    Ok(after)
}

fn exchange(a: &Path, b: &Path) -> Result<()> {
    // Both names are anchored in the same pinned directory descriptor.
    let a = CString::new(a.as_os_str().as_bytes()).map_err(|_| INVALID)?;
    let b = CString::new(b.as_os_str().as_bytes()).map_err(|_| INVALID)?;
    if unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            a.as_ptr(),
            libc::AT_FDCWD,
            b.as_ptr(),
            libc::RENAME_EXCHANGE,
        )
    } != 0
    {
        return Err(match std::io::Error::last_os_error().raw_os_error() {
            Some(libc::ENOSPC | libc::EDQUOT) => NO_SPACE,
            Some(libc::ENOENT) => BUNDLE_CHANGED,
            _ => BUNDLE_TARGET,
        });
    }
    Ok(())
}

impl Destination {
    fn open(path: &Path, expected: Stamp) -> Result<Self> {
        check(
            path.extension().is_some_and(|e| e == "kring"),
            BUNDLE_TARGET,
        )?;
        let directory = Directory::new(path.parent().ok_or(INVALID)?)?;
        let target = directory.target(path)?;
        let old = storage::regular(path).map_err(|_| BUNDLE_CHANGED)?;
        let destination = Self {
            directory,
            target,
            old: BackupFile(old),
            expected,
        };
        destination.check_current(path)?;
        Ok(destination)
    }

    fn check_current(&self, path: &Path) -> Result<()> {
        Directory::check_location(path.parent().ok_or(INVALID)?, self.directory.location()?)?;
        check(
            storage::stamp(&self.old.metadata()?) == self.expected
                && matches_file(&self.target, &self.old),
            BUNDLE_CHANGED,
        )?;
        self.directory
            .safe_replace(&self.old)
            .map_err(|e| if e == SOURCE_BUSY { e } else { BUNDLE_TARGET })
    }

    fn publish(
        self,
        path: &Path,
        bytes: &[u8],
        cancelled: &AtomicBool,
        finalize: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let mut tmp = tempfile::Builder::new()
            .prefix(".gcypher-update-")
            .suffix(".kring")
            .tempfile_in(self.directory.proc())?;
        tmp.write_all(bytes)?;
        tmp.as_file().sync_all()?;
        self.directory.safe_replace(tmp.as_file())?;
        let staged = storage::stamp(&tmp.as_file().metadata()?);
        let mut readback = vec![0; bytes.len()];
        tmp.as_file().read_exact_at(&mut readback, 0)?;
        check(
            readback == bytes && matches_file(tmp.path(), tmp.as_file()),
            BUNDLE_CHANGED,
        )?;
        self.check_current(path)?;
        check(!cancelled.load(Ordering::Acquire), CANCEL)?;

        // Disable automatic deletion *before* exchanging names. The staging
        // name will hold the previous backup, including across a crash.
        let (new, stage) = tmp.keep().map_err(|e| e.error)?;
        let new = BackupFile(new);
        if let Err(e) = crate::operation::checkpoint().and_then(|()| exchange(&stage, &self.target))
        {
            if matches_file(&stage, &new) {
                fs::remove_file(stage)?;
            }
            return Err(e);
        }
        let old_stamp = exchanged_stamp(&self.old, self.expected)?;
        let new_stamp = exchanged_stamp(&new, staged)?;
        let intact = || {
            matches_file(&stage, &self.old)
                && matches_file(&self.target, &new)
                && self
                    .old
                    .metadata()
                    .is_ok_and(|m| storage::stamp(&m) == old_stamp)
                && new
                    .metadata()
                    .is_ok_and(|m| storage::stamp(&m) == new_stamp)
        };
        check(intact(), BUNDLE_RECOVERY)?;
        let commit = (|| {
            self.directory.sync()?;
            check(!cancelled.load(Ordering::Acquire), CANCEL)?;
            Directory::check_location(path.parent().ok_or(INVALID)?, self.directory.location()?)?;
            finalize()
        })();
        // On a concurrent namespace change leave both versions for recovery.
        check(intact(), BUNDLE_RECOVERY)?;
        if commit.is_err() {
            exchange(&stage, &self.target).map_err(|_| BUNDLE_RECOVERY)?;
            self.directory.sync().map_err(|_| BUNDLE_RECOVERY)?;
            check(
                matches_file(&stage, &new) && matches_file(&self.target, &self.old),
                BUNDLE_RECOVERY,
            )?;
        }
        fs::remove_file(stage).map_err(|_| BUNDLE_RECOVERY)?;
        self.directory.sync().map_err(|_| BUNDLE_RECOVERY)?;
        commit
    }
}

impl Ring {
    pub fn update_bundle(
        &mut self,
        path: &Path,
        password: &[u8],
        expected: Stamp,
        cancelled: &AtomicBool,
    ) -> Result<()> {
        let destination = Destination::open(path, expected)?;
        {
            let previous = storage::read_bounded(destination.old.try_clone()?, MAX_INPUT)?;
            check(previous.starts_with(BUNDLE), BUNDLE_TARGET)?;
            let mut isolated = Self::session()?;
            isolated.restore_bytes(&previous, password).map_err(|e| {
                if e == AUTH || e == INVALID {
                    BUNDLE_AUTH
                } else {
                    e
                }
            })?;
            // Names and local ring IDs change on import. The vault validates
            // each unsealed fingerprint and key width in the portable file.
            check(
                isolated
                    .data
                    .entries
                    .iter()
                    .all(|e| self.entry(&e.id).is_ok_and(|entry| entry.bytes == e.bytes)),
                BUNDLE_MISSING_KEYS,
            )?;
        }
        check(!cancelled.load(Ordering::Acquire), CANCEL)?;
        let (bytes, ids) = self.verified_export(vec![], password, true)?;
        destination.publish(path, &bytes, cancelled, || {
            self.record_export(path, &bytes, ids)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::KeySize;
    use std::os::unix::fs::{MetadataExt, symlink};
    const PASS: &[u8] = b"synthetic test fixture phrase";

    fn stamp(path: &Path) -> Stamp {
        storage::stamp(&fs::metadata(path).unwrap())
    }

    #[test]
    fn updated_backup_recovers_both_keys_and_refreshes_coverage() {
        let _scope = crate::operation::test_scope();
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("Voyages.kring");
        let mut ring = Ring::session().unwrap();
        let first = ring.generate("First", KeySize::K256).unwrap();
        ring.export("", &path, PASS).unwrap();
        let original = fs::read(&path).unwrap();
        let old = stamp(&path);
        let second = ring.generate("Second", KeySize::K512).unwrap();
        let cancel = AtomicBool::new(false);
        assert_eq!(
            ring.update_bundle(&path, b"wrong backup password", old, &cancel),
            Err(BUNDLE_AUTH)
        );
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(!ring.entry(&second).unwrap().saved);
        ring.update_bundle(&path, PASS, old, &cancel).unwrap();
        assert_ne!(original, fs::read(&path).unwrap());
        assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, 0o600);
        assert_eq!(fs::read_dir(home.path()).unwrap().count(), 1);
        assert_eq!(ring.proofs.covered().len(), 2);
        let mut restored = Ring::session().unwrap();
        restored.import(&path, PASS).unwrap();
        for id in [&first, &second] {
            let ct = ring.cipher(id).unwrap().encode(b"recovery", None).unwrap();
            assert_eq!(
                restored.cipher(id).unwrap().decode(&ct, None).unwrap(),
                b"recovery"
            );
            assert!(ring.entry(id).unwrap().saved);
        }
        assert_eq!(
            ring.update_bundle(&path, PASS, old, &cancel),
            Err(BUNDLE_CHANGED)
        );
        let current = fs::read(&path).unwrap();
        ring.edit(&first, None).unwrap();
        assert_eq!(
            ring.update_bundle(&path, PASS, stamp(&path), &cancel),
            Err(BUNDLE_MISSING_KEYS)
        );
        assert_eq!(fs::read(path).unwrap(), current);
    }

    #[test]
    fn late_concurrent_write_keeps_the_previous_backup_for_recovery() {
        let _scope = crate::operation::test_scope();
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("demo.kring");
        fs::write(&path, b"old backup").unwrap();
        let plan = Destination::open(&path, stamp(&path)).unwrap();
        assert_eq!(
            plan.publish(&path, b"new", &AtomicBool::new(false), || {
                fs::write(&path, b"concurrent edit")?;
                Ok(())
            }),
            Err(BUNDLE_RECOVERY)
        );
        assert_eq!(fs::read(&path).unwrap(), b"concurrent edit");
        let previous = fs::read_dir(home.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|p| p != &path)
            .unwrap();
        assert!(
            previous
                .file_name()
                .unwrap()
                .as_bytes()
                .starts_with(b".gcypher-update-")
        );
        assert_eq!(fs::read(previous).unwrap(), b"old backup");
    }

    #[test]
    fn cancelled_update_releases_lock_even_with_a_duplicated_descriptor() {
        let _scope = crate::operation::test_scope();
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("demo.kring");
        fs::write(&path, b"old backup").unwrap();
        let plan = Destination::open(&path, stamp(&path)).unwrap();
        // Model a descriptor inherited between fork and exec.
        let inherited = plan.old.try_clone().unwrap();
        assert!(matches!(
            Destination::open(&path, stamp(&path)),
            Err(SOURCE_BUSY)
        ));
        assert_eq!(
            plan.publish(&path, b"new", &AtomicBool::new(true), || panic!()),
            Err(CANCEL)
        );
        let _retry = Destination::open(&path, stamp(&path)).unwrap();
        drop(inherited);
        assert_eq!(fs::read(path).unwrap(), b"old backup");
    }

    #[test]
    fn refused_targets_and_late_errors_preserve_the_old_file() {
        let _scope = crate::operation::test_scope();
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("demo.kring");
        let cancel = AtomicBool::new(false);
        let mut ring = Ring::session().unwrap();
        fs::write(&path, b"an unrelated file").unwrap();
        assert_eq!(
            ring.update_bundle(&path, PASS, stamp(&path), &cancel),
            Err(BUNDLE_TARGET)
        );
        let link = home.path().join("link.kring");
        symlink(&path, &link).unwrap();
        assert!(Destination::open(&link, stamp(&path)).is_err());
        fs::remove_file(&link).unwrap();
        fs::hard_link(&path, &link).unwrap();
        assert!(Destination::open(&path, stamp(&path)).is_err());
        fs::remove_file(&link).unwrap();
        let plan = Destination::open(&path, stamp(&path)).unwrap();
        fs::write(&path, b"concurrent edit").unwrap();
        assert_eq!(
            plan.publish(&path, b"new", &cancel, || panic!()),
            Err(BUNDLE_CHANGED)
        );
        let plan = Destination::open(&path, stamp(&path)).unwrap();
        assert_eq!(
            plan.publish(&path, b"new", &AtomicBool::new(true), || panic!()),
            Err(CANCEL)
        );
        let plan = Destination::open(&path, stamp(&path)).unwrap();
        assert_eq!(
            plan.publish(&path, b"new", &cancel, || {
                assert_eq!(fs::read(&path).unwrap(), b"new");
                Err(NO_SPACE)
            }),
            Err(NO_SPACE)
        );
        assert_eq!(fs::read(&path).unwrap(), b"concurrent edit");
        assert_eq!(fs::read_dir(home.path()).unwrap().count(), 1);
    }
}
