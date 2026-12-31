//! A profile grants access to organization metadata only. An imported backup
//! cannot confer authority to read a local path. GTK must authorize it again.
use crate::{
    commands::Fields,
    engine::{Item, display_name, display_text},
    envelope::{
        BACKUP, DEVICE, Envelope, HEADER_ID, LEGACY_BACKUP, MAX_INPUT, PROFILE, derive, prefix,
        split,
    },
    error::*,
    keys::label,
    protection::Trace,
    storage::{self, Stamp, Store},
};
use gen_cypher::vault::Vault;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use zeroize::{Zeroize, ZeroizeOnDrop};

const CLOSED: Error = Error("Ouvrez d’abord le profil dans l’Atelier.");
#[path = "recovery.rs"]
mod recovery;
#[path = "profile_removal.rs"]
mod removal;
pub use recovery::{Checker, Pending, Recovered};
pub use removal::RemovalPlan;
const MAX_FILES: usize = 512;
const MAX_GROUPS: usize = 64;
pub const EXT: &str = ".kpf";
pub fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|c| c.is_ascii_hexdigit())
}

#[derive(Clone, Serialize, Deserialize, PartialEq, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
struct Group {
    id: String,
    name: String,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
struct Reference {
    id: String,
    group: String,
    // Absolute only for locally authorized references. A portable entry
    // contains a basename and no file identity.
    location: String,
    #[zeroize(skip)]
    stamp: Option<Stamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trace: Option<Trace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pending: Option<Pending>,
    encrypted: bool,
    size: u64,
}

impl Reference {
    fn path(&self) -> &Path {
        Path::new(&self.location)
    }
    fn bind(&mut self, item: &Item) -> Result<()> {
        let path = item.path.to_str().ok_or(INVALID)?;
        self.location.zeroize();
        self.location.push_str(path);
        self.stamp = Some(item.stamp);
        self.size = item.size;
        self.pending = None;
        self.trace = item.trace.clone();
        self.encrypted = item.encrypted;
        Ok(())
    }
    fn detach(&mut self) -> Result<()> {
        // Preserve the actual basename. Sanitize only when projecting into the UI.
        self.pending = None;
        let name = self
            .path()
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or(INVALID)?
            .to_owned();
        self.location.zeroize();
        self.location = name;
        self.stamp = None;
        Ok(())
    }
    fn recall(&self, root: &Path) -> Result<Item> {
        let stamp = self.stamp.ok_or(MISSING)?;
        let mut item = Item::load(self.path().to_owned(), root).map_err(|_| MISSING)?;
        check(
            item.stamp == stamp && item.encrypted == self.encrypted,
            MISSING,
        )?;
        item.id = self.id.clone();
        item.trace = self.trace.clone();
        Ok(item)
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
struct Catalog {
    name: String,
    groups: Vec<Group>,
    files: Vec<Reference>,
}
impl Catalog {
    // Every unfinished copy can still need a second reference. Later imports
    // and edits must not consume this space while recovery is outstanding.
    fn check_capacity(&self) -> Result<()> {
        let copies = self
            .files
            .iter()
            .filter(|f| f.pending.as_ref().is_some_and(|p| !p.replace))
            .count();
        check(self.files.len() + copies <= MAX_FILES, FULL_PROFILE)?;
        if copies > 0 {
            let encoded = zeroize::Zeroizing::new(serde_json::to_vec(self)?);
            check(encoded.len() + copies * 384 <= 1024 * 1024, FULL_PROFILE)?;
        }
        Ok(())
    }
    fn validate(&self) -> Result<()> {
        label(&self.name)?;
        check(
            self.files.len() <= MAX_FILES && self.groups.len() <= MAX_GROUPS,
            LIMIT,
        )?;
        let mut ids = HashSet::new();
        let mut names = HashSet::new();
        for group in &self.groups {
            check(valid_id(&group.id) && ids.insert(&group.id), INVALID)?;
            check(
                names.insert(label(&group.name)?.to_lowercase()),
                Error("Ce nom de groupe existe déjà."),
            )?;
        }
        let mut paths = HashSet::new();
        for file in &self.files {
            check(valid_id(&file.id) && ids.insert(&file.id), INVALID)?;
            self.group(&file.group)?;
            if let Some(trace) = &file.trace {
                check(file.encrypted && trace.valid(), INVALID)?;
            }
            if let Some(p) = &file.pending {
                check(
                    !file.encrypted
                        && file.stamp.is_some()
                        && p.expected.valid()
                        && p.target.len() <= 4096
                        && Path::new(&p.target).is_absolute()
                        && p.target != file.location,
                    INVALID,
                )?;
            }
            let path = file.path();
            check(
                !file.location.contains('\0')
                    && file.location.len() <= 4096
                    && path.file_name().is_some(),
                INVALID,
            )?;
            if file.stamp.is_some() {
                check(
                    path.is_absolute() && paths.insert(path),
                    Error("Ce fichier est déjà lié au profil."),
                )?;
            } else {
                check(path.file_name() == Some(path.as_os_str()), INVALID)?;
            }
        }
        Ok(())
    }
    fn group(&self, id: &str) -> Result<()> {
        check(
            id.is_empty() || self.groups.iter().any(|g| g.id == id),
            INVALID,
        )
    }
    fn selected(&self, ids: &[String]) -> Result<Vec<usize>> {
        check(!ids.is_empty() && ids.len() <= MAX_FILES, INVALID)?;
        let indices = self
            .files
            .iter()
            .enumerate()
            .filter_map(|(i, f)| ids.contains(&f.id).then_some(i))
            .collect::<Vec<_>>();
        check(indices.len() == ids.len(), INVALID)?;
        Ok(indices)
    }
    fn save(&mut self, items: &[Item], a: &Fields, root: &Path) -> Result<()> {
        check(!a.ids.is_empty() && a.ids.len() <= MAX_FILES, INVALID)?;
        let group = if a.name.is_empty() {
            self.group(&a.id)?;
            a.id.clone()
        } else {
            check(a.id.is_empty(), INVALID)?;
            let id = hex::encode(random::<16>()?);
            self.groups.push(Group {
                id: id.clone(),
                name: label(&a.name)?,
            });
            id
        };
        // A drop can include queued items and existing catalog references.
        // Resolve every ID exactly once before committing the cloned catalog.
        let mut requested = a.ids.iter().map(String::as_str).collect::<HashSet<_>>();
        check(requested.len() == a.ids.len(), INVALID)?;
        for reference in &mut self.files {
            if requested.remove(reference.id.as_str()) {
                reference.group.clone_from(&group);
            }
        }
        let chosen = items
            .iter()
            .filter(|item| requested.remove(item.id.as_str()))
            .collect::<Vec<_>>();
        check(requested.is_empty() && chosen.len() <= 256, INVALID)?;
        for item in chosen {
            let current = Item::load(item.path.clone(), root)?;
            check(current.stamp == item.stamp, CHANGED)?;
            let target = self.files.iter().position(|f| f.path() == item.path);
            let mut reference = Reference {
                id: hex::encode(random::<16>()?),
                group: group.clone(),
                location: String::new(),
                stamp: None,
                trace: None,
                pending: None,
                encrypted: false,
                size: 0,
            };
            reference.bind(item)?;
            if let Some(i) = target {
                let previous = &self.files[i];
                check(previous.pending.is_none(), RECOVER)?;
                check(previous.stamp == Some(item.stamp), MISSING)?;
                if let Some(trace) = &previous.trace {
                    reference.trace = Some(trace.clone());
                }
                reference.id = previous.id.clone();
                self.files[i] = reference;
            } else {
                self.files.push(reference);
            }
        }
        Ok(())
    }
    fn edit(
        &mut self,
        a: &Fields,
        queue: &[Item],
        root: &Path,
        chosen: Option<&Path>,
        checker: &mut Checker<'_>,
    ) -> Result<&'static str> {
        Ok(match a.op.as_str() {
            "profileRename" => {
                self.name = label(&a.name)?;
                "Profil renommé"
            }
            "groupNew" => {
                self.groups.push(Group {
                    id: hex::encode(random::<16>()?),
                    name: label(&a.name)?,
                });
                "Groupe créé"
            }
            "groupRename" => {
                self.groups
                    .iter_mut()
                    .find(|g| g.id == a.id)
                    .ok_or(INVALID)?
                    .name = label(&a.name)?;
                "Groupe renommé"
            }
            "groupRemove" => {
                check(!a.id.is_empty(), INVALID)?;
                self.group(&a.id)?;
                self.groups.retain(|g| g.id != a.id);
                for file in &mut self.files {
                    if file.group == a.id {
                        file.group.clear();
                    }
                }
                "Groupe retiré. Ses fichiers restent dans le profil."
            }
            "librarySave" => {
                self.save(queue, a, root)?;
                "Sélection enregistrée dans le profil"
            }
            "libraryMove" => {
                self.group(&a.id)?;
                for index in self.selected(&a.ids)? {
                    self.files[index].group = a.id.clone();
                }
                "Classement enregistré"
            }
            "libraryForget" => {
                self.selected(&a.ids)?;
                self.files.retain(|f| !a.ids.contains(&f.id));
                "Références retirées. Les fichiers restent sur le disque."
            }
            "libraryLink" => {
                let file = self
                    .files
                    .iter_mut()
                    .find(|f| f.id == a.id)
                    .ok_or(INVALID)?;
                let item = Item::load(chosen.ok_or(INVALID)?.to_owned(), root)?;
                file.relink(&item, checker)?;
                "Fichier relié"
            }
            _ => return Err(INVALID),
        })
    }
}

/// Keep attempts separate by profile. This is a local UI delay, not a limit
/// against offline guesses by someone who controls the session.
#[derive(Default)]
pub struct Attempts(HashMap<String, (u32, Instant)>);
impl Attempts {
    pub(super) fn forget(&mut self, id: &str) {
        self.0.remove(id);
    }
    pub fn check(&self, id: &str) -> Result<()> {
        check(
            !self
                .0
                .get(id)
                .is_some_and(|(_, until)| Instant::now() < *until),
            Error("Trop d’essais. Patientez avant de refaire votre schéma (60 s maximum)."),
        )
    }
    pub fn record(&mut self, id: &str, result: &Result<Profile>) {
        if result.is_ok() {
            self.0.remove(id);
        } else if matches!(result,Err(e) if *e==AUTH) {
            let (n, deadline) = self.0.entry(id.to_owned()).or_insert((0, Instant::now()));
            *n = (*n + 1).min(8);
            if *n >= 3 {
                *deadline = Instant::now() + Duration::from_secs((2u64 << (*n - 3)).min(60));
            }
        }
    }
}

pub struct Profile {
    pub id: String,
    file: PathBuf,
    previous: Vec<u8>,
    vault: Vault,
    env: Envelope,
    data: Catalog,
}
impl Profile {
    pub(crate) fn session_cipher(&self) -> Result<gen_cypher::GenCypher> {
        Ok(self.vault.xgen(self.env.outer, Default::default())?)
    }
    pub(crate) fn encrypted_catalog(&self) -> &[u8] {
        &self.previous
    }
    pub fn projection(&self) -> Value {
        let files = self
            .data
            .files
            .iter()
            .map(|f| {
                json!({
                    "id":f.id,"name":display_name(f.path()),"group":f.group,"size":f.size,
                    "encrypted":f.encrypted,"linked":f.stamp.is_some(),
                    "copyable":f.pending.is_none() && f.stamp.is_some() && crate::viewer::clipboard::format(f.path(),f.encrypted).is_some(),
                    "recorded": f.trace.as_ref().map(|t| &t.keys),
                    "recovery":f.pending.as_ref().map(|p|json!({"state":p.status(f),"name":display_name(Path::new(&p.target)), "keys": p.expected.keys}))
                })
            })
            .collect::<Vec<_>>();
        let groups = self
            .data
            .groups
            .iter()
            .map(|g| json!({"id":g.id, "name": display_text(&g.name)}))
            .collect::<Vec<_>>();
        json!({"id":self.id,"name":display_text(&self.data.name),"groups":groups,"files":files})
    }
    pub fn create(store: &Store, name: &str, pattern: &[u8]) -> Result<Self> {
        Self::enroll(
            store,
            Catalog {
                name: label(name)?,
                groups: Vec::new(),
                files: Vec::new(),
            },
            pattern,
        )
    }
    fn enroll(store: &Store, data: Catalog, pattern: &[u8]) -> Result<Self> {
        data.validate()?;
        check(store.list(EXT)?.len() < 128, LIMIT)?;
        let mut vault = Vault::default();
        let env = derive(&mut vault, prefix(PROFILE)?, pattern, DEVICE, true)?;
        let id = hex::encode(&env.header[HEADER_ID]);
        let file = store.object(&id, EXT)?;
        let previous = Self::encode(&env, &vault, &data)?;
        storage::atomic(&file, &previous, None)?;
        Ok(Self {
            id,
            file,
            previous,
            vault,
            env,
            data,
        })
    }
    pub fn open(store: &Store, id: &str, pattern: &[u8]) -> Result<Self> {
        let file = store.object(id, EXT)?;
        let previous = storage::private_catalog(&file, MAX_INPUT)?;
        let (header, body) = split(&previous, &[PROFILE])?;
        check(id == hex::encode(&header[HEADER_ID]), INVALID)?;
        let mut vault = Vault::default();
        let env = derive(&mut vault, header.to_vec(), pattern, DEVICE, false)?;
        let data: Catalog = env.read_json(&vault, body)?;
        data.validate()?;
        Ok(Self {
            id: id.into(),
            file,
            previous,
            vault,
            env,
            data,
        })
    }
    fn encode(env: &Envelope, vault: &Vault, data: &Catalog) -> Result<Vec<u8>> {
        let bytes = env.encode(vault, data)?;
        check(
            env.read_json::<Catalog>(vault, &bytes[env.header.len()..])? == *data,
            AUTH,
        )?;
        Ok(bytes)
    }
    fn commit(&mut self, next: Catalog) -> Result<()> {
        next.check_capacity()?;
        next.validate()?;
        let bytes = Self::encode(&self.env, &self.vault, &next)?;
        storage::atomic(&self.file, &bytes, Some(&self.previous))?;
        self.previous = bytes;
        self.data = next;
        Ok(())
    }
    pub fn edit(
        &mut self,
        a: &Fields,
        items: &[Item],
        root: &Path,
        chosen: Option<&Path>,
        checker: &mut Checker<'_>,
    ) -> Result<String> {
        let mut next = self.data.clone();
        let message = next.edit(a, items, root, chosen, checker)?;
        self.commit(next)?;
        Ok(message.into())
    }
    pub fn recall(&self, ids: &[String], root: &Path) -> Result<Vec<Item>> {
        check(ids.len() <= 256, LIMIT)?;
        self.data
            .selected(ids)?
            .into_iter()
            .map(|i| self.data.files[i].recall(root))
            .collect()
    }
    pub fn contains(&self, id: &str) -> bool {
        self.data.files.iter().any(|f| f.id == id)
    }
    pub fn pending(&self, id: &str) -> bool {
        self.data
            .files
            .iter()
            .any(|f| f.id == id && f.pending.is_some())
    }
    pub fn pending_target(&self, path: &Path) -> bool {
        self.data.files.iter().any(|f| {
            f.pending
                .as_ref()
                .is_some_and(|p| Path::new(&p.target) == path)
        })
    }
    pub fn reference(&self, path: &Path) -> Option<&str> {
        self.data
            .files
            .iter()
            .find(|f| f.stamp.is_some() && f.path() == path)
            .map(|f| f.id.as_str())
    }
    pub fn remember(&mut self, matches: &[(String, Trace)]) -> Result<()> {
        let mut next = self.data.clone();
        for (id, trace) in matches {
            let file = next.files.iter_mut().find(|f| &f.id == id).ok_or(INVALID)?;
            check(file.encrypted && file.stamp.is_some(), INVALID)?;
            check(
                file.trace.as_ref().is_none_or(|known| known == trace),
                RECONNECT,
            )?;
            file.trace = Some(trace.clone());
        }
        if next != self.data {
            self.commit(next)?;
        }
        Ok(())
    }
    pub fn copied(&mut self, old: &Path, item: &Item) -> Result<String> {
        let mut next = self.data.clone();
        let mut reference = next
            .files
            .iter()
            .find(|f| f.path() == old)
            .cloned()
            .ok_or(INVALID)?;
        reference.id = hex::encode(random::<16>()?);
        reference.bind(item)?;
        let id = reference.id.clone();
        next.files
            .iter_mut()
            .find(|f| f.path() == old)
            .ok_or(INVALID)?
            .pending = None;
        next.files.push(reference);
        self.commit(next)?;
        Ok(id)
    }
    pub fn replaced(&mut self, old: &Path, item: &Item) -> Result<()> {
        if !self.data.files.iter().any(|f| f.path() == old) {
            return Ok(());
        }
        let mut next = self.data.clone();
        check(!next.files.iter().any(|f| f.path() == item.path), COLLISION)?;
        let reference = next
            .files
            .iter_mut()
            .find(|f| f.path() == old)
            .ok_or(INVALID)?;
        reference.bind(item)?;
        self.commit(next)
    }
    pub fn backup(&self, path: &Path, pattern: &[u8]) -> Result<()> {
        let mut portable = self.data.clone();
        for f in &mut portable.files {
            f.detach()?;
        }
        let mut vault = Vault::default();
        let env = derive(&mut vault, prefix(BACKUP)?, pattern, DEVICE, false)?;
        let encoded = Self::encode(&env, &vault, &portable)?;
        storage::atomic(path, &encoded, None)?;
        let read = storage::small(path, MAX_INPUT)?;
        check(
            read == encoded && Self::decode_backup(&read, pattern)? == portable,
            CHANGED,
        )
    }
    fn decode_backup(bytes: &[u8], pw: &[u8]) -> Result<Catalog> {
        // Never retry with another credential type. The header participates
        // in key derivation and is authenticated before using the catalog.
        let (header, body) = split(bytes, &[BACKUP, LEGACY_BACKUP])?;
        let mut v = Vault::default();
        let env = derive(&mut v, header.to_vec(), pw, DEVICE, false)?;
        let data: Catalog = env.read_json(&v, body).map_err(|e| {
            if e == AUTH && header.starts_with(BACKUP) {
                BACKUP_PATTERN_AUTH
            } else {
                e
            }
        })?;
        data.validate()?;
        check(data.files.iter().all(|f| f.stamp.is_none()), INVALID)?;
        Ok(data)
    }
    pub fn restore(store: &Store, path: &Path, pw: &[u8], pattern: &[u8]) -> Result<Self> {
        let bytes = storage::small(path, MAX_INPUT)?;
        Self::enroll(store, Self::decode_backup(&bytes, pw)?, pattern)
    }
    pub fn remove(&self) -> Result<bool> {
        let dir = storage::Directory::new(self.file.parent().ok_or(INVALID)?)?;
        check(
            storage::private_catalog(&self.file, MAX_INPUT)? == self.previous,
            CHANGED,
        )?;
        let path = dir.target(&self.file)?;
        crate::operation::checkpoint()?;
        std::fs::remove_file(path)?;
        // Never retire a factor until file removal has been durably acknowledged.
        Ok(dir.sync().is_ok() && crate::device::remove_profile_factor(&self.id))
    }
    pub fn add_from_picker(
        &mut self,
        group: &str,
        paths: Vec<String>,
        root: &Path,
        relink: bool,
        checker: &mut Checker<'_>,
    ) -> Result<String> {
        check(!paths.is_empty() && paths.len() <= 256, LIMIT)?;
        let items = paths
            .into_iter()
            .map(|path| Item::load(path.into(), root))
            .collect::<Result<Vec<_>>>()?;
        let mut next = self.data.clone();
        if relink {
            for item in &items {
                let name = item
                    .path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .ok_or(INVALID)?;
                let mut matches = next
                    .files
                    .iter_mut()
                    .filter(|f| f.stamp.is_none() && f.location == name);
                let target = matches.next().ok_or(Error(
                    "Aucun nom correspondant. Reliez les fichiers renommés un par un.",
                ))?;
                check(
                    matches.next().is_none(),
                    Error("Plusieurs noms identiques. Reliez ces fichiers un par un."),
                )?;
                check(
                    target.size == item.size && target.encrypted == item.encrypted,
                    Error(
                        "Taille ou état de chiffrement différent. Vérifiez le fichier et utilisez « Relier » individuellement.",
                    ),
                )?;
                target.relink(item, checker)?;
            }
        } else {
            next.save(
                &items,
                &Fields {
                    id: group.into(),
                    ids: items.iter().map(|i| i.id.clone()).collect(),
                    ..Default::default()
                },
                root,
            )?;
        }
        self.commit(next)?;
        Ok(if relink {
            "Fichiers reliés"
        } else {
            "Profil enregistré"
        }
        .into())
    }
    pub fn change_pattern(&mut self, pattern: &[u8]) -> Result<()> {
        let mut vault = Vault::default();
        let mut header = prefix(PROFILE)?;
        header[HEADER_ID].copy_from_slice(&self.env.header[HEADER_ID]);
        let env = derive(&mut vault, header, pattern, DEVICE, false)?;
        let bytes = Self::encode(&env, &vault, &self.data)?;
        storage::atomic(&self.file, &bytes, Some(&self.previous))?;
        self.vault = vault;
        self.env = env;
        self.previous = bytes;
        Ok(())
    }
    pub fn require<'a>(active: Option<&'a mut Self>, id: &str) -> Result<&'a mut Self> {
        active.filter(|profile| profile.id == id).ok_or(CLOSED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authentication_delay_applies_only_to_the_challenged_profile() {
        let mut attempts = Attempts::default();
        for _ in 0..3 {
            attempts.record("first", &Err(INVALID));
            assert!(attempts.check("first").is_ok());
            attempts.record("first", &Err(AUTH));
        }
        assert!(attempts.check("first").is_err());
        assert!(attempts.check("second").is_ok());
    }

    #[test]
    fn portable_profiles_preserve_legacy_passwords_and_require_a_valid_pattern_for_v2() {
        let _scope = crate::operation::test_scope();
        // Exercise both imports even when a historical binary isn't installed.
        let catalog = Catalog {
            name: "Library".into(),
            groups: vec![],
            files: vec![],
        };
        let password = b"legacy-test-password";
        let pattern = &[4, 8, 1, 3, 5, 6, 9, 15];
        for (tag, credential, wrong_type) in [
            (LEGACY_BACKUP, password.as_slice(), pattern.as_slice()),
            (BACKUP, pattern, password),
        ] {
            let mut vault = Vault::default();
            let env = derive(&mut vault, prefix(tag).unwrap(), credential, DEVICE, false).unwrap();
            let encrypted = Profile::encode(&env, &vault, &catalog).unwrap();
            assert!(Profile::decode_backup(&encrypted, wrong_type).is_err());
            assert!(Profile::decode_backup(&encrypted, credential).unwrap() == catalog);
        }
    }

    #[test]
    fn unbound_references_cannot_be_paths_or_authorize_access() {
        let mut data = Catalog {
            name: "Travel".into(),
            groups: vec![],
            files: vec![Reference {
                id: "5a".repeat(16),
                group: String::new(),
                location: "/mnt/photo.png".into(),
                stamp: None,
                trace: None,
                pending: None,
                encrypted: false,
                size: 12,
            }],
        };
        assert!(data.validate().is_err());
        data.files[0].detach().unwrap();
        assert_eq!(data.files[0].location, "photo.png");
        assert!(data.validate().is_ok());
        assert!(matches!(data.files[0].recall(Path::new("/")), Err(MISSING)));
        data.files[0].location = "../photo.png".into();
        assert!(data.validate().is_err());
    }
}
