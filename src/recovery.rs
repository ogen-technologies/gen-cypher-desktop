//! Write-ahead intentions live only in the authenticated local profile.
//! Recovery is always explicit. It never writes to either document.
use super::*;
use crate::{
    files::{Reader, Report},
    keys::KeySource,
    protection::KeyResolver,
};

#[derive(Clone, Serialize, Deserialize, PartialEq, Zeroize)]
#[serde(deny_unknown_fields)]
pub struct Pending {
    pub target: String,
    pub expected: Trace,
    pub replace: bool,
}
impl Pending {
    pub(super) fn status(&self, source: &Reference) -> &'static str {
        let intact = storage::regular(source.path())
            .and_then(|f| Ok(storage::stamp(&f.metadata()?)))
            .ok()
            == source.stamp;
        match (intact, Path::new(&self.target).try_exists()) {
            (true, Ok(false)) => "original",
            (true, Ok(true)) => "both",
            (false, Ok(true)) => "repair",
            _ => "unavailable",
        }
    }
}

pub enum Recovered {
    Original(Vec<String>),
    Verified(Trace),
}

pub struct Checker<'a> {
    pub ring: Option<&'a mut dyn KeySource>,
    pub report: &'a Report<'a>,
}
impl Checker<'_> {
    fn verify(&mut self, item: &Item, expected: &Trace) -> Result<()> {
        check(item.encrypted, RECONNECT)?;
        let ring = self.ring.as_deref_mut().ok_or(NOT_READY)?;
        let file = storage::regular(&item.path)?;
        let ids = expected.ids();
        check(ids.iter().all(|id| ring.entry(id).is_ok()), NOT_READY)?;
        let (key, trace) = KeyResolver::read(&file)?
            .open(ring, &ids)
            .map_err(|_| RECONNECT)?;
        check(trace == *expected, RECONNECT)?;
        Reader::new(&file, &key, self.report)?.decode("verify", |_, _| Ok(()), self.report)?;
        check(
            storage::stamp(&file.metadata()?) == item.stamp
                && storage::stamp(&storage::regular(&item.path)?.metadata()?) == item.stamp,
            CHANGED,
        )
    }
}
impl Reference {
    pub(super) fn relink(&mut self, item: &Item, checker: &mut Checker<'_>) -> Result<()> {
        let trace = if let Some(p) = &self.pending {
            // A moved output can repair a missing reference only if its full
            // authenticated identity matches the recorded intention.
            check(
                !self.path().try_exists()? && !Path::new(&p.target).try_exists()?,
                RECOVER,
            )?;
            Some(p.expected.clone())
        } else {
            self.trace.clone()
        };
        if let Some(expected) = &trace {
            checker.verify(item, expected)?;
        }
        self.bind(item)?;
        self.trace = trace;
        Ok(())
    }
}
impl Profile {
    pub fn journal(&mut self, planned: Vec<(String, Pending)>) -> Result<()> {
        if planned.is_empty() {
            return Ok(());
        }
        let mut next = self.data.clone();
        for (id, p) in planned {
            check(
                !next.files.iter().any(|f| {
                    f.location == p.target
                        || f.pending
                            .as_ref()
                            .is_some_and(|earlier| earlier.target == p.target)
                }),
                COLLISION,
            )?;
            let f = next.files.iter_mut().find(|f| f.id == id).ok_or(INVALID)?;
            check(f.pending.is_none(), RECOVER)?;
            f.pending = Some(p);
        }
        self.commit(next)
    }
    pub fn recover(
        &mut self,
        id: &str,
        root: &Path,
        checker: &mut Checker<'_>,
    ) -> Result<(String, Recovered)> {
        let mut next = self.data.clone();
        let index = next.files.iter().position(|f| f.id == id).ok_or(INVALID)?;
        let p = next.files[index].pending.take().ok_or(INVALID)?;
        let target = PathBuf::from(&p.target);
        if !target.try_exists()? {
            next.files[index].recall(root)?;
            self.commit(next)?;
            return Ok((id.into(), Recovered::Original(p.expected.ids())));
        }
        let mut item = Item::load(target, root)?;
        checker.verify(&item, &p.expected)?;
        item.trace = Some(p.expected.clone());
        // If both names survived, keep both references. Never resume deletion.
        let original_present = next.files[index].path().try_exists()?;
        let new_id = if let Some(linked) = next.files.iter_mut().find(|f| f.path() == item.path) {
            // A user may already have organized the copy before repairing.
            // Reuse it only after verification, preserving its own group.
            check(
                linked.pending.is_none() && linked.trace.as_ref().is_none_or(|t| t == &p.expected),
                RECONNECT,
            )?;
            linked.bind(&item)?;
            let linked_id = linked.id.clone();
            if !original_present {
                next.files.remove(index);
            }
            linked_id
        } else if !original_present {
            next.files[index].bind(&item)?;
            id.to_string()
        } else {
            let mut copy = next.files[index].clone();
            copy.id = hex::encode(random::<16>()?);
            copy.bind(&item)?;
            let result = copy.id.clone();
            next.files.push(copy);
            result
        };
        self.commit(next)?;
        Ok((new_id, Recovered::Verified(p.expected)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        files,
        keys::KeySize,
        protection::{FileKey, key_refs},
    };
    use gen_cypher::vault::Usage;
    use std::{cell::Cell, fs};

    fn test_profile(root: &Path, source: &Item) -> Profile {
        let mut vault = Vault::default();
        let env = Envelope {
            header: prefix(PROFILE).unwrap(),
            seal: vault.generate(Usage::SealingKey).unwrap(),
            outer: vault.generate(Usage::XgenK512).unwrap(),
        };
        let mut reference = Reference {
            id: "aa".repeat(16),
            group: String::new(),
            location: String::new(),
            stamp: None,
            trace: None,
            pending: None,
            encrypted: false,
            size: 0,
        };
        reference.bind(source).unwrap();
        let data = Catalog {
            name: "test".into(),
            files: vec![reference],
            groups: vec![],
        };
        let previous = Profile::encode(&env, &vault, &data).unwrap();
        let file = root.join("local.kpf");
        storage::atomic(&file, &previous, None).unwrap();
        Profile {
            id: "bb".repeat(16),
            file,
            previous,
            vault,
            env,
            data,
        }
    }
    fn pass(_: &str, _: u64, _: u64) -> Result<()> {
        Ok(())
    }
    #[test]
    fn reserved_copy_slot_survives_later_catalog_edits() {
        let _scope = crate::operation::test_scope();
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("store");
        fs::create_dir(&root).unwrap();
        let path = d.path().join("source");
        fs::write(&path, b"test").unwrap();
        let original = Item::load(path, &root).unwrap();
        let mut profile = test_profile(&root, &original);
        let id = profile.data.files[0].id.clone();
        let pending = Pending {
            expected: Trace {
                file: "ac".repeat(32),
                keys: vec![crate::protection::KeyRef {
                    id: "ca".repeat(16),
                    bytes: 32,
                }],
            },
            target: d.path().join("target").to_str().unwrap().into(),
            replace: false,
        };
        profile.journal(vec![(id, pending)]).unwrap();
        let extra = |i| Reference {
            id: format!("{i:032x}"),
            group: String::new(),
            location: format!("file-{i}"),
            encrypted: false,
            stamp: None,
            size: 0,
            pending: None,
            trace: None,
        };
        let mut next = profile.data.clone();
        next.files.extend((1..MAX_FILES - 1).map(extra));
        profile.commit(next).unwrap();
        let mut full = profile.data.clone();
        full.files.push(extra(MAX_FILES));
        assert_eq!(profile.commit(full), Err(FULL_PROFILE));
        assert_eq!(profile.data.files.len(), MAX_FILES - 1);
        assert!(profile.data.files[0].pending.is_some());
        assert_eq!(fs::read(&profile.file).unwrap(), profile.previous);
    }
    #[test]
    fn interruption_journal_and_explicit_recovery() {
        let _scope = crate::operation::test_scope();
        for (stop, organized) in [(1, false), (2, false), (3, false), (2, true), (3, true)] {
            let d = tempfile::Builder::new()
                .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700))
                .tempdir()
                .unwrap();
            let root = d.path().join("store");
            fs::create_dir(&root).unwrap();
            let input = d.path().join("secret.txt");
            let output = d.path().join("secret.txt.gcypher");
            fs::write(&input, b"unchanged").unwrap();
            let original = Item::load(input.clone(), &root).unwrap();
            let mut profile = test_profile(&root, &original);
            let id = profile.data.files[0].id.clone();
            let mut ring = crate::keys::Ring::session().unwrap();
            let ids = vec![ring.generate("test", KeySize::K256).unwrap()];
            let mut key = FileKey::create(&mut ring, &ids).unwrap();
            let nonce = random::<32>().unwrap();
            key.planned_id = Some(nonce);
            let expected = Trace {
                file: hex::encode(nonce),
                keys: key_refs(&ring, &ids).unwrap(),
            };
            profile
                .journal(vec![(
                    id.clone(),
                    Pending {
                        target: output.to_str().unwrap().into(),
                        expected: expected.clone(),
                        replace: true,
                    },
                )])
                .unwrap();
            let calls = Cell::new(0);
            let result = files::encrypt_file(
                &storage::regular(&input).unwrap(),
                &input,
                None,
                &key,
                &|stage, _, _| {
                    if stage == "commit" {
                        calls.set(calls.get() + 1);
                    }
                    if stop < 3 && calls.get() == stop {
                        return Err(CANCEL);
                    }
                    Ok(())
                },
            );
            assert_eq!(input.exists(), stop != 3);
            assert_eq!(output.exists(), stop != 1);
            if stop == 3 {
                assert!(result.is_ok());
                let mut copy = Item::load(output.clone(), &root).unwrap();
                copy.trace = Some(expected.clone());
                // Simulate a competing catalog write after publication.
                fs::write(&profile.file, b"foreign revision").unwrap();
                assert!(profile.replaced(&input, &copy).is_err());
                fs::write(&profile.file, &profile.previous).unwrap();
            } else {
                assert!(matches!(result, Err(CANCEL)));
            }
            let bytes = storage::private_catalog(&profile.file, MAX_INPUT).unwrap();
            assert!(!bytes.windows(10).any(|p| p == b"secret.txt"));
            profile.data = profile
                .env
                .read_json(&profile.vault, &bytes[profile.env.header.len()..])
                .unwrap();
            let status = profile.projection()["files"][0]["recovery"]["state"].clone();
            assert_eq!(status, ["original", "both", "repair"][stop - 1]);
            let mut checker = Checker {
                ring: Some(&mut ring),
                report: &pass,
            };
            if stop == 2 {
                let bytes = fs::read(&output).unwrap();
                let mut damaged = bytes.clone();
                *damaged.last_mut().unwrap() ^= 1;
                fs::write(&output, damaged).unwrap();
                assert!(profile.recover(&id, &root, &mut checker).is_err());
                assert!(profile.data.files[0].pending.is_some());
                fs::write(&output, bytes).unwrap();
            }
            let mut organized_id = None;
            let group = "dd".repeat(16);
            if organized {
                let mut next = profile.data.clone();
                next.groups.push(Group {
                    id: group.clone(),
                    name: "Autre".into(),
                });
                profile.commit(next).unwrap();
                profile
                    .add_from_picker(
                        &group,
                        vec![output.to_str().unwrap().into()],
                        &root,
                        false,
                        &mut checker,
                    )
                    .unwrap();
                organized_id = Some(profile.data.files[1].id.clone());
            }
            let (recovered_id, trace) = profile.recover(&id, &root, &mut checker).unwrap();
            if let Some(existing) = organized_id {
                assert_eq!(existing, recovered_id);
                let linked = profile
                    .data
                    .files
                    .iter()
                    .find(|f| f.id == existing)
                    .unwrap();
                assert_eq!(linked.group, group);
                assert!(linked.trace.as_ref() == Some(&expected));
            }
            assert_eq!(matches!(trace, Recovered::Verified(_)), stop != 1);
            assert!(profile.data.files.iter().all(|f| f.pending.is_none()));
            assert_eq!(profile.data.files.len(), if stop == 2 { 2 } else { 1 });
            assert_eq!(input.exists(), stop != 3);
        }
    }
}
