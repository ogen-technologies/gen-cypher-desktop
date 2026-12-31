//! Gen-Cypher Desktop v1/v2: authenticated manifest followed by length-prefixed XGF3 segments.
//! The manifest binds a fresh file ID and logical length. Segment AAD also
//! commits to the position. No decoded prefix escapes an incomplete XGF3.
use crate::{
    error::*,
    protection::{FileKey, Trace},
    storage::{Directory, Stamp, regular, stamp},
};
use gen_cypher::{FileCipher, FileOptions, GenCypher};
use rayon::prelude::*;
use std::os::unix::fs::MetadataExt;
use std::{
    fs::{self, File},
    io::Write,
    os::unix::fs::FileExt,
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;
pub const SIZE: usize = 65536;
const MAX_RECORD: usize = 256 * 1024;
use crate::protection::MAX_SIZE;
// The v1 wire identifiers and associated data must remain byte-identical.
#[cfg(test)]
use crate::protection::MAGIC;
pub use crate::protection::encrypted;
const SEGMENT: &[u8] = b"krypted/segment/v1";
pub type Buffer = Zeroizing<Vec<u8>>;
pub type Report<'a> = dyn Fn(&str, u64, u64) -> Result<()> + 'a;

fn read_u32(f: &File, pos: u64) -> Result<u32> {
    let mut b = [0; 4];
    f.read_exact_at(&mut b, pos)?;
    Ok(u32::from_be_bytes(b))
}
fn encode(x: &GenCypher, bytes: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
    for chunk_size in [8192, 4096, 2048] {
        match FileCipher::new(x).encode_v3_bytes(
            bytes,
            FileOptions {
                chunk_size,
                aad: Some(aad),
                max_output_bytes: MAX_RECORD as u64,
                ..Default::default()
            },
        ) {
            Err(gen_cypher::Error::Limit(_)) => continue,
            result => return Ok(result?),
        }
    }
    Err(LIMIT)
}
fn segment_aad(header: &[u8], index: usize) -> Vec<u8> {
    let domain = if header.len() == 40 {
        SEGMENT
    } else {
        b"gen-cypher-desktop/segment/v2"
    };
    [domain, header, &(index as u64).to_be_bytes()].concat()
}
pub const FILE_SUFFIX: &str = ".gcypher";
pub(super) fn original_name(name: &str) -> Option<&str> {
    name.strip_suffix(FILE_SUFFIX)
        .or_else(|| name.strip_suffix(".krypted"))
}
pub struct Reader<'a> {
    x: &'a GenCypher,
    f: &'a File,
    header: Buffer,
    offsets: Vec<(u64, u32)>,
    pub len: u64,
}
impl<'a> Reader<'a> {
    pub fn new(f: &'a File, x: &'a FileKey, report: &Report) -> Result<Self> {
        let total = f.metadata()?.len();
        let (header, mut pos) = x.read(f)?;
        let len = u64::from_be_bytes(header[32..40].try_into().unwrap());
        check(len <= MAX_SIZE, LIMIT)?;
        let count = len.div_ceil(SIZE as u64);
        check(count <= total / 64, INVALID)?;
        let mut offsets = Vec::new();
        for i in 0..count {
            // A large file can have millions of records. Honor lock/cancel
            // while building its index, before any plaintext is produced.
            if count >= 1024 && i % 1024 == 0 {
                report("index", i, count)?;
            }
            let size = read_u32(f, pos)?;
            check(size >= 64 && size as usize <= MAX_RECORD, INVALID)?;
            pos += 4;
            offsets.push((pos, size));
            pos += size as u64;
            check(pos <= total, INVALID)?;
        }
        check(pos == total, INVALID)?;
        Ok(Self {
            x: &x.cipher,
            f,
            header,
            offsets,
            len,
        })
    }
    pub fn count(&self) -> usize {
        self.offsets.len()
    }
    pub fn segment(&self, i: usize) -> Result<Buffer> {
        let &(pos, size) = self.offsets.get(i).ok_or(INVALID)?;
        let mut data = vec![0; size as usize];
        self.f.read_exact_at(&mut data, pos)?;
        let expected = (self.len - i as u64 * SIZE as u64).min(SIZE as u64);
        let mut buf = Zeroizing::new(Vec::with_capacity(expected as usize));
        let mut input = data.as_slice();
        FileCipher::new(self.x).decode_v3(
            &mut input,
            &mut *buf,
            FileOptions {
                aad: Some(&segment_aad(&self.header, i)),
                max_output_bytes: expected,
                ..Default::default()
            },
        )?;
        check(input.is_empty() && buf.len() as u64 == expected, AUTH)?;
        Ok(buf)
    }
    pub fn decode(
        &self,
        phase: &str,
        mut sink: impl FnMut(&[u8], u64) -> Result<()>,
        report: &Report,
    ) -> Result<()> {
        let mut done = 0;
        report(phase, 0, self.len)?;
        let step = rayon::current_num_threads().min(12);
        for start in (0..self.count()).step_by(step) {
            let parts: Vec<Buffer> = (start..(start + step).min(self.count()))
                .into_par_iter()
                .map(|i| self.segment(i))
                .collect::<Result<_>>()?;
            for clear in parts {
                sink(&clear, done)?;
                done += clear.len() as u64;
                report(phase, done, self.len)?;
            }
        }
        check(done == self.len, AUTH)
    }
}
fn encode_stream(f: &File, tmp: &mut File, x: &FileKey, len: u64, report: &Report) -> Result<()> {
    let hdr = x.write(tmp, len)?;
    let count = len.div_ceil(SIZE as u64) as usize;
    let step = rayon::current_num_threads().min(12);
    report("encrypt", 0, len)?;
    for start in (0..count).step_by(step) {
        let parts: Vec<Vec<u8>> = (start..(start + step).min(count))
            .into_par_iter()
            .map(|i| {
                let pos = (i * SIZE) as u64;
                let mut plain = Zeroizing::new(vec![0; (len - pos).min(SIZE as u64) as usize]);
                f.read_exact_at(&mut plain, pos)?;
                encode(&x.cipher, &plain, &segment_aad(&hdr, i))
            })
            .collect::<Result<_>>()?;
        for (i, p) in parts.iter().enumerate() {
            tmp.write_all(&(p.len() as u32).to_be_bytes())?;
            tmp.write_all(p)?;
            report("encrypt", (((start + i + 1) * SIZE) as u64).min(len), len)?;
        }
    }
    Ok(())
}
pub fn encrypt_file(
    f: &File,
    path: &Path,
    copy: Option<&Path>,
    x: &FileKey,
    report: &Report,
) -> Result<(PathBuf, Trace, Stamp)> {
    let name = path.file_name().and_then(|n| n.to_str()).ok_or(INVALID)?;
    check(
        !encrypted(f) && original_name(name).is_none(),
        Error("Fichier déjà chiffré."),
    )?;
    let before = stamp(&f.metadata()?);
    let parent = path.parent().ok_or(INVALID)?;
    let target = copy.unwrap_or(parent).join(format!("{name}{FILE_SUFFIX}"));
    let dir = Directory::new(target.parent().ok_or(INVALID)?)?;
    if copy.is_none() {
        dir.safe_replace(f)?;
        let mut header = [0; 8];
        if before.2 >= 8 {
            f.read_exact_at(&mut header, 0)?;
            check(!crate::envelope::has_key_header(&header), PROTECTED_SOURCE)?;
        }
    }
    check(!dir.target(&target)?.try_exists()?, COLLISION)?;
    let mut tmp = dir.temp()?;
    encode_stream(f, tmp.as_file_mut(), x, before.2, report)?;
    tmp.as_file().sync_all()?;
    let verified = stamp(&tmp.as_file().metadata()?);
    let reader = Reader::new(tmp.as_file(), x, report)?;
    check(reader.len == before.2, CHANGED)?;
    reader.decode(
        "verify",
        |buf, pos| {
            let mut source = Zeroizing::new(vec![0; buf.len()]);
            f.read_exact_at(&mut source, pos)?;
            check(buf == source.as_slice(), CHANGED)
        },
        report,
    )?;
    report("commit", before.2, before.2)?;
    check(stamp(&regular(path)?.metadata()?) == before, CHANGED)?;
    check(stamp(&tmp.as_file().metadata()?) == verified, CHANGED)?;
    let trace = x.trace(&reader.header);
    let published = dir.commit(tmp, &target, false)?;
    // Publishing may change ctime. Device, inode, length and mtime must match.
    let committed = stamp(&published.metadata()?);
    check(
        (
            committed.0,
            committed.1,
            committed.2,
            committed.3,
            committed.4,
        ) == (verified.0, verified.1, verified.2, verified.3, verified.4),
        CHANGED,
    )?;
    Directory::check_location(target.parent().ok_or(INVALID)?, dir.location()?)?;
    check(
        stamp(&regular(&target)?.metadata()?) == committed,
        DESTINATION_CHANGED,
    )?;
    if copy.is_none() {
        // A failure from this point may leave BOTH names. Never remove an
        // original after cancellation or an uncertain directory commit.
        report("commit", before.2, before.2)?;
        dir.safe_replace(f)?;
        let src = dir.target(path)?;
        check(
            stamp(&regular(&target)?.metadata()?) == committed
                && stamp(&fs::symlink_metadata(&src)?) == before
                && f.metadata()?.nlink() == 1,
            CHANGED,
        )?;
        crate::operation::checkpoint()?;
        fs::remove_file(src)?;
        dir.sync()?;
    }
    Ok((target, trace, committed))
}
pub fn restored_name(destination: &Path, name: &str) -> PathBuf {
    match original_name(name) {
        Some(n) if !matches!(n, "" | "." | "..") => destination.join(n),
        _ => destination.join(format!("{name}.restaure")),
    }
}
pub fn restore_file(
    f: &File,
    path: &Path,
    destination: &Path,
    x: &FileKey,
    report: &Report,
) -> Result<PathBuf> {
    let name = path.file_name().and_then(|n| n.to_str()).ok_or(INVALID)?;
    let output = restored_name(destination, name);
    let dir = Directory::new(destination)?;
    check(!dir.target(&output)?.try_exists()?, COLLISION)?;
    let before = stamp(&f.metadata()?);
    let reader = Reader::new(f, x, report)?;
    let mut tmp = dir.plaintext()?;
    reader.decode("decrypt", |buf, _| Ok(tmp.write_all(buf)?), report)?;
    dir.publish_plain(&tmp, &output, || {
        report("commit", reader.len, reader.len)?;
        check(
            stamp(&f.metadata()?) == before && stamp(&regular(path)?.metadata()?) == before,
            CHANGED,
        )
    })?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::Ring;
    fn encrypt(path: &Path, copy: Option<&Path>, x: &FileKey, report: &Report) -> Result<PathBuf> {
        encrypt_file(&regular(path)?, path, copy, x, report).map(|p| p.0)
    }
    fn restore(path: &Path, dest: &Path, x: &FileKey, report: &Report) -> Result<PathBuf> {
        restore_file(&regular(path)?, path, dest, x, report)
    }
    fn cipher() -> FileKey {
        let mut r = Ring::session().unwrap();
        let key = r.generate("test", crate::keys::KeySize::K512).unwrap();
        FileKey::create(&mut r, &[key]).unwrap()
    }
    fn pass(_: &str, _: u64, _: u64) -> Result<()> {
        Ok(())
    }
    #[test]
    fn replace_restore_and_empty() {
        let _scope = crate::operation::test_scope();
        let root = tempfile::Builder::new()
            .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700))
            .tempdir()
            .unwrap();
        let x = cipher();
        let path = root.path().join("été.txt");
        for input in [b"bonjour".as_slice(), b""] {
            fs::write(&path, input).unwrap();
            let enc = encrypt(&path, None, &x, &pass).unwrap();
            assert!(!path.exists());
            let clear = restore(&enc, root.path(), &x, &pass).unwrap();
            assert_eq!(fs::read(&clear).unwrap(), input);
            assert_eq!(restore(&enc, root.path(), &x, &pass), Err(COLLISION));
            fs::remove_file(enc).unwrap();
        }
    }
    #[test]
    fn replacement_in_a_user_private_group_and_revocation_after_publication() {
        let _scope = crate::operation::test_scope();
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let original = root.path().join("notes.txt");
        let body = b"disposable text";
        fs::write(&original, body).unwrap();
        fs::set_permissions(root.path(), fs::Permissions::from_mode(0o775)).unwrap();
        fs::set_permissions(&original, fs::Permissions::from_mode(0o664)).unwrap();
        let key = cipher();
        let result = encrypt(&original, None, &key, &pass);
        if crate::replacement::private_group(unsafe { libc::geteuid() }, unsafe { libc::getegid() })
        {
            let path = result.unwrap();
            assert!(!original.exists());
            let clear = restore(&path, root.path(), &key, &pass).unwrap();
            assert_eq!(fs::read(clear).unwrap(), body);
            fs::remove_file(path).unwrap();
            eprintln!("Verified 0775/0664 replacement and restore");
        } else {
            assert_eq!(result, Err(UNSAFE_REPLACEMENT));
            assert_eq!(fs::read(&original).unwrap(), body);
        }

        fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).unwrap();
        fs::set_permissions(&original, fs::Permissions::from_mode(0o600)).unwrap();
        let output = root.path().join("notes.txt.gcypher");
        let share_during_commit = |step: &str, _: u64, _: u64| {
            if step == "commit" && output.exists() {
                fs::set_permissions(root.path(), fs::Permissions::from_mode(0o777))?;
            }
            Ok(())
        };
        assert_eq!(
            encrypt(&original, None, &key, &share_during_commit),
            Err(SHARED_DIRECTORY)
        );
        fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(fs::read(&original).unwrap(), body);
        assert!(output.exists());
    }
    #[test]
    fn lock_between_publication_and_removal_keeps_both_files() {
        let mut active = crate::operation::InFlight::default();
        let scope = active.begin().enter().unwrap();
        let root = tempfile::tempdir().unwrap();
        let input = root.path().join("notes.txt");
        let output = root.path().join("notes.txt.gcypher");
        let data = b"private test fixture";
        fs::write(&input, data).unwrap();
        let key = cipher();
        let interrupt = |phase: &str, _: u64, _: u64| {
            if phase == "commit" && output.exists() {
                active.interrupt(true);
            }
            Ok(())
        };
        assert_eq!(encrypt(&input, None, &key, &interrupt), Err(CANCEL));
        assert_eq!(fs::read(input).unwrap(), data);
        drop(scope);
        let _next = active.begin().enter().unwrap();
        let target = tempfile::tempdir().unwrap();
        let restored = restore(&output, target.path(), &key, &pass).unwrap();
        assert_eq!(fs::read(restored).unwrap(), data);
    }
    #[test]
    fn both_key_widths_can_protect_the_same_file_independently() {
        let _scope = crate::operation::test_scope();
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("sample.bin");
        let mut plain = vec![0; SIZE + 1];
        getrandom::fill(&mut plain).unwrap();
        fs::write(&path, &plain).unwrap();
        let mut ring = Ring::session().unwrap();
        let mut keys = vec![];
        for size in [crate::keys::KeySize::K256, crate::keys::KeySize::K512] {
            let id = ring.generate("Sample", size).unwrap();
            keys.push(FileKey::create(&mut ring, &[id]).unwrap());
        }
        for (i, key) in keys.iter().enumerate() {
            let folder = root.path().join(i.to_string());
            fs::create_dir(&folder).unwrap();
            let target = encrypt(&path, Some(&folder), key, &pass).unwrap();
            assert!(restore(&target, &folder, &keys[1 - i], &pass).is_err());
            let restored = restore(&target, &folder, key, &pass).unwrap();
            assert_eq!(fs::read(restored).unwrap(), plain);
        }
    }
    #[test]
    fn preserves_legacy_names_without_overwriting_existing_files() {
        let _scope = crate::operation::test_scope();
        let d = tempfile::tempdir().unwrap();
        let original = d.path().join("photo.jpg");
        fs::write(&original, b"photo").unwrap();
        let x = cipher();
        let new = encrypt(&original, Some(d.path()), &x, &pass).unwrap();
        assert_eq!(new.file_name().unwrap(), "photo.jpg.gcypher");
        let legacy = d.path().join("photo.jpg.krypted");
        fs::rename(new, &legacy).unwrap();
        assert_eq!(restore(&legacy, d.path(), &x, &pass), Err(COLLISION));
        let out = d.path().join("restored");
        fs::create_dir(&out).unwrap();
        let restored = restore(&legacy, &out, &x, &pass).unwrap();
        assert_eq!(restored, out.join("photo.jpg"));
        assert_eq!(fs::read(restored).unwrap(), b"photo");
    }
    #[test]
    fn refuses_links_changes_and_collisions() {
        let _scope = crate::operation::test_scope();
        let dir = tempfile::Builder::new()
            .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700))
            .tempdir()
            .unwrap();
        let x = cipher();
        let path = dir.path().join("source");
        let output = dir.path().join("source.gcypher");
        let alt = dir.path().join("linked");
        fs::write(&path, b"important").unwrap();
        std::os::unix::fs::symlink(&path, &alt).unwrap();
        assert!(encrypt(&alt, None, &x, &pass).is_err());
        fs::remove_file(&alt).unwrap();
        fs::hard_link(&path, &alt).unwrap();
        assert_eq!(encrypt(&path, None, &x, &pass), Err(SOURCE_LINKS));
        fs::remove_file(&alt).unwrap();
        let replace_during_verify = |phase: &str, done: u64, total: u64| {
            if phase == "verify" && done == total {
                fs::write(&path, b"updated")?;
            }
            Ok(())
        };
        assert_eq!(
            encrypt(&path, None, &x, &replace_during_verify),
            Err(CHANGED)
        );
        assert!(!output.exists());
        let cancel_at_commit = |phase: &str, _: u64, _: u64| check(phase != "commit", CANCEL);
        assert_eq!(encrypt(&path, None, &x, &cancel_at_commit), Err(CANCEL));
        assert!(!output.exists());
        let create_racing_dest = |phase: &str, _: u64, _: u64| {
            if phase == "commit" {
                fs::write(&output, b"exists")?;
            }
            Ok(())
        };
        assert_eq!(
            encrypt(&path, None, &x, &create_racing_dest),
            Err(COLLISION)
        );
        assert_eq!(fs::read(&output).unwrap(), b"exists");
        assert_eq!(fs::read(&path).unwrap(), b"updated");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }
    #[test]
    fn interrupted_or_redirected_restore_never_links_plaintext() {
        let _scope = crate::operation::test_scope();
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("input");
        let out = root.path().join("out");
        let moved = root.path().join("moved");
        fs::create_dir(&out).unwrap();
        let x = cipher();
        fs::write(&path, b"example").unwrap();
        let encrypted = encrypt(&path, Some(root.path()), &x, &pass).unwrap();
        for failure in [CANCEL, NO_SPACE, DESTINATION_CHANGED] {
            let at_commit = |phase: &str, _: u64, _: u64| {
                if phase != "commit" {
                    return Ok(());
                }
                if failure == DESTINATION_CHANGED {
                    fs::rename(&out, &moved)?;
                    fs::create_dir(&out)?;
                    return Ok(());
                }
                Err(failure)
            };
            assert_eq!(restore(&encrypted, &out, &x, &at_commit), Err(failure));
            assert_eq!(fs::read_dir(&out).unwrap().count(), 0);
            assert!(encrypted.exists());
        }
        assert_eq!(fs::read_dir(moved).unwrap().count(), 0);
        restore(&encrypted, &out, &x, &pass).unwrap();
        assert_eq!(fs::read(out.join("input")).unwrap(), b"example");
    }
    #[test]
    fn full_volume_during_encryption_preserves_original_and_cleans_staging() {
        let root = tempfile::Builder::new()
            .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700))
            .tempdir()
            .unwrap();
        let path = root.path().join("input");
        let body = vec![31u8; SIZE * 2];
        fs::write(&path, &body).unwrap();
        let disk_full = |stage: &str, done: u64, _: u64| {
            if stage == "encrypt" && done != 0 {
                Err(std::io::Error::from_raw_os_error(libc::ENOSPC).into())
            } else {
                Ok(())
            }
        };
        assert_eq!(encrypt(&path, None, &cipher(), &disk_full), Err(NO_SPACE));
        assert_eq!(fs::read(path).unwrap(), body);
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }
    #[test]
    fn never_replace_a_key_backup() {
        let dir = tempfile::Builder::new()
            .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700))
            .tempdir()
            .unwrap();
        let key = cipher();
        let src = dir.path().join("renamed");
        use crate::envelope::{BACKUP, BUNDLE, DESKTOP, KEY, LEGACY_BACKUP, LOCAL, PROFILE};
        for data in [KEY, LOCAL, BUNDLE, DESKTOP, PROFILE, LEGACY_BACKUP, BACKUP] {
            fs::write(&src, data).unwrap();
            assert!(encrypt(&src, None, &key, &pass).is_err());
            assert_eq!(fs::read(&src).unwrap(), data);
        }
    }
    #[test]
    fn no_partial_publication() {
        let _scope = crate::operation::test_scope();
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let f = dir.join("note");
        fs::write(&f, b"hello").unwrap();
        let x = cipher();
        assert_eq!(
            encrypt(&f, Some(dir), &x, &|_, _, _| Err(CANCEL)),
            Err(CANCEL)
        );
        let out = encrypt(&f, Some(dir), &x, &pass).unwrap();
        assert_eq!(fs::read(&f).unwrap(), b"hello");
        let target = dir.join("copies");
        fs::create_dir(&target).unwrap();
        assert!(restore(&out, &target, &cipher(), &pass).is_err());
        let mut raw = fs::read(&out).unwrap();
        *raw.last_mut().unwrap() ^= 1;
        fs::write(&out, &raw).unwrap();
        assert!(restore(&out, &target, &x, &pass).is_err());
        fs::write(&out, &raw[..raw.len() - 1]).unwrap();
        assert!(restore(&out, &target, &x, &pass).is_err());
        assert_eq!(fs::read_dir(target).unwrap().count(), 0);
    }
    #[test]
    fn index_honors_cancel_before_reading_the_next_batch() {
        let x = cipher();
        let mut f = tempfile::tempfile().unwrap();
        let len = (SIZE as u64 * 1025).to_be_bytes();
        let header = x
            .cipher
            .encode(&[[0; 32].as_slice(), &len].concat(), Some(MAGIC))
            .unwrap();
        f.write_all(MAGIC).unwrap();
        f.write_all(&(header.len() as u32).to_be_bytes()).unwrap();
        f.write_all(&header).unwrap();
        // Only framing is needed to exercise the indexer.
        for _ in 0..1024 {
            f.write_all(&64u32.to_be_bytes()).unwrap();
            f.write_all(&[0; 64]).unwrap();
        }
        let result = Reader::new(&f, &x, &|phase, i, count| {
            assert_eq!((phase, count), ("index", 1025));
            if i == 1024 { Err(CANCEL) } else { Ok(()) }
        });
        assert!(matches!(result, Err(CANCEL)));
    }
    #[test]
    fn segmented_seek_and_authentication() {
        let _scope = crate::operation::test_scope();
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("a.mp4");
        let x = cipher();
        let mut data = vec![0; SIZE + 328];
        getrandom::fill(&mut data).unwrap();
        fs::write(&f, &data).unwrap();
        let out = encrypt(&f, Some(dir.path()), &x, &pass).unwrap();
        let src = regular(&out).unwrap();
        let r = Reader::new(&src, &x, &pass).unwrap();
        assert_eq!(&r.segment(1).unwrap()[..], &data[SIZE..]);
        let mut bytes = fs::read(&out).unwrap();
        let a = r.offsets[0].0 as usize - 4;
        let b = r.offsets[1].0 as usize - 4;
        bytes[a..].rotate_left(b - a);
        fs::write(&out, &bytes).unwrap();
        let wrong = Reader::new(&src, &x, &pass).unwrap();
        assert!(wrong.segment(0).is_err());
    }
}
