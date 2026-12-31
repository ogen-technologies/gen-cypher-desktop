//! All open catalogs participate in file operations. Administrative commands
//! still own one explicit target. The index contains identifiers, never handles.
use super::{Entry, GenCypher, Handle, Ring, Vault, entry_id};
use crate::{error::*, ipc::Password};
use std::collections::HashMap;

// Bound the combined catalog projection on the existing local IPC channel.
// This counts entries including duplicates. The on-disk per-ring limit is unchanged.
const MAX_ENTRIES: usize = 4096;
pub(crate) const CAPACITY: Error =
    Error("Limite de 4 096 entrées ouvertes. Verrouillez un trousseau avant d’ajouter ces clés.");

pub(crate) trait KeySource {
    fn entry(&self, id: &str) -> Result<&Entry>;
    fn ids(&self) -> Vec<String>;
    fn cipher(&mut self, id: &str) -> Result<GenCypher>;
    fn file_key(
        &mut self,
        ids: &[String],
        aad: &[u8],
        wrapped: Option<&[u8]>,
    ) -> Result<(GenCypher, Vec<u8>)>;
}

#[cfg(test)]
impl KeySource for Ring {
    fn entry(&self, id: &str) -> Result<&Entry> {
        self.entry(id)
    }
    fn ids(&self) -> Vec<String> {
        self.data.entries.iter().map(|e| e.id.clone()).collect()
    }
    fn cipher(&mut self, id: &str) -> Result<GenCypher> {
        self.cipher(id)
    }
    fn file_key(
        &mut self,
        ids: &[String],
        aad: &[u8],
        wrapped: Option<&[u8]>,
    ) -> Result<(GenCypher, Vec<u8>)> {
        self.file_key(ids, aad, wrapped)
    }
}

#[derive(Default)]
pub(crate) struct OpenRings {
    rings: Vec<Ring>,
    focus: usize,
    // Earliest open copy is stable across changes of the management tab.
    index: HashMap<String, (usize, usize)>,
}
impl OpenRings {
    pub fn into_rings(self) -> Vec<Ring> {
        self.rings
    }
    pub fn all_mut(&mut self) -> &mut [Ring] {
        &mut self.rings
    }
    pub fn all(&self) -> &[Ring] {
        &self.rings
    }
    pub fn current(&self) -> Option<&Ring> {
        self.rings.get(self.focus)
    }
    pub fn active(&self) -> usize {
        self.focus
    }
    pub fn current_mut(&mut self) -> Result<&mut Ring> {
        self.rings.get_mut(self.focus).ok_or(LOCKED)
    }
    pub fn source(&mut self) -> Option<&mut dyn KeySource> {
        if self.rings.is_empty() {
            None
        } else {
            Some(self)
        }
    }
    fn locate(&self, id: &str, desktop: bool) -> Option<usize> {
        self.rings
            .iter()
            .position(|r| r.id == id && r.is_desktop() == desktop)
    }
    pub fn contains(&self, id: &str, desktop: bool) -> bool {
        self.locate(id, desktop).is_some()
    }
    pub fn focus(&mut self, id: &str, desktop: bool) -> Result<()> {
        self.focus = self.locate(id, desktop).ok_or(LOCKED)?;
        Ok(())
    }
    pub fn refresh(&mut self) {
        for ring in &mut self.rings {
            ring.refresh_backups()
        }
    }
    pub fn remaining(&self) -> usize {
        MAX_ENTRIES.saturating_sub(
            self.rings
                .iter()
                .map(|r| r.data.entries.len())
                .sum::<usize>(),
        )
    }
    pub fn insert(&mut self, ring: Ring) -> Result<()> {
        check(!self.contains(&ring.id, ring.is_desktop()), STALE)?;
        check(ring.data.entries.len() <= self.remaining(), CAPACITY)?;
        for e in &ring.data.entries {
            if let Ok(other) = self.entry(&e.id) {
                check(other.bytes == e.bytes, AUTH)?;
            }
        }
        self.focus = self.rings.len();
        self.rings.push(ring);
        self.reindex();
        Ok(())
    }
    pub fn close(&mut self) {
        if self.rings.is_empty() {
            return;
        }
        self.rings.remove(self.focus);
        self.focus = self.focus.min(self.rings.len().saturating_sub(1));
        self.reindex();
    }
    pub fn reindex(&mut self) {
        self.index.clear();
        for (i, r) in self.rings.iter().enumerate() {
            for (j, key) in r.data.entries.iter().enumerate() {
                self.index.entry(key.id.clone()).or_insert((i, j));
            }
        }
    }
    pub fn require(&self, ids: &[String]) -> Result<()> {
        check(
            !ids.is_empty()
                && ids.iter().all(|id| {
                    self.rings.iter().any(|r| {
                        r.entry(id).is_ok() && r.proofs.require(std::slice::from_ref(id)).is_ok()
                    })
                }),
            BACKUP_REQUIRED,
        )
    }
    fn position(&self, id: &str) -> Result<(usize, usize)> {
        self.index.get(id).copied().ok_or(LOCKED)
    }
}
impl KeySource for OpenRings {
    fn entry(&self, id: &str) -> Result<&Entry> {
        let (r, k) = self.position(id)?;
        self.rings[r]
            .data
            .entries
            .get(k)
            .filter(|e| e.id == id)
            .ok_or(LOCKED)
    }
    fn ids(&self) -> Vec<String> {
        self.rings
            .iter()
            .enumerate()
            .flat_map(|(i, r)| {
                r.data
                    .entries
                    .iter()
                    .filter(move |e| self.index.get(&e.id).is_some_and(|p| p.0 == i))
                    .map(|e| e.id.clone())
            })
            .collect()
    }
    fn cipher(&mut self, id: &str) -> Result<GenCypher> {
        let (r, _) = self.position(id)?;
        self.rings[r].cipher(id)
    }
    fn file_key(
        &mut self,
        ids: &[String],
        aad: &[u8],
        wrapped: Option<&[u8]>,
    ) -> Result<(GenCypher, Vec<u8>)> {
        check(
            (2..=crate::protection::MAX_KEYS).contains(&ids.len())
                && ids.windows(2).all(|p| p[0] < p[1]),
            INVALID,
        )?;
        let positions = ids
            .iter()
            .map(|id| self.position(id))
            .collect::<Result<Vec<_>>>()?;
        let first = positions[0].0;
        if positions.iter().all(|(i, _)| *i == first) {
            return self.rings[first].file_key(ids, aad, wrapped);
        }
        // Handles are local to a Vault. Only the required keys are ever
        // re-sealed for this file, in the same canonical order as a single ring.
        let mut operation = Vault::default();
        let mut handles = Vec::with_capacity(ids.len());
        for ((i, j), id) in positions.into_iter().zip(ids) {
            crate::operation::checkpoint()?;
            handles.push(self.rings[i].lend(j, id, &mut operation)?);
        }
        let blob = match wrapped {
            Some(bytes) => bytes.to_vec(),
            None => operation.wrap_new_file_key(&handles, aad)?,
        };
        let cipher = operation.open_file_key(&handles, &blob, aad)?;
        Ok((cipher, blob))
    }
}
impl Ring {
    // The transfer key is fresh for each handle, held on a locked non-dumpable
    // page. No key material from either catalog crosses the Vault API in clear.
    fn lend(&mut self, index: usize, id: &str, to: &mut Vault) -> Result<Handle> {
        let e = self
            .data
            .entries
            .get(index)
            .filter(|e| e.id == id)
            .ok_or(LOCKED)?;
        let aad = [
            b"gen-cypher-desktop/session-transfer/v1/".as_slice(),
            id.as_bytes(),
        ]
        .concat();
        let mut page = Password::new()?;
        let random = &mut page.buffer()[..32];
        getrandom::fill(random).map_err(|_| Error("Aléa système indisponible."))?;
        let dst = to.import_recovery_key(random)?;
        let src = self.vault.import_recovery_key(random)?;
        drop(page);
        let sealed = (|| -> Result<_> {
            let handle = self.envelope.unseal(&mut self.vault, e)?;
            let result = self.vault.seal(handle, src, &aad);
            self.vault.destroy(handle)?;
            Ok(result?)
        })();
        self.vault.destroy(src)?;
        let handle = to.unseal(&sealed?, dst, &aad, e.bytes.usage())?;
        to.destroy(dst)?;
        check(entry_id(to, handle)? == id, AUTH)?;
        Ok(handle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::KeySize;
    fn ring(n: usize) -> Ring {
        let mut r = Ring::session().unwrap();
        r.id = format!("{n:032x}");
        r
    }
    #[test]
    fn separate_vaults_and_combined_backup_use_the_same_file_format() {
        let _scope = crate::operation::test_scope();
        let d = tempfile::tempdir().unwrap();
        let pw = b"fixture password: multi source";
        let mut open = OpenRings::default();
        let mut merged = Ring::session().unwrap();
        let mut ids = Vec::new();
        for n in 0..2 {
            let mut r = ring(n);
            let id = r
                .generate("Same", if n == 0 { KeySize::K256 } else { KeySize::K512 })
                .unwrap();
            let path = d.path().join(format!("{n}.kkey"));
            r.export(&id, &path, pw).unwrap();
            merged.import(&path, pw).unwrap();
            ids.push(id);
            open.insert(r).unwrap();
        }
        ids.sort();
        open.require(&ids).unwrap();
        let (_, wrapped) = open.file_key(&ids, b"fixture", None).unwrap();
        merged.file_key(&ids, b"fixture", Some(&wrapped)).unwrap();
        let (_, old) = merged.file_key(&ids, b"legacy", None).unwrap();
        open.file_key(&ids, b"legacy", Some(&old)).unwrap();
        assert!(open.file_key(&ids, b"different", Some(&old)).is_err());
        let shared = open.ids()[0].clone();
        open.insert(merged).unwrap();
        assert_eq!(open.ids().len(), 2);
        assert!(open.insert(Ring::session().unwrap()).is_err());
        open.focus(&format!("{:032x}", 0), false).unwrap();
        open.close();
        assert!(open.entry(&shared).is_ok());
        open.file_key(&ids, b"fixture", Some(&wrapped)).unwrap();
        open.focus("temp", false).unwrap();
        open.close();
        assert!(open.entry(&shared).is_err());
        assert_eq!(open.require(&ids), Err(BACKUP_REQUIRED));
        assert!(open.file_key(&ids, b"fixture", Some(&wrapped)).is_err());
    }
    #[test]
    fn eight_owners_are_order_independent_and_release_each_handle() {
        let _scope = crate::operation::test_scope();
        let mut open = OpenRings::default();
        for n in 0..8 {
            let mut r = ring(n);
            r.generate("Demo", KeySize::K256).unwrap();
            open.insert(r).unwrap();
        }
        let mut ids = open.ids();
        ids.sort();
        let (_, wrapped) = open.file_key(&ids, b"fixture", None).unwrap();
        open.rings.reverse();
        open.reindex();
        for _ in 0..4 {
            open.file_key(&ids, b"fixture", Some(&wrapped)).unwrap();
        }
        assert!(
            open.file_key(&ids[..7], b"fixture", Some(&wrapped))
                .is_err()
        );
        assert!(
            open.file_key(&[ids[0].clone(), ids[0].clone()], b"fixture", None)
                .is_err()
        );
    }
}
