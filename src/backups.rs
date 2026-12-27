//! Only the engine holds the locations of checked portable exports. Receipts
//! expire with the open keyring, and are useless after any filesystem change.
use crate::{
    error::*,
    keys::Ring,
    storage::{self, Stamp},
};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Default)]
pub struct Receipts(HashMap<String, Arc<Receipt>>);
pub struct Receipt {
    path: PathBuf,
    stamp: Stamp,
}

#[derive(Serialize)]
pub struct TestResult {
    pub recovered: usize,
    pub matching: usize,
}

impl Receipt {
    /// Bind the evidence to the exact descriptor that supplied the authenticated bytes.
    pub fn read(path: &Path) -> Result<(Self, Vec<u8>)> {
        let file = storage::regular(path)?;
        let stamp = storage::stamp(&file.metadata()?);
        let receipt = Self {
            path: path.to_owned(),
            stamp,
        };
        let bytes = storage::read_bounded(file, crate::envelope::MAX_INPUT)?;
        check(receipt.available(), CHANGED)?;
        Ok((receipt, bytes))
    }
    fn available(&self) -> bool {
        storage::regular(&self.path)
            .and_then(|f| Ok(storage::stamp(&f.metadata()?)))
            .is_ok_and(|s| s == self.stamp)
    }
}
impl Receipts {
    pub fn record(&mut self, receipt: Receipt, ids: Vec<String>) -> Result<()> {
        check(receipt.available(), CHANGED)?;
        let shared = Arc::new(receipt);
        for id in ids {
            self.0.insert(id, shared.clone());
        }
        Ok(())
    }
    pub fn remove(&mut self, id: &str) {
        self.0.remove(id);
    }
    pub fn covered(&self) -> HashSet<&str> {
        let mut checked = HashMap::new();
        self.0
            .iter()
            .filter_map(|(id, r)| {
                let valid = checked
                    .entry(Arc::as_ptr(r))
                    .or_insert_with(|| r.available());
                valid.then_some(id.as_str())
            })
            .collect()
    }
    pub fn require(&self, ids: &[String]) -> Result<()> {
        check(
            !ids.is_empty()
                && ids
                    .iter()
                    .all(|id| self.0.get(id).is_some_and(|r| r.available())),
            BACKUP_REQUIRED,
        )
    }
}
pub fn test(path: &Path, pw: &[u8], active: Option<&mut Ring>) -> Result<TestResult> {
    let (receipt, bytes) = Receipt::read(path)?;
    let mut isolated = Ring::session()?;
    isolated.restore_bytes(&bytes, pw)?;
    let recovered = isolated.data.entries.len();
    let mut matching = 0;
    if let Some(ring) = active {
        let ids = isolated
            .data
            .entries
            .iter()
            .filter(|e| ring.entry(&e.id).is_ok_and(|a| a.bytes == e.bytes))
            .map(|e| e.id.clone())
            .collect::<Vec<_>>();
        matching = ids.len();
        ring.proofs.record(receipt, ids)?;
    } else {
        check(receipt.available(), CHANGED)?;
    }
    Ok(TestResult {
        recovered,
        matching,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::KeySize;
    #[test]
    fn coverage_requires_exact_available_backups_and_leaves_keys_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("backup.kkey");
        let pass = b"temporary fixture passphrase";
        let mut ring = Ring::session().unwrap();
        let a = ring.generate("first", KeySize::K256).unwrap();
        let b = ring.generate("second", KeySize::K512).unwrap();
        ring.export(&a, &path, pass).unwrap();
        assert!(ring.proofs.require(&[a.clone(), b]).is_err());
        ring.proofs = Receipts::default();
        let before = serde_json::to_vec(&ring.data).unwrap();
        assert!(test(&path, b"incorrect passphrase", Some(&mut ring)).is_err());
        assert!(ring.proofs.covered().is_empty());
        assert_eq!(test(&path, pass, Some(&mut ring)).unwrap().matching, 1);
        assert_eq!(before, serde_json::to_vec(&ring.data).unwrap());
        ring.proofs.require(std::slice::from_ref(&a)).unwrap();
        std::fs::remove_file(path).unwrap();
        assert!(ring.proofs.require(&[a]).is_err());
    }
}
