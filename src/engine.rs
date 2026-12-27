use crate::{
    error::*,
    files,
    ipc::{self, Password, Request},
    keys::{self, Ring},
    profiles::{self, Attempts, Profile},
    storage::{self, Store},
    viewer,
};
use serde_json::{Value, json};
use std::{
    io::Read,
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

// Never let a filesystem name add a line or reorder a native confirmation.
// Keep the original PathBuf for file operations and escape only the projection.
pub(crate) fn display_name(path: &Path) -> String {
    display_text(&path.file_name().unwrap_or_default().to_string_lossy())
}
pub(crate) fn display_text(value: &str) -> String {
    value.chars().map(|c| {
        if c.is_control() || matches!(c, '\u{061c}' | '\u{200e}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
            '�'
        } else {
            c
        }
    }).collect()
}
pub(crate) struct Item {
    pub(crate) id: String,
    pub(crate) path: PathBuf,
    pub(crate) size: u64,
    pub(crate) encrypted: bool,
    status: String,
    detail: String,
    pub(crate) stamp: storage::Stamp,
}
impl Item {
    pub(crate) fn load(path: PathBuf, root: &Path) -> Result<Self> {
        check(!path.starts_with(root), INVALID)?;
        let f = storage::regular(&path)?;
        let meta = f.metadata()?;
        Ok(Self {
            id: hex::encode(random::<12>()?),
            path,
            size: meta.len(),
            encrypted: files::encrypted(&f),
            status: "pending".into(),
            detail: String::new(),
            stamp: storage::stamp(&meta),
        })
    }
}
struct Engine {
    profile: Option<Profile>,
    attempts: Attempts,
    store: Store,
    ring: Option<Ring>,
    key: String,
    items: Vec<Item>,
    cancel: Arc<AtomicBool>,
    out: UnixStream,
}
impl Engine {
    fn snapshot(&self, message: &str, error: bool) -> Value {
        // Whitelist the projection. In particular no path or sealed blob
        // belongs to the WebKit process.
        let ring = self.ring.as_ref().map(|r| {
            let keys = r
                .data
                .entries
                .iter()
                .map(|e| {
                    json!({
                        "name": display_text(&e.name), "id": e.id, "saved": e.saved, "bytes": e.bytes
                    })
                })
                .collect::<Vec<_>>();
            json!({"id": r.id, "name": display_text(&r.data.name),"desktop":r.is_desktop(), "keys": keys})
        });
        let files = self
            .items
            .iter()
            .map(|f| {
                json!({
                    "name": display_name(&f.path),
                    "id": f.id, "size": f.size, "encrypted": f.encrypted,
                    "status": f.status, "detail": f.detail
                })
            })
            .collect::<Vec<_>>();
        let rings = self.store.list(".kdb");
        let desktop = self.store.list(".kds");
        let profiles = self.store.list(profiles::EXT);
        let tpm = crate::device::tpm_status();
        let problem = rings.is_err() || desktop.is_err() || profiles.is_err();
        json!({
            "kind":"state", "ring":ring, "key":self.key, "files":files,
            "tpm":tpm=="ready", "tpmStatus":tpm, "desktopRings":desktop.unwrap_or_default(),
            "profiles":profiles.unwrap_or_default(), "profile":self.profile.as_ref().map(Profile::projection), "rings":rings.unwrap_or_default(),
            "error":error||problem, "message":if problem && !error {"Lecture des trousseaux ou des profils impossible."}else{message},
            "networkVerified":crate::isolation::sockets_blocked(),
            "localDescriptors":crate::isolation::local_descriptors(),
            "landlock":crate::isolation::landlock_abi(),
            "swap":crate::isolation::swap_disabled(), "workers":rayon::current_num_threads()
        })
    }
    fn lock(&mut self) {
        self.items.clear();
        self.ring = None;
        self.profile = None;
        self.key.clear();
    }
    fn ring(&mut self) -> Result<&mut Ring> {
        self.ring.as_mut().ok_or(LOCKED)
    }
    fn add(&mut self, paths: Vec<String>) -> Result<()> {
        check(
            paths.len() <= 256 && paths.len() + self.items.len() <= 256,
            LIMIT,
        )?;
        let mut batch = Vec::<Item>::new();
        for p in paths {
            let path = PathBuf::from(p);
            if self.items.iter().chain(&batch).any(|e| e.path == path) {
                continue;
            }
            batch.push(Item::load(path, &self.store.root)?);
        }
        self.items.extend(batch);
        Ok(())
    }
    fn run(&mut self, op: &str, id: &str, dest: Option<&Path>) -> Result<String> {
        let key = self.key.clone();
        let x = self.ring()?.cipher(&key)?;
        if let Some(dir) = dest {
            check(!dir.starts_with(&self.store.root), INVALID)?;
        }
        let decrypt = matches!(op, "preview" | "restore");
        let preview = op == "preview";
        let mut total = 0;
        let mut errors = 0;
        let mut stale_profile = false;
        for item in &mut self.items {
            if (preview && item.id != id)
                || item.encrypted != decrypt
                || (!preview && item.status == "done")
            {
                continue;
            }
            total += 1;
            let start = Instant::now();
            let cancel = &self.cancel;
            let socket = &self.out;
            let prev = std::cell::Cell::new(0u64);
            let progress_id = item.id.clone();
            let report = |phase: &str, done: u64, len: u64| {
                check(!cancel.load(Ordering::Acquire), CANCEL)?;
                let ms = start.elapsed().as_millis() as u64;
                if done == 0 || done >= len || ms >= prev.get() + 80 {
                    prev.set(ms);
                    let body = serde_json::to_vec(
                        &json!({"kind":"progress","id":progress_id,"phase":phase,"done":done,"total":len,"ms":ms}),
                    )?;
                    ipc::send(&mut socket.try_clone()?, &body)?;
                }
                Ok(())
            };
            let result = (|| -> Result<String> {
                let file = storage::regular(&item.path)?;
                check(storage::stamp(&file.metadata()?) == item.stamp, CHANGED)?;
                match op {
                    "preview" => {
                        viewer::present(&file, &x, &report, cancel)?;
                        Ok("Consultation terminée".into())
                    }
                    "restore" => {
                        files::restore_file(&file, &item.path, dest.ok_or(INVALID)?, &x, &report)?;
                        Ok("Copie restaurée".into())
                    }
                    "copy" | "replace" => {
                        let output = files::encrypt_file(&file, &item.path, dest, &x, &report)?;
                        if op == "replace" {
                            let mut fresh = Item::load(output, &self.store.root)?;
                            fresh.id = item.id.clone();
                            if let Some(profile) = self.profile.as_mut()
                                && profile.replaced(&item.path, &fresh).is_err()
                            {
                                stale_profile = true;
                            }
                            *item = fresh;
                        }
                        Ok("Chiffré et vérifié".into())
                    }
                    _ => Err(INVALID),
                }
            })();
            match result {
                Ok(message) => {
                    item.status = if preview || op == "replace" {
                        "pending"
                    } else {
                        "done"
                    }
                    .into();
                    item.detail = message;
                }
                Err(e) => {
                    item.status = "error".into();
                    item.detail = e.0.into();
                    errors += 1;
                    if e == CANCEL || preview {
                        return Err(e);
                    }
                }
            }
            ipc::send(
                &mut socket.try_clone()?,
                &serde_json::to_vec(
                    &json!({"kind":"item","id":item.id,"status":item.status,"detail":item.detail}),
                )?,
            )?;
        }
        check(
            total > 0,
            Error("Sélectionnez un fichier compatible avec ce mode."),
        )?;
        check(
            !stale_profile,
            Error(
                "Fichier chiffré. La bibliothèque n’a pas pu être actualisée. Reliez le fichier .gcypher.",
            ),
        )?;
        check(
            errors == 0,
            Error("Certaines opérations ont échoué. Vérifiez le détail de chaque fichier."),
        )?;
        Ok(if preview {
            "Consultation terminée".into()
        } else {
            format!("{total} fichier(s) traité(s) avec succès.")
        })
    }
    fn apply(&mut self, req: Request, pw: &[u8], second: &[u8]) -> Result<String> {
        let a = req.action;
        let op = a.op.as_str();
        check(op == "generate" || a.key_bytes.is_none(), INVALID)?;
        let id = &a.id;
        let path = req.paths.first().map(Path::new);
        Ok(match op {
            "init" => "".into(),
            "lock" => {
                self.lock();
                "Session verrouillée".into()
            }
            "profileNew" | "profileOpen" | "profileImport" => {
                check(
                    self.profile.is_none(),
                    Error("Verrouillez le profil actif avant d’en ouvrir un autre."),
                )?;
                let profile = match op {
                    "profileNew" => Profile::create(&self.store, &a.name, pw)?,
                    "profileImport" => {
                        Profile::restore(&self.store, path.ok_or(INVALID)?, pw, second)?
                    }
                    _ => {
                        self.attempts.check(id)?;
                        let result = Profile::open(&self.store, id, pw);
                        self.attempts.record(id, &result);
                        result.map_err(|e| {
                            if e == AUTH {
                                Error("Schéma incorrect ou profil endommagé.")
                            } else {
                                e
                            }
                        })?
                    }
                };
                self.profile = Some(profile);
                if op == "profileImport" {
                    "Profil restauré. Reliez les fichiers à leur emplacement actuel.".into()
                } else {
                    "Bibliothèque déverrouillée".into()
                }
            }
            "libraryAdd" | "libraryRelink" => {
                let profile = Profile::require(self.profile.as_mut(), &a.profile)?;
                profile.add_from_picker(id, req.paths, &self.store.root, op == "libraryRelink")?
            }
            "libraryPreview" => {
                let profile = Profile::require(self.profile.as_mut(), &a.profile)?;
                let item = profile
                    .recall(std::slice::from_ref(id), &self.store.root)?
                    .pop()
                    .ok_or(INVALID)?;
                check(item.encrypted, INVALID)?;
                let current = self.key.clone();
                let x = self.ring()?.cipher(&current)?;
                let file = storage::regular(&item.path)?;
                check(storage::stamp(&file.metadata()?) == item.stamp, CHANGED)?;
                let report = |phase: &str, done: u64, total: u64| {
                    check(!self.cancel.load(Ordering::Acquire), CANCEL)?;
                    ipc::send(
                        &mut self.out.try_clone()?,
                        &serde_json::to_vec(
                            &json!({"kind":"progress","id":id,"phase":phase,"done":done,"total":total,"ms":0}),
                        )?,
                    )
                };
                viewer::present(&file, &x, &report, &self.cancel)?;
                "Consultation terminée".into()
            }
            "libraryLoad" => {
                let profile = Profile::require(self.profile.as_mut(), &a.profile)?;
                let queue = profile.recall(&a.ids, &self.store.root)?;
                self.items = queue;
                "Sélection chargée dans Fichiers".into()
            }
            "profileBackup" => {
                let dest = path.ok_or(INVALID)?;
                check(!dest.starts_with(&self.store.root), INVALID)?;
                Profile::require(self.profile.as_mut(), &a.profile)?.backup(dest, pw)?;
                "Sauvegarde du profil vérifiée".into()
            }
            "profilePattern" | "profileRemove" => {
                let profile = Profile::require(self.profile.as_mut(), &a.profile)?;
                self.attempts.check(&a.profile)?;
                let result = Profile::open(&self.store, &a.profile, pw);
                self.attempts.record(&a.profile, &result);
                drop(result.map_err(|e| {
                    if e == AUTH {
                        Error("Schéma actuel incorrect.")
                    } else {
                        e
                    }
                })?);
                if op == "profileRemove" {
                    let cleaned = profile.remove()?;
                    self.items.clear();
                    self.profile = None;
                    if cleaned {
                        "Profil supprimé. Fichiers et trousseaux conservés.".into()
                    } else {
                        "Profil retiré. Son secret Linux peut encore être présent.".into()
                    }
                } else {
                    profile.change_pattern(second)?;
                    "Schéma modifié".into()
                }
            }
            "profileRename" | "groupNew" | "groupRename" | "groupRemove" | "librarySave"
            | "libraryMove" | "libraryForget" | "libraryLink" => Profile::require(
                self.profile.as_mut(),
                &a.profile,
            )?
            .edit(&a, &self.items, &self.store.root, path)?,
            "new" | "open" | "newDesktop" | "openDesktop" | "session" => {
                check(self.ring.is_none(), INVALID)?;
                match op {
                    "new" => self.store.check_ring_capacity(".kdb")?,
                    "newDesktop" => self.store.check_ring_capacity(".kds")?,
                    _ => {}
                }
                let r = match op {
                    "newDesktop" => Ring::desktop(&self.store.root, &a.name, pw)?,
                    "openDesktop" => Ring::open(&self.store.object(id, ".kds")?, id, pw)?,
                    "new" => Ring::new(&self.store.root, &a.name, pw)?,
                    "open" => Ring::open(&self.store.path(id)?, id, pw)?,
                    _ => Ring::session()?,
                };
                self.key = r
                    .data
                    .entries
                    .first()
                    .map(|k| k.id.clone())
                    .unwrap_or_default();
                self.ring = Some(r);
                "".into()
            }
            "generate" => {
                let bytes = keys::KeySize::try_from(a.key_bytes.unwrap_or(0)).map_err(Error)?;
                self.key = self.ring()?.generate(&a.name, bytes)?;
                "Clé créée".into()
            }
            "select" => {
                self.ring()?.entry(id)?;
                self.key = id.clone();
                "".into()
            }
            "rename" => {
                self.ring()?.edit(id, Some(&a.name))?;
                "Nom modifié".into()
            }
            "delete" => {
                check(!id.is_empty(), INVALID)?;
                self.ring()?.edit(id, None)?;
                if self.key == *id {
                    self.key = self
                        .ring()?
                        .data
                        .entries
                        .first()
                        .map(|e| e.id.clone())
                        .unwrap_or_default();
                }
                "Clé retirée".into()
            }
            "import" => {
                self.key = self.ring()?.import(path.ok_or(INVALID)?, pw)?;
                "Import vérifié".into()
            }
            "export" => {
                let p = path.ok_or(INVALID)?;
                check(!p.starts_with(&self.store.root), INVALID)?;
                self.ring()?.export(id, p, pw)?;
                "Sauvegarde chiffrée et vérifiée".into()
            }
            "add" => {
                self.add(req.paths)?;
                String::new()
            }
            "clear" => {
                self.items.clear();
                String::new()
            }
            "remove" => {
                self.items.retain(|e| e.id != *id);
                String::new()
            }
            "copy" | "restore" => self.run(op, id, Some(path.ok_or(INVALID)?))?,
            "replace" | "preview" => self.run(op, id, None)?,
            _ => return Err(INVALID),
        })
    }
}
pub fn start() -> Result<()> {
    let mut input = ipc::channel()?;
    let out = input.try_clone()?;
    let store = match crate::isolation::engine().and_then(|_| Store::init()) {
        Ok(s) => s,
        Err(e) => {
            ipc::send(
                &mut input,
                &serde_json::to_vec(&json!({"kind":"fatal","message":e.0}))?,
            )?;
            return Err(e);
        }
    };
    let flag = Arc::new(AtomicBool::new(false));
    let cancel = flag.clone();
    let (tx, rx) = std::sync::mpsc::sync_channel(2);
    std::thread::spawn(move || {
        while let Ok(raw) = ipc::read(&mut input) {
            if raw == b"cancel" {
                cancel.store(true, Ordering::Release);
                continue;
            }
            if raw == b"lock" {
                crate::device::cancel();
                cancel.store(true, Ordering::Release);
                if tx.send(None).is_err() {
                    break;
                }
                continue;
            }
            let Ok(req) = serde_json::from_slice::<Request>(&raw) else {
                break;
            };
            let Ok(mut secret) = Password::new() else {
                break;
            };
            if input.read_exact(secret.buffer()).is_err() {
                break;
            }
            if req.action.op == "lock" {
                cancel.store(true, Ordering::Release);
            }
            let extra = if req.action.two_secrets() {
                let Ok(mut extra) = Password::new() else {
                    break;
                };
                if input.read_exact(extra.buffer()).is_err() {
                    break;
                }
                Some(extra)
            } else {
                None
            };
            if tx.send(Some((req, secret, extra))).is_err() {
                break;
            }
        }
        crate::device::cancel();
        cancel.store(true, Ordering::Release);
    });
    let mut engine = Engine {
        store,
        profile: None,
        attempts: Attempts::default(),
        ring: None,
        key: String::new(),
        items: vec![],
        out,
        cancel: flag,
    };
    for command in rx {
        let acknowledge = command.is_none();
        let result = if let Some((req, mut pw, mut extra)) = command {
            engine.apply(
                req,
                pw.bytes(),
                extra.as_mut().map(Password::bytes).unwrap_or_default(),
            )
        } else {
            engine.lock();
            Ok("Session verrouillée".into())
        };
        let mut value = match &result {
            Ok(msg) => engine.snapshot(msg, false),
            Err(e) if *e == viewer::LOCK_REQUEST => {
                engine.lock();
                engine.snapshot("Session verrouillée", false)
            }
            Err(e) => engine.snapshot(e.0, *e != CANCEL),
        };
        if matches!(result, Err(viewer::ISOLATION_ERROR)) {
            value["viewerIsolationFailed"] = true.into();
        }
        if acknowledge {
            value["lockAck"] = true.into();
        }
        engine.cancel.store(false, Ordering::Release);
        ipc::send(&mut engine.out, &serde_json::to_vec(&value)?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn confirmations_use_one_line_per_name() {
        assert_eq!(display_text("clé/1\u{061c}\u{200e}\u{2029}"), "clé/1���");
        assert_eq!(
            display_name(Path::new("/data/été 旅行.txt")),
            "été 旅行.txt"
        );
        assert_eq!(
            display_name(Path::new("/data/a\n\u{202e}b\u{2028}.pdf")),
            "a��b�.pdf"
        );
    }
}
