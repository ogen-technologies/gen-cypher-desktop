//! Key discovery reads a bounded prefix. Only an authenticated manifest proves
//! the set. Tickets are randomized routing hints, never file-key shares.
use crate::{
    error::*,
    files::{Buffer, Report},
    keys::KeySource,
};
use gen_cypher::GenCypher;
use serde::{Deserialize, Serialize};
use std::{fs::File, io::Write, os::unix::fs::FileExt};
use zeroize::{Zeroize, Zeroizing};

pub const MAX_KEYS: usize = 8;
pub const MAGIC: &[u8; 10] = b"KRYPTD01\x03\x09";
const MULTI: &[u8; 10] = b"KRYPTD02\x03\x09";
const TICKET: &[u8] = b"gen-cypher-desktop/recognition/v2";
const MAX_BLOCK: usize = 16384;
const MAX_TICKET: usize = 4096;
pub(crate) const MAX_SIZE: u64 = 1 << 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[serde(deny_unknown_fields)]
pub struct KeyRef {
    pub id: String,
    pub bytes: u16,
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[serde(deny_unknown_fields)]
pub struct Trace {
    pub file: String,
    pub keys: Vec<KeyRef>,
}
impl Trace {
    pub fn valid(&self) -> bool {
        let hex = |s: &str| {
            s.bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        };
        self.file.len() == 64
            && hex(&self.file)
            && (1..=MAX_KEYS).contains(&self.keys.len())
            && self
                .keys
                .iter()
                .all(|k| k.id.len() == 32 && hex(&k.id) && matches!(k.bytes, 32 | 64))
            && self.keys.windows(2).all(|p| p[0].id < p[1].id)
    }
    pub fn ids(&self) -> Vec<String> {
        self.keys.iter().map(|k| k.id.clone()).collect()
    }
}
pub fn encrypted(file: &File) -> bool {
    let mut tag = [0; 8];
    file.read_exact_at(&mut tag, 0).is_ok() && (tag == MAGIC[..8] || tag == MULTI[..8])
}

pub(crate) fn key_refs(ring: &dyn KeySource, ids: &[String]) -> Result<Vec<KeyRef>> {
    check(
        (1..=MAX_KEYS).contains(&ids.len()) && ids.windows(2).all(|p| p[0] < p[1]),
        INVALID,
    )?;
    ids.iter()
        .map(|id| {
            Ok(KeyRef {
                id: id.clone(),
                bytes: ring.entry(id)?.bytes.into(),
            })
        })
        .collect()
}
fn append_block(prefix: &mut Vec<u8>, block: &[u8], max: usize) -> Result<()> {
    check((1..=max).contains(&block.len()), LIMIT)?;
    prefix.extend((block.len() as u32).to_be_bytes());
    prefix.extend(block);
    Ok(())
}
fn block(f: &File, offset: usize, max: usize) -> Result<Vec<u8>> {
    let mut size = [0; 4];
    f.read_exact_at(&mut size, offset as u64)?;
    let len = u32::from_be_bytes(size) as usize;
    check((1..=max).contains(&len), INVALID)?;
    let mut raw = vec![0; len];
    f.read_exact_at(&mut raw, (offset + 4) as u64)?;
    Ok(raw)
}
fn ticket_aad(fixed: &[u8], index: usize) -> Vec<u8> {
    [TICKET, fixed, &[index as u8]].concat()
}
pub struct FileKey {
    pub cipher: GenCypher,
    pub planned_id: Option<[u8; 32]>,
    prefix: Vec<u8>,
    keys: Vec<KeyRef>,
}
impl FileKey {
    pub fn create(ring: &mut dyn KeySource, ids: &[String]) -> Result<Self> {
        let keys = key_refs(ring, ids)?;
        if ids.len() == 1 {
            return Ok(Self {
                cipher: ring.cipher(&ids[0])?,
                planned_id: None,
                prefix: MAGIC.to_vec(),
                keys,
            });
        }
        let fixed = [MULTI.as_slice(), &random::<32>()?, &[ids.len() as u8]].concat();
        let mut prefix = fixed.clone();
        for (i, id) in ids.iter().enumerate() {
            let ticket = ring
                .cipher(id)?
                .encode(TICKET, Some(&ticket_aad(&fixed, i)))?;
            append_block(&mut prefix, &ticket, MAX_TICKET)?;
        }
        let (cipher, blob) = ring.file_key(ids, &prefix, None)?;
        append_block(&mut prefix, &blob, MAX_BLOCK)?;
        Ok(Self {
            cipher,
            planned_id: None,
            prefix,
            keys,
        })
    }
    fn metadata(&self) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        if self.keys.len() > 1 {
            for k in &self.keys {
                bytes.extend(hex::decode(&k.id).map_err(|_| INVALID)?);
                bytes.push(k.bytes as u8);
            }
        }
        Ok(bytes)
    }
    pub fn write(&self, out: &mut File, len: u64) -> Result<Buffer> {
        check(len <= MAX_SIZE, LIMIT)?;
        let mut header = Zeroizing::new(
            match self.planned_id {
                Some(id) => id,
                None => random::<32>()?,
            }
            .to_vec(),
        );
        header.extend(len.to_be_bytes());
        header.extend(self.metadata()?);
        let mut prefix = self.prefix.clone();
        append_block(
            &mut prefix,
            &self.cipher.encode(&header, Some(&self.prefix))?,
            MAX_BLOCK,
        )?;
        out.write_all(&prefix)?;
        Ok(header)
    }
    fn authenticate(&self, raw: &[u8]) -> Result<Buffer> {
        let header = Zeroizing::new(self.cipher.decode(raw, Some(&self.prefix))?);
        check(header.len() >= 40 && header[40..] == self.metadata()?, AUTH)?;
        check(
            u64::from_be_bytes(header[32..40].try_into().unwrap()) <= MAX_SIZE,
            LIMIT,
        )?;
        Ok(header)
    }
    pub fn read(&self, f: &File) -> Result<(Buffer, u64)> {
        let mut actual = vec![0; self.prefix.len()];
        f.read_exact_at(&mut actual, 0)?;
        check(actual == self.prefix, CHANGED)?;
        let raw = block(f, actual.len(), MAX_BLOCK)?;
        Ok((
            self.authenticate(&raw)?,
            (actual.len() + 4 + raw.len()) as u64,
        ))
    }
    pub fn trace(&self, header: &[u8]) -> Trace {
        Trace {
            file: hex::encode(&header[..32]),
            keys: self.keys.clone(),
        }
    }
}
pub struct Discovery {
    pub found: Vec<String>,
    pub required: usize,
    pub opened: Option<(FileKey, Trace)>,
}
pub struct KeyResolver {
    prefix: Vec<u8>,
    tickets: Vec<Vec<u8>>,
    wrapped: Vec<u8>,
    manifest: Vec<u8>,
}
impl KeyResolver {
    pub fn read(f: &File) -> Result<Self> {
        let mut magic = [0; 10];
        f.read_exact_at(&mut magic, 0)?;
        let mut prefix = magic.to_vec();
        let mut tickets = vec![];
        let mut wrapped = vec![];
        if &magic == MULTI {
            let mut fixed = [0; 33];
            f.read_exact_at(&mut fixed, 10)?;
            let n = fixed[32] as usize;
            check((2..=MAX_KEYS).contains(&n), INVALID)?;
            prefix.extend(fixed);
            for _ in 0..n {
                let ticket = block(f, prefix.len(), MAX_TICKET)?;
                append_block(&mut prefix, &ticket, MAX_TICKET)?;
                tickets.push(ticket);
            }
            wrapped = block(f, prefix.len(), MAX_BLOCK)?;
        } else {
            check(&magic == MAGIC, INVALID)?;
        }
        let offset = prefix.len()
            + if wrapped.is_empty() {
                0
            } else {
                4 + wrapped.len()
            };
        Ok(Self {
            prefix,
            tickets,
            wrapped,
            manifest: block(f, offset, MAX_BLOCK)?,
        })
    }
    pub fn open(&self, ring: &mut dyn KeySource, ids: &[String]) -> Result<(FileKey, Trace)> {
        check(ids.len() == self.tickets.len().max(1), AUTH)?;
        let keys = key_refs(ring, ids)?;
        let mut prefix = self.prefix.clone();
        let cipher = if self.tickets.is_empty() {
            ring.cipher(&ids[0])?
        } else {
            let (x, _) = ring.file_key(ids, &prefix, Some(&self.wrapped))?;
            append_block(&mut prefix, &self.wrapped, MAX_BLOCK)?;
            x
        };
        let key = FileKey {
            cipher,
            planned_id: None,
            prefix,
            keys,
        };
        let trace = key.trace(&key.authenticate(&self.manifest)?);
        Ok((key, trace))
    }
    pub fn resolve(
        &self,
        ring: &mut dyn KeySource,
        preferred: &[String],
        report: &Report,
    ) -> Result<Discovery> {
        let required = self.tickets.len().max(1);
        let mut candidates = ring.ids();
        report("resolve", 0, candidates.len() as u64)?;
        if preferred.len() == required
            && let Ok(pair) = self.open(ring, preferred)
        {
            return Ok(Discovery {
                found: preferred.to_vec(),
                required,
                opened: Some(pair),
            });
        }
        candidates.sort_by_key(|id| !preferred.contains(id));
        let mut slots = vec![None; required];
        let count = candidates.len();
        let aads = (0..self.tickets.len())
            .map(|i| ticket_aad(&self.prefix[..43], i))
            .collect::<Vec<_>>();
        for (index, id) in candidates.iter().enumerate() {
            if index > 0 && index % 8 == 0 {
                report("resolve", index as u64, count as u64)?;
            }
            if self.tickets.is_empty() {
                match self.open(ring, std::slice::from_ref(id)) {
                    Ok(opened) => {
                        return Ok(Discovery {
                            found: vec![id.clone()],
                            required,
                            opened: Some(opened),
                        });
                    }
                    Err(AUTH) => continue,
                    Err(e) => return Err(e),
                }
            }
            let x = ring.cipher(id)?;
            for (i, ticket) in self.tickets.iter().enumerate() {
                if slots[i].is_none() && x.decode(ticket, Some(&aads[i])).is_ok_and(|v| v == TICKET)
                {
                    slots[i] = Some(id.clone());
                    break;
                }
            }
            if slots.iter().all(Option::is_some) {
                break;
            }
        }
        let found = slots.into_iter().flatten().collect::<Vec<_>>();
        let opened = if found.len() == required {
            Some(self.open(ring, &found)?)
        } else {
            None
        };
        Ok(Discovery {
            found,
            required,
            opened,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        files::{SIZE, encrypt_file, restore_file},
        keys::{KeySize, Ring},
        storage::regular,
    };
    fn pass(_: &str, _: u64, _: u64) -> Result<()> {
        Ok(())
    }
    #[test]
    fn all_required_mixed_sets_and_tamper() {
        let _scope = crate::operation::test_scope();
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("photo");
        let dest = d.path().join("out");
        std::fs::create_dir(&dest).unwrap();
        let mut ring = Ring::session().unwrap();
        let mut ids = Vec::new();
        for n in 1..=MAX_KEYS {
            ids.push(
                ring.generate(
                    "Same",
                    if n % 2 == 0 {
                        KeySize::K256
                    } else {
                        KeySize::K512
                    },
                )
                .unwrap(),
            );
            ids.sort();
            let input = vec![
                77;
                if n == 3 {
                    0
                } else if n == 2 {
                    SIZE + 3
                } else {
                    42
                }
            ];
            std::fs::write(&src, &input).unwrap();
            let key = FileKey::create(&mut ring, &ids).unwrap();
            let (path, trace, _) =
                encrypt_file(&regular(&src).unwrap(), &src, Some(d.path()), &key, &pass).unwrap();
            assert!(trace.valid());
            let data = std::fs::read(&path).unwrap();
            for id in &ids {
                assert!(!data.windows(id.len()).any(|x| x == id.as_bytes()));
                assert!(!data.windows(16).any(|x| x == hex::decode(id).unwrap()));
            }
            let file = regular(&path).unwrap();
            let resolver = KeyResolver::read(&file).unwrap();
            let result = resolver.resolve(&mut ring, &[], &pass).unwrap();
            assert_eq!(result.found, ids);
            let (x, actual) = result.opened.unwrap();
            assert!(trace == actual);
            let out = restore_file(&file, &path, &dest, &x, &pass).unwrap();
            assert_eq!(std::fs::read(&out).unwrap(), input);
            std::fs::remove_file(out).unwrap();
            if n > 1 {
                for i in 0..n {
                    let mut short = ids.clone();
                    let missing = short.remove(i);
                    let pos = ring
                        .data
                        .entries
                        .iter()
                        .position(|k| k.id == missing)
                        .unwrap();
                    let e = ring.data.entries.remove(pos);
                    let incomplete = resolver.resolve(&mut ring, &[], &pass).unwrap();
                    assert!(incomplete.opened.is_none());
                    assert_eq!(incomplete.found, short);
                    ring.data.entries.push(e);
                }
                // Authenticating a full-length set still requires the exact keys.
                let mut wrong = ids.clone();
                wrong[0] = ring.generate("Same", KeySize::K512).unwrap();
                wrong.sort();
                assert!(resolver.open(&mut ring, &wrong).is_err());
                assert_ne!(key.prefix, FileKey::create(&mut ring, &ids).unwrap().prefix);
                let mut reversed = ids.clone();
                reversed.reverse();
                assert!(resolver.open(&mut ring, &reversed).is_err());
                for offset in [10, 42, 47, key.prefix.len() - 1, key.prefix.len() + 4] {
                    let mut corrupt = data.clone();
                    corrupt[offset] ^= 1;
                    std::fs::write(&path, corrupt).unwrap();
                    assert!(
                        KeyResolver::read(&file)
                            .and_then(|r| r.open(&mut ring, &ids))
                            .is_err()
                    );
                }
            }
            std::fs::remove_file(path).unwrap();
        }
        let mut duplicate = ids.clone();
        duplicate[0] = ids[1].clone();
        assert!(FileKey::create(&mut ring, &duplicate).is_err());
        ids.push(ring.generate("extra", KeySize::K512).unwrap());
        ids.sort();
        assert!(FileKey::create(&mut ring, &ids).is_err());
    }
    #[test]
    fn large_keyring_and_batch_recognition() {
        let _scope = crate::operation::test_scope();
        let mut ring = Ring::session().unwrap();
        for _ in 0..1024 {
            ring.generate("Fixture", KeySize::K256).unwrap();
        }
        let mut ids = ring
            .data
            .entries
            .iter()
            .rev()
            .take(2)
            .map(|k| k.id.clone())
            .collect::<Vec<_>>();
        ids.sort();
        let mut files = vec![];
        for _ in 0..256 {
            let mut f = tempfile::tempfile().unwrap();
            FileKey::create(&mut ring, &ids)
                .unwrap()
                .write(&mut f, 0)
                .unwrap();
            files.push(f);
        }
        let start = std::time::Instant::now();
        let first = KeyResolver::read(&files[0])
            .unwrap()
            .resolve(&mut ring, &[], &pass)
            .unwrap();
        assert_eq!(first.found, ids);
        eprintln!("Cold lookup with 1024 keys {:?}", start.elapsed());
        let next = std::time::Instant::now();
        for file in files {
            let result = KeyResolver::read(&file)
                .unwrap()
                .resolve(&mut ring, &ids, &pass)
                .unwrap();
            assert!(result.opened.is_some());
        }
        eprintln!("256 profile matches with 1024 keys {:?}", next.elapsed());
    }

    #[test]
    fn rejects_invalid_prefix_and_honors_cancel() {
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(MULTI).unwrap();
        file.write_all(&[0; 32]).unwrap();
        file.write_all(&[2, 255, 255, 255, 255]).unwrap();
        assert!(KeyResolver::read(&file).is_err());
        let mut ring = Ring::session().unwrap();
        let id = ring.generate("test", KeySize::K256).unwrap();
        let mut other = tempfile::tempfile().unwrap();
        FileKey::create(&mut ring, &[id])
            .unwrap()
            .write(&mut other, 0)
            .unwrap();
        assert!(matches!(
            KeyResolver::read(&other)
                .unwrap()
                .resolve(&mut ring, &[], &|_, _, _| Err(CANCEL)),
            Err(CANCEL)
        ));
    }
}
