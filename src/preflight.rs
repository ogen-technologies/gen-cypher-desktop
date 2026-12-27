//! All entries are checked before journaling or writing the first document.
use super::*;
use crate::{profiles::Pending, protection::key_refs, storage::Directory};
use std::os::fd::AsRawFd;

fn destination(parent: &Path) -> Result<Directory> {
    Directory::new(parent).map_err(|e| {
        if e == NOT_FOUND {
            DESTINATION_CHANGED
        } else {
            e
        }
    })
}

fn available(dir: &Directory) -> Result<u64> {
    let mut stats = std::mem::MaybeUninit::uninit();
    let rc = unsafe { libc::fstatvfs(dir.0.as_raw_fd(), stats.as_mut_ptr()) };
    if rc != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let s = unsafe { stats.assume_init() };
    check(s.f_flag & libc::ST_RDONLY == 0, PERMISSION)?;
    Ok(s.f_bavail.saturating_mul(s.f_frsize))
}
fn reserve(remaining: &mut u64, n: u64) -> Result<()> {
    *remaining = remaining.checked_sub(n).ok_or(NO_SPACE)?;
    Ok(())
}
fn free_target(dir: &Directory, target: &Path) -> Result<()> {
    match std::fs::symlink_metadata(dir.target(target)?) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Ok(_) => Err(COLLISION),
        Err(e) => Err(e.into()),
    }
}
impl Job {
    pub(super) fn check_dir(&self) -> Result<()> {
        if let Some((parent, expected)) = &self.directory {
            Directory::check_location(parent, *expected)?;
        }
        Ok(())
    }
}
impl Engine {
    pub(super) fn preflight(
        &mut self,
        plan: &mut Plan,
        dest: Option<&Path>,
        current: &mut Option<usize>,
    ) -> Result<()> {
        let mut budget = HashMap::<u64, u64>::new();
        let mut names = HashSet::new();
        let mut probed = HashSet::new();
        let mut intentions = Vec::new();
        let ring = self.ring.as_mut().ok_or(LOCKED)?;
        let replace = plan.mode == "replace";
        for (i, job) in plan.entries.iter_mut().enumerate() {
            *current = Some(i);
            check(!self.operation.cancelled.load(Ordering::Acquire), CANCEL)?;
            let f = checked_file(&job.source)?;
            let path = &job.source.path;
            let name = path.file_name().and_then(|n| n.to_str()).ok_or(INVALID)?;
            let restore = job.source.encrypted;
            if restore {
                let (_, trace) = KeyResolver::read(&f)?.open(ring, &job.keys)?;
                check(
                    self.work
                        .matches
                        .get(&job.id)
                        .and_then(|m| m.trace.as_ref())
                        == Some(&trace),
                    CHANGED,
                )?;
                if plan.mode == "preview" {
                    continue;
                }
            } else {
                check(
                    !files::encrypted(&f) && files::original_name(name).is_none(),
                    INVALID,
                )?;
                for key in &job.keys {
                    drop(ring.cipher(key)?);
                }
                if replace {
                    ring.proofs.require(&job.keys)?;
                }
            }
            let parent = dest.or_else(|| path.parent()).ok_or(INVALID)?;
            let dir = destination(parent)?;
            let location = dir.location()?;
            if replace {
                dir.safe_replace(&f)?;
                if job.source.size >= 8 {
                    use std::os::unix::fs::FileExt;
                    let mut tag = [0; 8];
                    f.read_exact_at(&mut tag, 0)?;
                    check(!crate::envelope::has_key_header(&tag), PROTECTED_SOURCE)?;
                }
            }
            let target = if restore {
                files::restored_name(parent, name)
            } else {
                parent.join(format!("{name}{}", files::FILE_SUFFIX))
            };
            let basename = target.file_name().ok_or(INVALID)?;
            let max = unsafe { libc::fpathconf(dir.0.as_raw_fd(), libc::_PC_NAME_MAX) };
            check(max > 0 && basename.len() <= max as usize, LIMIT)?;
            check(names.insert((location, basename.to_owned())), COLLISION)?;
            free_target(&dir, &target)?;
            if let Some(profile) = &self.profile {
                check(!profile.pending_target(&target), RECOVER)?;
                check(profile.reference(&target).is_none(), COLLISION)?;
            }
            if probed.insert(location) {
                if restore {
                    dir.probe_plaintext()?;
                } else {
                    dir.temp()?.close()?;
                }
                dir.sync()?;
                budget.entry(location.0).or_insert(available(&dir)?);
            }
            let len = job.source.size;
            check(restore || len <= crate::protection::MAX_SIZE, LIMIT)?;
            // Estimate only. Keep the final filesystem checks on every write.
            let overhead = if restore {
                4096
            } else {
                65536 + len.div_ceil(files::SIZE as u64) * 4096
            };
            reserve(budget.get_mut(&location.0).ok_or(INVALID)?, len + overhead)?;
            job.directory = Some((parent.to_owned(), location));
            if !restore && job.id.len() == 32 {
                intentions.push((
                    job.id.clone(),
                    Pending {
                        replace,
                        target: target.to_str().ok_or(INVALID)?.to_owned(),
                        expected: Trace {
                            file: hex::encode(job.file_id),
                            keys: key_refs(ring, &job.keys)?,
                        },
                    },
                ));
            }
        }
        check(!self.operation.cancelled.load(Ordering::Acquire), CANCEL)?;
        *current = None;
        if let Some(profile) = self.profile.as_mut() {
            profile.journal(intentions)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preflight_accounts_for_the_whole_volume() {
        let mut free = 100;
        reserve(&mut free, 80).unwrap();
        assert_eq!(reserve(&mut free, 21), Err(NO_SPACE));
        assert_eq!(free, 20);
    }
    #[test]
    fn dangling_links_and_removed_destinations_never_pass() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("destination");
        std::fs::create_dir(&path).unwrap();
        let dir = Directory::new(&path).unwrap();
        let name = path.join("copy");
        std::os::unix::fs::symlink("missing", &name).unwrap();
        assert_eq!(free_target(&dir, &name), Err(COLLISION));
        std::fs::rename(&path, temp.path().join("moved")).unwrap();
        assert!(matches!(destination(&path), Err(DESTINATION_CHANGED)));
        std::fs::create_dir(&path).unwrap();
        assert_eq!(
            Directory::check_location(&path, dir.location().unwrap()),
            Err(DESTINATION_CHANGED)
        );
    }
}
