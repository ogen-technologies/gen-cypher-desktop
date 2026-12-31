//! Pin the directory descriptor while opening, committing and removing a file.
use crate::error::*;
use std::os::unix::ffi::OsStrExt;
use std::{
    ffi::CString,
    fs::{self, File, Metadata, OpenOptions},
    io::{Read, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
};

fn open(path: &Path, flags: i32) -> Result<File> {
    use std::os::fd::FromRawFd;
    check(
        path.is_absolute()
            && !path
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir)),
        INVALID,
    )?;
    let c = CString::new(path.as_os_str().as_bytes()).map_err(|_| INVALID)?;
    // Linux open_how v0. RESOLVE_NO_SYMLINKS also excludes procfs magic links.
    let how = [(flags | libc::O_CLOEXEC | libc::O_NOFOLLOW) as u64, 0, 0x04];
    let fd = unsafe {
        libc::syscall(
            libc::SYS_openat2,
            libc::AT_FDCWD,
            c.as_ptr(),
            how.as_ptr(),
            std::mem::size_of_val(&how),
        )
    };
    if fd < 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(unsafe { File::from_raw_fd(fd as i32) })
}
pub fn regular(p: &Path) -> Result<File> {
    let f = open(p, libc::O_RDONLY | libc::O_NONBLOCK)?;
    check(f.metadata()?.is_file(), INVALID)?;
    Ok(f)
}
pub fn small(p: &Path, max: u64) -> Result<Vec<u8>> {
    read_bounded(regular(p)?, max)
}
fn ensure_private(f: &File) -> Result<()> {
    let m = f.metadata()?;
    check(
        m.is_file()
            && m.uid() == unsafe { libc::geteuid() }
            && m.nlink() == 1
            && m.mode() & 0o077 == 0,
        Error(
            "Stockage local non privé. Vérifiez le propriétaire, les liens et les droits du fichier (0600).",
        ),
    )
}
/// Enforce privacy on the opened descriptor. Portable backups may be on
/// removable media that does not implement Unix permissions.
pub(crate) fn private_file(p: &Path) -> Result<File> {
    let file = regular(p)?;
    ensure_private(&file)?;
    Ok(file)
}
pub fn private_catalog(p: &Path, max: u64) -> Result<Vec<u8>> {
    read_bounded(private_file(p)?, max)
}
pub(crate) fn read_bounded(file: File, max: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    file.take(max + 1).read_to_end(&mut bytes)?;
    check(bytes.len() as u64 <= max, LIMIT)?;
    Ok(bytes)
}
pub type Stamp = (u64, u64, u64, i64, i64, i64, i64);
pub fn stamp(m: &Metadata) -> Stamp {
    (
        m.dev(),
        m.ino(),
        m.len(),
        m.mtime(),
        m.mtime_nsec(),
        m.ctime(),
        m.ctime_nsec(),
    )
}
/// Bind a native confirmation to a private file and a directory descriptor.
/// Never resolve the final unlink through a renderer-provided path.
pub(crate) struct PinnedCatalog {
    pub id: String,
    path: PathBuf,
    file: File,
    stamp: Stamp,
}
impl PinnedCatalog {
    pub fn open(directory: &Directory, path: &Path, id: &str) -> Result<Self> {
        let file = private_file(path)?;
        let target = Self {
            id: id.into(),
            path: directory.target(path)?,
            stamp: stamp(&file.metadata()?),
            file,
        };
        target.check()?;
        Ok(target)
    }
    pub fn check(&self) -> Result<()> {
        let linked = fs::symlink_metadata(&self.path).map_err(|_| CHANGED)?;
        check(
            linked.is_file()
                && stamp(&linked) == self.stamp
                && stamp(&self.file.metadata()?) == self.stamp,
            CHANGED,
        )
    }
    pub fn matches_at(&self, offset: u64, bytes: &[u8]) -> bool {
        use std::os::unix::fs::FileExt;
        let mut prefix = vec![0; bytes.len()];
        self.file.read_exact_at(&mut prefix, offset).is_ok() && prefix == bytes
    }
    pub fn unlink(&self) -> Result<()> {
        self.check()?;
        crate::operation::checkpoint()?;
        fs::remove_file(&self.path)?;
        Ok(())
    }
}
pub struct Directory(pub(crate) File);
fn anonymous_error(e: std::io::Error) -> Error {
    match e.raw_os_error() {
        Some(libc::EOPNOTSUPP | libc::ENOSYS | libc::EINVAL | libc::EISDIR) => UNSUPPORTED,
        _ => e.into(),
    }
}
impl Directory {
    pub fn new(path: &Path) -> Result<Self> {
        Ok(Self(open(path, libc::O_RDONLY | libc::O_DIRECTORY)?))
    }
    pub fn location(&self) -> Result<(u64, u64)> {
        let m = self.0.metadata()?;
        Ok((m.dev(), m.ino()))
    }
    pub fn check_location(path: &Path, expected: (u64, u64)) -> Result<()> {
        check(
            Self::new(path).and_then(|d| d.location()) == Ok(expected),
            DESTINATION_CHANGED,
        )
    }
    pub fn proc(&self) -> PathBuf {
        PathBuf::from(format!("/proc/self/fd/{}", self.0.as_raw_fd()))
    }
    pub fn target(&self, dest: &Path) -> Result<PathBuf> {
        Ok(self.proc().join(dest.file_name().ok_or(INVALID)?))
    }
    pub fn sync(&self) -> Result<()> {
        Ok(self.0.sync_all()?)
    }
    pub fn temp(&self) -> Result<tempfile::NamedTempFile> {
        let f = tempfile::Builder::new()
            .prefix(".gcypher-")
            .tempfile_in(self.proc())?;
        Ok(f)
    }
    pub fn commit(&self, tmp: tempfile::NamedTempFile, dest: &Path, replace: bool) -> Result<File> {
        tmp.as_file().sync_all()?;
        check(
            stamp(&fs::symlink_metadata(tmp.path())?) == stamp(&tmp.as_file().metadata()?),
            CHANGED,
        )?;
        let path = self.target(dest)?;
        crate::operation::checkpoint()?;
        let f = if replace {
            tmp.persist(path)
        } else {
            tmp.persist_noclobber(path)
        }
        .map_err(|e| e.error)?;
        self.sync()?;
        Ok(f)
    }
    pub fn plaintext(&self) -> Result<File> {
        OpenOptions::new()
            .read(true)
            .write(true)
            .mode(0o600)
            .custom_flags(libc::O_TMPFILE)
            .open(self.proc())
            .map_err(anonymous_error)
    }
    fn link_anonymous(&self, f: &File, dest: &Path) -> Result<()> {
        let src = CString::new(format!("/proc/self/fd/{}", f.as_raw_fd())).unwrap();
        let name =
            CString::new(dest.file_name().ok_or(INVALID)?.as_bytes()).map_err(|_| INVALID)?;
        crate::operation::checkpoint()?;
        if unsafe {
            libc::linkat(
                libc::AT_FDCWD,
                src.as_ptr(),
                self.0.as_raw_fd(),
                name.as_ptr(),
                libc::AT_SYMLINK_FOLLOW,
            )
        } < 0
        {
            return Err(anonymous_error(std::io::Error::last_os_error()));
        }
        Ok(())
    }
    // O_TMPFILE creation alone does not establish that the filesystem can
    // publish the anonymous inode. The probe contains no document bytes.
    pub fn probe_plaintext(&self) -> Result<()> {
        let empty = self.plaintext()?;
        let name = format!(".gcypher-probe-{}", hex::encode(random::<16>()?));
        let probe = self.proc().join(name);
        self.link_anonymous(&empty, &probe)?;
        check(
            stamp(&fs::symlink_metadata(&probe)?) == stamp(&empty.metadata()?),
            DESTINATION_CHANGED,
        )?;
        fs::remove_file(probe)?;
        Ok(())
    }
    pub fn publish_plain(
        &self,
        f: &File,
        dest: &Path,
        authorize: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        // sync_all can block for a long time. Check revocation after it and
        // immediately before making any plaintext visible by name.
        f.sync_all()?;
        authorize()?;
        Self::check_location(dest.parent().ok_or(INVALID)?, self.location()?)?;
        self.link_anonymous(f, dest)?;
        self.sync()
    }
}
/// Publish a backup once. Only an already opened catalog may be replaced,
/// and only if its on-disk ciphertext still matches our last committed copy.
pub fn atomic(path: &Path, data: &[u8], expected: Option<&[u8]>) -> Result<()> {
    crate::operation::checkpoint()?;
    let dir = Directory::new(path.parent().ok_or(INVALID)?)?;
    let mut tmp = dir.temp()?;
    tmp.write_all(data)?;
    tmp.as_file().sync_all()?;
    if let Some(previous) = expected {
        check(
            private_catalog(path, previous.len() as u64).as_deref() == Ok(previous),
            CHANGED,
        )?;
    }
    dir.commit(tmp, path, expected.is_some())?;
    Ok(())
}
const MAX_CATALOGS: usize = 512;
pub struct Store {
    pub root: PathBuf,
    _lock: File,
}
// Keep the same data and instance lock on upgrades. Never move a user's
// catalogs or merge two stores on startup. A new installation uses the new ID.
fn storage_root(base: &Path) -> Result<PathBuf> {
    let current = base.join(env!("CARGO_PKG_NAME"));
    for candidate in [&current, &base.join("krypted")] {
        match fs::symlink_metadata(candidate) {
            Ok(m) => {
                check(m.is_dir(), INVALID)?;
                return Ok(candidate.clone());
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(current)
}
impl Store {
    pub fn init() -> Result<Self> {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|v| PathBuf::from(v).join(".local/share")))
            .ok_or(INVALID)?;
        let root = storage_root(&base)?;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&root)?;
        let dir = Directory::new(&root)?;
        let m = dir.0.metadata()?;
        check(
            m.uid() == unsafe { libc::geteuid() } && m.mode() & 0o077 == 0,
            Error(
                "Le dossier de Gen-Cypher Desktop doit appartenir à votre compte et avoir les droits 0700.",
            ),
        )?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(dir.proc().join(".lock"))?;
        ensure_private(&lock)?;
        check(
            unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0,
            Error("Une autre instance de Gen-Cypher Desktop est déjà ouverte."),
        )?;
        Ok(Self { root, _lock: lock })
    }
    pub fn path(&self, id: &str) -> Result<PathBuf> {
        self.object(id, ".kdb")
    }
    pub fn object(&self, id: &str, suffix: &'static str) -> Result<PathBuf> {
        check(
            id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()),
            INVALID,
        )?;
        Ok(self.root.join(format!("{id}{suffix}")))
    }
    pub fn check_ring_capacity(&self, suffix: &str) -> Result<()> {
        check(
            self.list(suffix)?.len() < MAX_CATALOGS,
            Error("Limite de 512 trousseaux de ce type atteinte."),
        )
    }
    pub fn list(&self, suffix: &str) -> Result<Vec<String>> {
        let mut ids = Vec::new();
        for entry in fs::read_dir(&self.root)? {
            let path = entry?.path();
            if let Some(id) = path
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_suffix(suffix))
                && self.path(id).is_ok()
            {
                check(ids.len() < MAX_CATALOGS, LIMIT)?;
                ids.push(id.to_owned());
            }
        }
        ids.sort();
        Ok(ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn revocation_after_staging_prevents_publication_and_replacement() {
        let root = tempfile::tempdir().unwrap();
        let dir = Directory::new(root.path()).unwrap();
        let profile = root.path().join("test.kpf");
        let backup = root.path().join("backup.kring");
        let plain = root.path().join("restored.txt");
        fs::write(&profile, b"old").unwrap();
        assert_eq!(atomic(&backup, b"test", None), Err(LOCKED));
        let mut active = crate::operation::InFlight::default();
        for lock in [false, true] {
            let _scope = active.begin().enter().unwrap();
            let mut first = dir.temp().unwrap();
            first.write_all(b"replacement").unwrap();
            let second = dir.temp().unwrap();
            let mut restored = dir.plaintext().unwrap();
            restored.write_all(b"test").unwrap();
            let result = dir.publish_plain(&restored, &plain, || {
                active.interrupt(lock);
                Ok(())
            });
            assert_eq!(result, Err(CANCEL));
            assert!(matches!(dir.commit(first, &profile, true), Err(CANCEL)));
            assert!(matches!(dir.commit(second, &backup, false), Err(CANCEL)));
            assert_eq!(fs::read(&profile).unwrap(), b"old");
            assert!(!plain.exists() && !backup.exists());
            assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
        }
        let _scope = active.begin().enter().unwrap();
        atomic(&backup, b"retry", None).unwrap();
        assert_eq!(fs::read(backup).unwrap(), b"retry");
    }

    #[test]
    fn anonymous_probe_leaves_no_name_and_preserves_storage_errors() {
        let _scope = crate::operation::test_scope();
        let d = tempfile::tempdir().unwrap();
        Directory::new(d.path()).unwrap().probe_plaintext().unwrap();
        assert_eq!(fs::read_dir(d.path()).unwrap().count(), 0);
        for (errno, expected) in [
            (libc::ENOSPC, NO_SPACE),
            (libc::EDQUOT, NO_SPACE),
            (libc::EROFS, PERMISSION),
            (libc::EACCES, PERMISSION),
            (libc::EOPNOTSUPP, UNSUPPORTED),
        ] {
            assert_eq!(
                anonymous_error(std::io::Error::from_raw_os_error(errno)),
                expected
            );
        }
    }

    #[test]
    fn catalog_requires_exclusive_private_file_on_read_and_update() {
        let _scope = crate::operation::test_scope();
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("test.kpf");
        atomic(&p, b"old", None).unwrap();
        assert_eq!(private_catalog(&p, 3).unwrap(), b"old");
        let alias = d.path().join("other");
        symlink(&p, &alias).unwrap();
        assert!(private_catalog(&alias, 3).is_err());
        fs::remove_file(&alias).unwrap();
        fs::hard_link(&p, &alias).unwrap();
        assert!(private_catalog(&p, 3).is_err());
        assert_eq!(atomic(&p, b"new", Some(b"old")), Err(CHANGED));
        fs::remove_file(&alias).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(private_catalog(&p, 3).is_err());
        assert_eq!(atomic(&p, b"new", Some(b"old")), Err(CHANGED));
        assert_eq!(small(&p, 3).unwrap(), b"old");
    }

    #[test]
    fn upgrades_keep_the_active_store_and_reject_redirects() {
        let d = tempfile::tempdir().unwrap();
        let current = d.path().join("gen-cypher-desktop");
        let legacy = d.path().join("krypted");
        assert_eq!(storage_root(d.path()).unwrap(), current);
        fs::create_dir(&legacy).unwrap();
        assert_eq!(storage_root(d.path()).unwrap(), legacy);
        symlink(&legacy, &current).unwrap();
        assert!(storage_root(d.path()).is_err());
        fs::remove_file(&current).unwrap();
        fs::create_dir(&current).unwrap();
        assert_eq!(storage_root(d.path()).unwrap(), current);
        assert!(legacy.is_dir());
    }

    #[test]
    fn last_ring_stays_readable_at_capacity() {
        let d = tempfile::tempdir().unwrap();
        let store = Store {
            root: d.path().to_owned(),
            _lock: tempfile::tempfile().unwrap(),
        };
        for i in 0..MAX_CATALOGS {
            File::create(store.path(&format!("{i:032x}")).unwrap()).unwrap();
        }
        assert!(store.check_ring_capacity(".kdb").is_err());
        assert!(store.check_ring_capacity(".kds").is_ok());
        assert_eq!(store.list(".kdb").unwrap().len(), MAX_CATALOGS);
    }
}
