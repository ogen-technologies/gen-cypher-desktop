//! A locked catalog can be discarded even if its authentication data is
//! unreadable. Never decrypt it or use a path supplied by the renderer.
use super::{Attempts, EXT, valid_id};
use crate::{
    error::*,
    storage::{Directory, PinnedCatalog, Store},
};
use serde::Serialize;
use std::collections::HashSet;

#[derive(Serialize)]
pub struct Confirmation<'a> {
    token: &'a str,
    ids: Vec<&'a str>,
}

pub struct RemovalPlan {
    token: String,
    directory: Directory,
    targets: Vec<PinnedCatalog>,
}
impl RemovalPlan {
    pub fn prepare(store: &Store, ids: &[String]) -> Result<Self> {
        check((1..=128).contains(&ids.len()), INVALID)?;
        let mut listed = store.list(EXT)?.into_iter().collect::<HashSet<_>>();
        let directory = Directory::new(&store.root)?;
        let mut targets = Vec::with_capacity(ids.len());
        for id in ids {
            check(valid_id(id) && listed.remove(id), INVALID)?;
            targets.push(PinnedCatalog::open(
                &directory,
                &store.object(id, EXT)?,
                id,
            )?);
        }
        Ok(Self {
            token: hex::encode(random::<16>()?),
            directory,
            targets,
        })
    }

    pub fn confirmation(&self) -> Confirmation<'_> {
        Confirmation {
            token: &self.token,
            ids: self.targets.iter().map(|t| t.id.as_str()).collect(),
        }
    }

    pub fn commit(self, store: &Store, token: &str, attempts: &mut Attempts) -> Result<String> {
        check(self.token == token, STALE)?;
        // Validate the entire selection again before the first unlink.
        Directory::check_location(&store.root, self.directory.location()?)?;
        for target in &self.targets {
            target.check()?;
        }
        let mut removed = 0;
        let mut cleaned = true;
        for target in &self.targets {
            if let Err(e) = target.unlink() {
                if removed == 0 {
                    return Err(e);
                }
                return Err(Error(
                    "Suppression interrompue. Certains profils ont déjà été retirés. Vérifiez la liste avant de réessayer.",
                ));
            }
            removed += 1;
            attempts.forget(&target.id);
            // Never retire a factor before the deletion has been synced.
            if self.directory.sync().is_err() {
                return Err(Error(
                    "Suppression interrompue. Le disque n’a pas confirmé le retrait du profil. Son secret Linux a été conservé.",
                ));
            }
            cleaned &= crate::device::remove_profile_factor(&target.id);
        }
        let result = if removed == 1 {
            "1 profil supprimé".to_owned()
        } else {
            format!("{removed} profils supprimés")
        };
        Ok(if cleaned {
            format!("{result}. Fichiers et trousseaux conservés.")
        } else {
            format!("{result}. Le nettoyage des secrets Linux n’a pas pu être confirmé.")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::{PermissionsExt, symlink},
    };

    #[test]
    fn replacement_at_the_same_name_invalidates_a_pinned_target() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("sample.kpf");
        fs::write(&path, b"first").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        let directory = Directory::new(root.path()).unwrap();
        let target = PinnedCatalog::open(&directory, &path, &"ab".repeat(16)).unwrap();
        target.check().unwrap();
        let other = root.path().join("other");
        fs::rename(&path, &other).unwrap();
        symlink(&other, &path).unwrap();
        assert_eq!(target.check(), Err(CHANGED));
        fs::remove_file(&path).unwrap();
        fs::write(&path, b"first").unwrap();
        assert_eq!(target.check(), Err(CHANGED));
        assert_eq!(fs::read(&other).unwrap(), b"first");
    }
}
