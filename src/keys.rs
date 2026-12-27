//! Only sealed GCSL data leaves the vault. Headers and all user metadata are
//! bound to the XGF3 envelope. A local sealed object is never a recovery export.
use crate::backups::{Receipt, Receipts};
use crate::{envelope::*, error::*, storage};
use gen_cypher::{
    GenCypher,
    vault::{Handle, Usage, Vault},
};
use serde::{Deserialize, Serialize};
use std::{
    ffi::CStr,
    path::{Path, PathBuf},
};
use zeroize::{Zeroize, ZeroizeOnDrop};
const MAX_KEYS: usize = 1024;
pub fn label(s: &str) -> Result<String> {
    let s = s.trim();
    check(
        !s.is_empty()
            && s.chars().count() <= 64
            && !s.chars().any(|c| {
                c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            }),
        Error("Nom invalide. Saisissez de 1 à 64 caractères."),
    )?;
    Ok(s.into())
}
/// The byte count belongs to a file key. Catalog protection always stays K512.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub enum KeySize {
    K256,
    #[default]
    K512,
}
impl TryFrom<u16> for KeySize {
    type Error = &'static str;
    fn try_from(value: u16) -> std::result::Result<Self, Self::Error> {
        match value {
            32 => Ok(Self::K256),
            64 => Ok(Self::K512),
            _ => Err("Choisissez une clé de 32 ou 64 octets."),
        }
    }
}
impl From<KeySize> for u16 {
    fn from(value: KeySize) -> Self {
        value.usage().material_len() as u16
    }
}
impl KeySize {
    fn usage(self) -> Usage {
        match self {
            Self::K256 => Usage::XgenK256,
            Self::K512 => Usage::XgenK512,
        }
    }
    fn legacy(&self) -> bool {
        *self == Self::K512
    }
}

#[derive(Clone, Serialize, Deserialize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub saved: bool,
    // Omit for K512 so old readers can still load a K512-only catalog.
    #[serde(default, skip_serializing_if = "KeySize::legacy")]
    #[zeroize(skip)]
    pub bytes: KeySize,
    blob: String,
}
#[derive(Clone, Serialize, Deserialize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    pub name: String,
    pub entries: Vec<Entry>,
}
impl Envelope {
    fn aad(&self, id: &str) -> Vec<u8> {
        [b"krypted/entry/v1/".as_slice(), &self.header, id.as_bytes()].concat()
    }
    fn unseal(&self, v: &mut Vault, e: &Entry) -> Result<Handle> {
        let blob = hex::decode(&e.blob).map_err(|_| INVALID)?;
        let h = v.unseal(&blob, self.seal, &self.aad(&e.id), e.bytes.usage())?;
        if !matches!(entry_id(v,h),Ok(ref id) if *id==e.id) {
            v.destroy(h)?;
            return Err(AUTH);
        }
        Ok(h)
    }
    fn decode(&self, v: &mut Vault, bytes: &[u8]) -> Result<Catalog> {
        let data: Catalog = self.read_json(v, bytes)?;
        label(&data.name)?;
        check(
            data.entries.len() <= MAX_KEYS
                && (!self.header.starts_with(KEY) || data.entries.len() == 1),
            INVALID,
        )?;
        let mut ids = std::collections::HashSet::new();
        for e in &data.entries {
            check(
                e.id.len() == 32
                    && e.blob.len() <= 2 * gen_cypher::vault::MAX_SEALED_BYTES
                    && ids.insert(&e.id),
                INVALID,
            )?;
            label(&e.name)?;
            let h = self.unseal(v, e)?;
            v.destroy(h)?;
        }
        Ok(data)
    }
}
fn entry_id(v: &Vault, h: Handle) -> Result<String> {
    Ok(hex::encode(&v.quiet_fingerprint(h)?[..16]))
}
struct Backing {
    path: PathBuf,
    previous: Vec<u8>,
}
pub struct Ring {
    pub proofs: Receipts,
    pub data: Catalog,
    pub id: String,
    backing: Option<Backing>,
    vault: Vault,
    envelope: Envelope,
}
impl Ring {
    pub fn session() -> Result<Self> {
        let mut v = Vault::default();
        let env = Envelope {
            header: prefix(BUNDLE)?,
            seal: v.generate(Usage::SealingKey)?,
            outer: v.generate(Usage::XgenK512)?,
        };
        Ok(Self {
            proofs: Receipts::default(),
            data: Catalog {
                name: "Session temporaire".into(),
                entries: vec![],
            },
            id: "temp".into(),
            backing: None,
            vault: v,
            envelope: env,
        })
    }
    pub fn new(root: &Path, name: &str, password: &[u8]) -> Result<Self> {
        Self::create(root, name, password, DEVICE)
    }
    fn create(root: &Path, name: &str, password: &[u8], device: &CStr) -> Result<Self> {
        Self::create_kind(root, name, password, device, LOCAL)
    }
    pub fn desktop(root: &Path, name: &str, password: &[u8]) -> Result<Self> {
        Self::create_kind(root, name, password, DEVICE, DESKTOP)
    }
    pub fn is_desktop(&self) -> bool {
        self.envelope.header.starts_with(DESKTOP)
    }
    fn create_kind(
        root: &Path,
        name: &str,
        password: &[u8],
        device: &CStr,
        kind: &[u8; 8],
    ) -> Result<Self> {
        let data = Catalog {
            name: label(name)?,
            entries: vec![],
        };
        let mut v = Vault::default();
        let env = derive(&mut v, prefix(kind)?, password, device, true)?;
        let id = hex::encode(&env.header[HEADER_ID]);
        let path = root.join(format!(
            "{id}.{}",
            if kind == DESKTOP { "kds" } else { "kdb" }
        ));
        let encoded = env.encode(&v, &data)?;
        // Prove that the new device object opens before publishing it.
        env.release(&mut v);
        let ring = Self::read(&path, &id, &encoded, password, device)?;
        storage::atomic(&path, &encoded, None)?;
        Ok(ring)
    }
    pub fn open(path: &Path, id: &str, password: &[u8]) -> Result<Self> {
        Self::read(
            path,
            id,
            &storage::private_catalog(path, MAX_INPUT)?,
            password,
            DEVICE,
        )
    }
    fn read(path: &Path, id: &str, bytes: &[u8], password: &[u8], device: &CStr) -> Result<Self> {
        let (header, body) = split(
            bytes,
            if path.extension().is_some_and(|ext| ext == "kds") {
                &[DESKTOP]
            } else {
                &[LOCAL]
            },
        )?;
        check(id == hex::encode(&header[HEADER_ID]), INVALID)?;
        let mut v = Vault::default();
        let env = derive(&mut v, header.to_vec(), password, device, false)?;
        let data = env.decode(&mut v, body)?;
        Ok(Self {
            proofs: Receipts::default(),
            data,
            id: id.into(),
            backing: Some(Backing {
                path: path.into(),
                previous: bytes.to_vec(),
            }),
            vault: v,
            envelope: env,
        })
    }
    fn update(&mut self, next: Catalog) -> Result<()> {
        check(next.entries.len() <= MAX_KEYS, LIMIT)?;
        if let Some(backing) = &mut self.backing {
            let bytes = self.envelope.encode(&self.vault, &next)?;
            self.envelope
                .decode(&mut self.vault, &bytes[self.envelope.header.len()..])?;
            storage::atomic(&backing.path, &bytes, Some(&backing.previous))?;
            backing.previous = bytes;
        }
        self.data = next;
        Ok(())
    }
    pub fn generate(&mut self, name: &str, bytes: KeySize) -> Result<String> {
        let name = label(name)?;
        let h = self.vault.generate(bytes.usage())?;
        let entry = (|| -> Result<Entry> {
            let id = entry_id(&self.vault, h)?;
            let blob = hex::encode(self.vault.seal(
                h,
                self.envelope.seal,
                &self.envelope.aad(&id),
            )?);
            Ok(Entry {
                id,
                name,
                blob,
                saved: false,
                bytes,
            })
        })();
        self.vault.destroy(h)?;
        let entry = entry?;
        let id = entry.id.clone();
        let mut next = self.data.clone();
        next.entries.push(entry);
        self.update(next)?;
        Ok(id)
    }
    pub fn entry(&self, id: &str) -> Result<&Entry> {
        self.data.entries.iter().find(|e| e.id == id).ok_or(LOCKED)
    }
    pub fn edit(&mut self, id: &str, name: Option<&str>) -> Result<()> {
        let mut next = self.data.clone();
        if id.is_empty() {
            next.name.zeroize();
            next.name = label(name.ok_or(INVALID)?)?;
        } else {
            self.entry(id)?;
            match name {
                Some(s) => {
                    let entry = next.entries.iter_mut().find(|e| e.id == id).ok_or(LOCKED)?;
                    entry.name.zeroize();
                    entry.name = label(s)?
                }
                None => next.entries.retain(|e| e.id != id),
            }
        }
        self.update(next)
    }
    pub fn cipher(&mut self, id: &str) -> Result<GenCypher> {
        let e = self.entry(id)?.clone();
        let h = self.envelope.unseal(&mut self.vault, &e)?;
        let x = self.vault.xgen(h, Default::default());
        self.vault.destroy(h)?;
        Ok(x?)
    }
    pub fn file_key(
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
        let mut handles = Vec::with_capacity(ids.len());
        let result = (|| {
            for id in ids {
                let entry = self.entry(id)?.clone();
                handles.push(self.envelope.unseal(&mut self.vault, &entry)?);
            }
            let blob = match wrapped {
                None => self.vault.wrap_new_file_key(&handles, aad)?,
                Some(blob) => blob.to_vec(),
            };
            // Encryption uses the reopened key, so publication also exercises recovery.
            let cipher = self.vault.open_file_key(&handles, &blob, aad)?;
            Ok((cipher, blob))
        })();
        for h in handles {
            let _ = self.vault.destroy(h);
        }
        result
    }
    fn translate(&mut self, other: &Envelope, mut data: Catalog, export: bool) -> Result<Catalog> {
        let (src, dst) = if export {
            (&self.envelope, other)
        } else {
            (other, &self.envelope)
        };
        for e in &mut data.entries {
            let h = src.unseal(&mut self.vault, e)?;
            let sealed = self.vault.seal(h, dst.seal, &dst.aad(&e.id));
            self.vault.destroy(h)?;
            e.blob.zeroize();
            e.blob = hex::encode(sealed?);
            e.saved = true;
        }
        Ok(data)
    }
    pub fn export(&mut self, id: &str, path: &Path, password: &[u8]) -> Result<()> {
        self.export_set(
            if id.is_empty() {
                vec![]
            } else {
                vec![id.to_owned()]
            },
            path,
            password,
            id.is_empty(),
        )
    }
    pub fn export_set(
        &mut self,
        ids: Vec<String>,
        path: &Path,
        password: &[u8],
        bundle: bool,
    ) -> Result<()> {
        let kind = if bundle { BUNDLE } else { KEY };
        check(bundle || ids.len() == 1, INVALID)?;
        let mut subset = self.data.clone();
        if !ids.is_empty() {
            subset.entries.retain(|e| ids.contains(&e.id));
            check(subset.entries.len() == ids.len(), INVALID)?;
        }
        check(!subset.entries.is_empty(), LOCKED)?;
        let env = derive(&mut self.vault, prefix(kind)?, password, DEVICE, false)?;
        let result = self
            .translate(&env, subset, true)
            .and_then(|d| env.encode(&self.vault, &d));
        env.release(&mut self.vault);
        let bytes = result?;
        storage::atomic(path, &bytes, None)?;
        let (receipt, actual) = Receipt::read(path)?;
        check(bytes == actual, CHANGED)?;
        let mut verify = Self::session()?;
        verify.restore_bytes(&actual, password)?;
        let mut next = self.data.clone();
        for e in &mut next.entries {
            if ids.is_empty() || ids.contains(&e.id) {
                check(verify.entry(&e.id)?.bytes == e.bytes, AUTH)?;
                e.saved = true;
            }
        }
        self.update(next)?;
        self.proofs.record(
            receipt,
            verify.data.entries.iter().map(|e| e.id.clone()).collect(),
        )
    }
    pub fn import(&mut self, path: &Path, password: &[u8]) -> Result<String> {
        let (receipt, bytes) = Receipt::read(path)?;
        let ids = self.restore_bytes(&bytes, password)?;
        let id = ids.first().ok_or(INVALID)?.clone();
        self.proofs.record(receipt, ids)?;
        Ok(id)
    }
    pub(crate) fn restore_bytes(&mut self, bytes: &[u8], password: &[u8]) -> Result<Vec<String>> {
        let (header, body) = split(bytes, &[KEY, BUNDLE])?;
        let env = derive(&mut self.vault, header.to_vec(), password, DEVICE, false)?;
        let data = env
            .decode(&mut self.vault, body)
            .and_then(|d| self.translate(&env, d, false));
        env.release(&mut self.vault);
        let entries = std::mem::take(&mut data?.entries);
        check(!entries.is_empty(), INVALID)?;
        let ids = entries.iter().map(|e| e.id.clone()).collect();
        let mut next = self.data.clone();
        for entry in entries {
            if let Some(existing) = next.entries.iter_mut().find(|e| e.id == entry.id) {
                check(existing.bytes == entry.bytes, AUTH)?;
                existing.saved = true;
            } else {
                next.entries.push(entry)
            }
        }
        self.update(next)?;
        Ok(ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PASS: &[u8] = b"gen-cypher-desktop test sample 42!";
    #[test]
    fn key_type_is_authenticated_and_legacy_entries_keep_their_encoding() {
        let mut r = Ring::session().unwrap();
        for size in [KeySize::K256, KeySize::K512] {
            let id = r.generate("Exemple", size).unwrap();
            let mut item = r.entry(&id).unwrap().clone();
            assert_eq!(item.blob.len(), 2 * (48 + size.usage().material_len()));
            let serialized = serde_json::to_value(&item).unwrap();
            if size == KeySize::K512 {
                assert!(serialized.get("bytes").is_none());
            } else {
                assert_eq!(serialized["bytes"], 32);
            }
            assert_eq!(
                serde_json::from_value::<Entry>(serialized).unwrap().bytes,
                size
            );
            item.bytes = if size == KeySize::K512 {
                KeySize::K256
            } else {
                KeySize::K512
            };
            assert!(r.envelope.unseal(&mut r.vault, &item).is_err());
        }
        let wrong = r.vault.generate(Usage::KdfSecret32).unwrap();
        assert!(r.vault.xgen(wrong, Default::default()).is_err());
        for input in ["0", "16", "33", "65", "128", "512", "null", "\"32\""] {
            assert!(serde_json::from_str::<KeySize>(input).is_err());
        }
    }
    #[test]
    fn portable_recovery_is_transactional() {
        let dir = tempfile::tempdir().unwrap();
        let mut r = Ring::session().unwrap();
        let key = r.generate("Personnel", KeySize::K256).unwrap();
        let second = r.generate("Autre", KeySize::K512).unwrap();
        let other_probe = r.cipher(&second).unwrap().encode(b"second", None).unwrap();
        let probe = r.cipher(&key).unwrap().encode(b"recovered", None).unwrap();
        let file = dir.path().join("test.kkey");
        r.export(&key, &file, PASS).unwrap();
        assert!(r.entry(&key).unwrap().saved && !r.entry(&second).unwrap().saved);
        let mut other = Ring::session().unwrap();
        assert!(other.import(&file, b"incorrect phrase").is_err());
        let mut bytes = std::fs::read(&file).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        assert!(other.restore_bytes(&bytes, PASS).is_err());
        assert!(other.data.entries.is_empty());
        other.import(&file, PASS).unwrap();
        assert_eq!(
            other.cipher(&key).unwrap().decode(&probe, None).unwrap(),
            b"recovered"
        );
        let file = dir.path().join("test.kring");
        r.export("", &file, PASS).unwrap();
        other.import(&file, PASS).unwrap();
        assert_eq!(other.data.entries.len(), 2);
        assert_eq!(other.entry(&key).unwrap().bytes, KeySize::K256);
        assert_eq!(other.entry(&second).unwrap().bytes, KeySize::K512);
        assert_eq!(
            other
                .cipher(&second)
                .unwrap()
                .decode(&other_probe, None)
                .unwrap(),
            b"second"
        );
        assert!(other.cipher(&second).unwrap().decode(&probe, None).is_err());
    }
    #[test]
    #[ignore = "Requires libtpms and tcti-libtpms"]
    fn device_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        // libtpms may write NVChip in the working directory. Confine the
        // emulator to a disposable process and directory, even on failure.
        if std::env::var_os("GEN_CYPHER_DESKTOP_TPM_FIXTURE").is_none() {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--ignored", "--exact", "keys::tests::device_roundtrip"])
                .current_dir(dir.path())
                .env("GEN_CYPHER_DESKTOP_TPM_FIXTURE", dir.path())
                .env("TSS2_LOG", "all+none")
                .status()
                .unwrap();
            assert!(status.success());
            return;
        }
        assert_eq!(
            std::env::current_dir().unwrap().as_os_str(),
            std::env::var_os("GEN_CYPHER_DESKTOP_TPM_FIXTURE").unwrap()
        );
        let dev =
            &std::ffi::CString::new(format!("libtpms:{}", dir.path().join("test.tpm").display()))
                .unwrap();
        let mut r = Ring::create(dir.path(), "Test professionnel", PASS, dev).unwrap();
        let key = r.generate("Test", KeySize::K512).unwrap();
        let small = r.generate("Mobile", KeySize::K256).unwrap();
        let probe = r.cipher(&key).unwrap().encode(b"on tpm", None).unwrap();
        let path = r.backing.as_ref().unwrap().path.clone();
        let id = r.id.clone();
        drop(r);
        let bytes = std::fs::read(&path).unwrap();
        let mut other = Ring::create(dir.path(), "Un autre trousseau", PASS, dev).unwrap();
        assert_ne!(other.id, id);
        assert!(other.cipher(&key).is_err());
        assert!(Ring::read(&path, &other.id, &bytes, PASS, dev).is_err());
        assert!(Ring::read(&path, &id, &bytes, b"wrong sample pass", dev).is_err());
        let mut r = Ring::read(&path, &id, &bytes, PASS, dev).unwrap();
        assert_eq!(r.entry(&small).unwrap().bytes, KeySize::K256);
        r.cipher(&small).unwrap();
        assert_eq!(
            r.cipher(&key).unwrap().decode(&probe, None).unwrap(),
            b"on tpm"
        );
        std::fs::write(&path, b"external change").unwrap();
        assert_eq!(r.edit(&key, Some("Another name")), Err(CHANGED));
        assert_eq!(r.entry(&key).unwrap().name, "Test");
        assert_eq!(std::fs::read(path).unwrap(), b"external change");
    }
}
