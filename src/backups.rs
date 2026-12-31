//! An unlocked persistent ring can recognize byte-identical copies of previously
//! recovered exports. Only the engine can read the local XGEN receipt index.
//! No path, backup password or live filesystem stamp is stored in the key catalog.
use crate::{
    envelope::{Envelope, HEADER_ID, MAX_INPUT},
    error::*,
    keys::{Catalog, MAX_KEYS, Ring},
    storage::{self, Stamp},
};
use gen_cypher::vault::{Usage, Vault};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};
use zeroize::ZeroizeOnDrop;

pub(crate) const MAGIC: &[u8; 8] = b"GCDBKP01";
const PURPOSE: &[u8] = b"gen-cypher-desktop/verified-export/v1";
const COPIES: usize = 2;

#[derive(Default)]
pub struct Receipts {
    files: Vec<Receipt>,
    previous: Option<Vec<u8>>,
    pub memory_only: bool,
}

#[derive(Clone, Serialize, Deserialize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    path: String,
    ids: Vec<String>,
    sealed: String,
    tag: String,
    // Loading an encrypted record is never enough to authorize deletion.
    #[serde(skip)]
    #[zeroize(skip)]
    stamp: Option<Stamp>,
}

#[derive(Serialize)]
pub struct TestResult {
    pub recovered: usize,
    pub matching: usize,
    #[serde(rename = "allOpen", skip_serializing_if = "std::ops::Not::not")]
    pub all_open: bool,
}

fn index_path(catalog: &Path) -> PathBuf {
    let mut name = catalog.as_os_str().to_owned();
    name.push(".checks");
    name.into()
}

fn envelope(ring: &Envelope) -> Envelope {
    Envelope {
        header: [MAGIC.as_slice(), &ring.header[HEADER_ID]].concat(),
        ..*ring
    }
}

impl Receipt {
    pub fn read(path: &Path) -> Result<(Self, Vec<u8>)> {
        let file = storage::regular(path)?;
        let stamp = storage::stamp(&file.metadata()?);
        let receipt = Self {
            path: path.to_str().ok_or(INVALID)?.to_owned(),
            stamp: Some(stamp),
            ids: vec![],
            sealed: String::new(),
            tag: String::new(),
        };
        let bytes = storage::read_bounded(file, MAX_INPUT)?;
        check(receipt.available(), CHANGED)?;
        Ok((receipt, bytes))
    }
    fn available(&self) -> bool {
        self.stamp.is_some_and(|stamp| {
            storage::regular(Path::new(&self.path))
                .and_then(|f| Ok(storage::stamp(&f.metadata()?)))
                .is_ok_and(|s| s == stamp)
        })
    }
    fn seal(&mut self, env: &Envelope, vault: &mut Vault, bytes: &[u8]) -> Result<()> {
        let handle = vault.generate(Usage::MacKey)?;
        let result = (|| -> Result<()> {
            self.sealed = hex::encode(vault.seal(handle, env.seal, &env.header)?);
            self.tag = hex::encode(vault.mac_tag(handle, bytes, PURPOSE, 32)?);
            Ok(())
        })();
        vault.destroy(handle)?;
        result
    }
    fn verify(&mut self, env: &Envelope, vault: &mut Vault) -> Result<()> {
        self.stamp = None;
        let (current, bytes) = Self::read(Path::new(&self.path))?;
        let tag = hex::decode(&self.tag).map_err(|_| INVALID)?;
        let blob = hex::decode(&self.sealed).map_err(|_| INVALID)?;
        check(tag.len() == 32, INVALID)?;
        let handle = vault.unseal(&blob, env.seal, &env.header, Usage::MacKey)?;
        let verified = vault.verify_mac(handle, &bytes, PURPOSE, &tag);
        vault.destroy(handle)?;
        check(verified? && current.available(), CHANGED)?;
        self.stamp = current.stamp;
        Ok(())
    }
}

impl Receipts {
    pub fn load(catalog: &Path, env: &Envelope, data: &Catalog, vault: &mut Vault) -> Self {
        let bytes = match storage::private_catalog(&index_path(catalog), MAX_INPUT) {
            Ok(bytes) => bytes,
            Err(NOT_FOUND) => return Self::default(),
            Err(_) => {
                return Self {
                    memory_only: true,
                    ..Self::default()
                };
            }
        };
        let index = envelope(env);
        let parsed = bytes
            .strip_prefix(index.header.as_slice())
            .ok_or(INVALID)
            .and_then(|body| index.read_json::<Vec<Receipt>>(vault, body));
        let Ok(mut files) = parsed else {
            // Do not trust or overwrite an unreadable index.
            return Self {
                memory_only: true,
                ..Self::default()
            };
        };
        let allowed = data
            .entries
            .iter()
            .map(|e| e.id.as_str())
            .collect::<HashSet<_>>();
        files.retain_mut(|f| {
            f.ids.retain(|id| allowed.contains(id.as_str()));
            !f.ids.is_empty()
                && f.path.len() <= 4096
                && Path::new(&f.path).is_absolute()
                && f.sealed.len() <= 2 * gen_cypher::vault::MAX_SEALED_BYTES
                && f.tag.len() == 64
        });
        let mut loaded = Self {
            files,
            previous: Some(bytes),
            memory_only: false,
        };
        loaded.refresh(env, vault);
        loaded
    }
    pub fn refresh(&mut self, env: &Envelope, vault: &mut Vault) {
        let index = envelope(env);
        for file in &mut self.files {
            if crate::operation::checkpoint().is_err() {
                break;
            }
            if !file.available() && !file.tag.is_empty() {
                let _ = file.verify(&index, vault);
            }
        }
    }
    // A preference write failure must not invalidate an already verified backup.
    pub fn save(&mut self, catalog: &Path, env: &Envelope, vault: &Vault) {
        if self.memory_only {
            return;
        }
        let result = envelope(env).encode(vault, &self.files).and_then(|bytes| {
            storage::atomic(&index_path(catalog), &bytes, self.previous.as_deref())?;
            self.previous = Some(bytes);
            Ok(())
        });
        self.memory_only = result.is_err();
    }
    pub fn record(
        &mut self,
        mut file: Receipt,
        ids: Vec<String>,
        bytes: &[u8],
        env: &Envelope,
        vault: &mut Vault,
        catalog: Option<&Path>,
    ) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        check(file.available(), CHANGED)?;
        if catalog.is_some() && file.seal(&envelope(env), vault, bytes).is_err() {
            self.memory_only = true;
        }
        // Keep two independent locations per key. A second test must never
        // discard all evidence for the first copy on a different medium.
        file.ids = ids;
        self.files.retain(|old| old.path != file.path);
        self.files.push(file);
        let mut counts = HashMap::<String, usize>::with_capacity(MAX_KEYS);
        for file in self.files.iter_mut().rev() {
            file.ids.retain(|id| {
                let count = counts.entry(id.clone()).or_default();
                *count += 1;
                *count <= COPIES
            });
        }
        self.files.retain(|file| !file.ids.is_empty());
        if let Some(path) = catalog {
            self.save(path, env, vault);
        }
        Ok(())
    }
    pub fn remove(&mut self, id: &str) {
        for file in &mut self.files {
            file.ids.retain(|i| i != id);
        }
        self.files.retain(|f| !f.ids.is_empty());
    }
    pub fn known(&self) -> HashSet<&str> {
        self.files
            .iter()
            .flat_map(|f| f.ids.iter().map(String::as_str))
            .collect()
    }
    pub fn covered(&self) -> HashSet<&str> {
        self.files
            .iter()
            .filter(|f| f.available())
            .flat_map(|f| f.ids.iter().map(String::as_str))
            .collect()
    }
    pub fn require(&self, ids: &[String]) -> Result<()> {
        check(
            !ids.is_empty()
                && ids.iter().all(|id| {
                    self.files
                        .iter()
                        .rev()
                        .any(|file| file.ids.contains(id) && file.available())
                }),
            BACKUP_REQUIRED,
        )
    }
}
pub fn test(path: &Path, pw: &[u8], active: Option<&mut Ring>) -> Result<TestResult> {
    compare(path, pw, active.into_iter(), false)
}
pub fn test_all(path: &Path, pw: &[u8], rings: &mut [Ring]) -> Result<TestResult> {
    compare(path, pw, rings.iter_mut(), true)
}
fn compare<'a>(
    path: &Path,
    pw: &[u8],
    rings: impl Iterator<Item = &'a mut Ring>,
    all_open: bool,
) -> Result<TestResult> {
    let (receipt, bytes) = Receipt::read(path)?;
    let mut isolated = Ring::session()?;
    isolated.restore_bytes(&bytes, pw)?;
    let recovered = isolated.data.entries.len();
    let mut matching = HashSet::new();
    let entries = isolated
        .data
        .entries
        .iter()
        .map(|e| (e.id.as_str(), e.bytes))
        .collect::<HashMap<_, _>>();
    for ring in rings {
        crate::operation::checkpoint()?;
        let ids = ring
            .data
            .entries
            .iter()
            .filter(|e| entries.get(e.id.as_str()) == Some(&e.bytes))
            .map(|e| e.id.clone())
            .collect::<Vec<_>>();
        if !ids.is_empty() {
            matching.extend(ids.iter().cloned());
            ring.record_backup(receipt.clone(), ids, &bytes)?;
        }
    }
    check(receipt.available(), CHANGED)?;
    Ok(TestResult {
        recovered,
        matching: matching.len(),
        all_open,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::KeySize;
    #[test]
    fn coverage_requires_exact_available_backups_and_leaves_keys_untouched() {
        let _scope = crate::operation::test_scope();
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
