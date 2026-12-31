//! A keyring is a local catalog, not its portable backups. The GTK confirmation
//! is bound to the exact provider, catalog, session and a single engine request.
use super::Ring;
use crate::{
    colors, device,
    envelope::{DESKTOP, HEADER_ID},
    error::*,
    storage::{Directory, PinnedCatalog, Store},
};
use serde::Serialize;

#[derive(Serialize)]
pub(crate) struct Confirmation<'a> {
    token: &'a str,
    id: &'a str,
    desktop: bool,
    code: &'a str,
    opened: bool,
}

pub(crate) struct Plan {
    token: String,
    directory: Directory,
    target: PinnedCatalog,
    desktop: bool,
    opened: bool,
    code: String,
    sidecars: [Result<Option<PinnedCatalog>>; 2],
}

fn check_open(ring: &Ring, id: &str, desktop: bool) -> Result<()> {
    check(ring.id == id && ring.is_desktop() == desktop, LOCKED)?;
    let backing = ring.backing.as_ref().ok_or(LOCKED)?;
    check(
        crate::storage::private_catalog(&backing.path, backing.previous.len() as u64).as_deref()
            == Ok(backing.previous.as_slice()),
        CHANGED,
    )?;
    let covered = ring.proofs.covered();
    check(
        ring.data
            .entries
            .iter()
            .all(|key| covered.contains(key.id.as_str())),
        RING_BACKUP,
    )
}

// A corrupt or unrelated preference file must not block removal of a lost
// keyring, and must never be unlinked merely because of its extension.
fn sidecar(
    store: &Store,
    dir: &Directory,
    id: &str,
    suffix: &'static str,
    magic: &[u8; 8],
    offset: u64,
) -> Result<Option<PinnedCatalog>> {
    let path = store.object(id, suffix)?;
    let target = match PinnedCatalog::open(dir, &path, id) {
        Ok(t) => t,
        Err(NOT_FOUND) => return Ok(None),
        Err(e) => return Err(e),
    };
    let raw = hex::decode(id).map_err(|_| INVALID)?;
    check(
        target.matches_at(0, magic) && target.matches_at(offset, &raw),
        INVALID,
    )?;
    Ok(Some(target))
}

fn public_code<'a>(id: &'a str, listed: &[String]) -> Result<&'a str> {
    check(
        crate::profiles::valid_id(id) && listed.iter().any(|entry| entry == id),
        INVALID,
    )?;
    let short = &id[..12];
    Ok(
        if listed
            .iter()
            .any(|other| other != id && other.starts_with(short))
        {
            id
        } else {
            short
        },
    )
}

impl Plan {
    pub fn prepare(store: &Store, id: &str, desktop: bool, ring: Option<&Ring>) -> Result<Self> {
        let suffix = if desktop { ".kds" } else { ".kdb" };
        let code = public_code(id, &store.list(suffix)?)?.to_ascii_uppercase();
        let directory = Directory::new(&store.root)?;
        let target = PinnedCatalog::open(&directory, &store.object(id, suffix)?, id)?;
        if let Some(active) = ring {
            check_open(active, id, desktop)?;
        }
        Ok(Self {
            token: hex::encode(random::<16>()?),
            sidecars: [
                sidecar(
                    store,
                    &directory,
                    id,
                    if desktop {
                        ".kds.colors"
                    } else {
                        ".kdb.colors"
                    },
                    colors::MAGIC,
                    9,
                ),
                sidecar(
                    store,
                    &directory,
                    id,
                    if desktop {
                        ".kds.checks"
                    } else {
                        ".kdb.checks"
                    },
                    crate::backups::MAGIC,
                    8,
                ),
            ],
            directory,
            target,
            desktop,
            opened: ring.is_some(),
            code,
        })
    }

    pub fn opened(&self) -> bool {
        self.opened
    }

    pub fn confirmation(&self) -> Confirmation<'_> {
        Confirmation {
            token: &self.token,
            id: &self.target.id,
            desktop: self.desktop,
            code: &self.code,
            opened: self.opened,
        }
    }

    // Secret Service factors can also be used by a pre-rename data directory.
    // Leave the factor intact if a second local catalog might still need it.
    fn can_retire_factor(&self, store: &Store) -> bool {
        let id = &self.target.id;
        let Some(parent) = store.root.parent() else {
            return false;
        };
        let other = if store.root.ends_with("krypted") {
            env!("CARGO_PKG_NAME")
        } else {
            "krypted"
        };
        matches!(
            parent.join(other).join(format!("{id}.kds")).try_exists(),
            Ok(false)
        ) && self.target.matches_at(0, DESKTOP)
            && hex::decode(id).is_ok_and(|raw| self.target.matches_at(HEADER_ID.start as u64, &raw))
    }

    pub fn commit(
        self,
        store: &Store,
        ring: Option<&Ring>,
        token: &str,
        input: &[u8],
    ) -> Result<String> {
        check(self.token == token && self.opened == ring.is_some(), STALE)?;
        check(
            input
                .iter()
                .copied()
                .filter(|b| *b != b' ')
                .map(|b| b.to_ascii_uppercase())
                .eq(self.code.bytes()),
            INVALID,
        )?;
        let id = &self.target.id;
        let suffix = if self.desktop { ".kds" } else { ".kdb" };
        check(
            public_code(id, &store.list(suffix)?)?.eq_ignore_ascii_case(&self.code),
            STALE,
        )?;
        if let Some(active) = ring {
            check_open(active, id, self.desktop)?;
        }
        Directory::check_location(&store.root, self.directory.location()?)?;
        self.target.unlink()?;

        // From here on the catalog is gone. Always retire the in-memory ring,
        // even on durability or optional cleanup failures.
        if self.directory.sync().is_err() {
            return Ok("Trousseau retiré. Le disque n’a pas confirmé la suppression. Vérifiez la liste au redémarrage. Les données annexes ont été conservées.".into());
        }
        let mut files_clean = true;
        for sidecar in &self.sidecars {
            files_clean &= match sidecar {
                Ok(Some(p)) => p.unlink().and_then(|_| self.directory.sync()).is_ok(),
                Ok(None) => true,
                Err(_) => false,
            };
        }
        let factor_clean =
            !self.desktop || (self.can_retire_factor(store) && device::remove_ring_factor(id));
        Ok(match (files_clean, factor_clean) {
            (true, true) => "Trousseau local supprimé. Fichiers, profils et sauvegardes conservés.",
            (false, true) => {
                "Trousseau supprimé. Le nettoyage des données annexes n’a pas pu être confirmé."
            }
            (true, false) => {
                "Trousseau supprimé. Le retrait du secret Linux n’a pas pu être confirmé."
            }
            (false, false) => {
                "Trousseau supprimé. Vérifiez le nettoyage des données annexes et du secret Linux."
            }
        }
        .into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_public_codes_require_the_full_id() {
        let id = "ab".repeat(16);
        let mut listed = vec![id.clone()];
        assert_eq!(public_code(&id, &listed), Ok(&id[..12]));
        listed.push(format!("{}{}", &id[..12], "cd".repeat(10)));
        assert_eq!(public_code(&id, &listed), Ok(id.as_str()));
        assert_eq!(public_code(&id[..12], &listed), Err(INVALID));
        assert_eq!(public_code(&"ef".repeat(16), &listed), Err(INVALID));
    }
}
