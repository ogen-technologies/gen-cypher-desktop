use crate::{
    commands::Request,
    error::*,
    files,
    ipc::{self, Password},
    keys::{self, Ring},
    profiles::{self, Attempts, Profile},
    storage::{self, Store},
    viewer,
};
use serde_json::{Value, json};
#[path = "workshop.rs"]
mod workshop;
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
use workshop::Workspace;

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
#[derive(Clone)]
pub(crate) struct Item {
    pub(crate) trace: Option<crate::protection::Trace>,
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
            trace: None,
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
type Inventory = (
    Instant,
    Vec<String>,
    Vec<String>,
    Vec<String>,
    &'static str,
    bool,
);
struct Engine {
    profile: Option<Profile>,
    attempts: Attempts,
    store: Store,
    ring: Option<Ring>,
    key: String,
    work: Workspace,
    test_result: Option<crate::backups::TestResult>,
    devices: Option<Inventory>,
    items: Vec<Item>,
    operation: Arc<Operation>,
    out: UnixStream,
}
impl Engine {
    fn snapshot(&mut self, message: &str, error: bool) -> Value {
        // Whitelist the projection. In particular no path or sealed blob
        // belongs to the WebKit process.
        let ring = self.ring.as_ref().map(|r| {
            let covered=r.proofs.covered();
            let keys = r
                .data
                .entries
                .iter()
                .map(|e| {
                    json!({
                        "name": display_text(&e.name), "id": e.id, "saved": e.saved, "covered":covered.contains(e.id.as_str()), "bytes": e.bytes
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
        let (.., rings, desktop, profiles, tpm, problem) = self.devices.get_or_insert_with(|| {
            let rings = self.store.list(".kdb");
            let desktop = self.store.list(".kds");
            let profiles = self.store.list(profiles::EXT);
            let problem = rings.is_err() || desktop.is_err() || profiles.is_err();
            (
                Instant::now(),
                rings.unwrap_or_default(),
                desktop.unwrap_or_default(),
                profiles.unwrap_or_default(),
                crate::device::tpm_status(),
                problem,
            )
        });
        let (tpm, problem) = (*tpm, *problem);
        json!({
            "kind":"state", "backupTest": self.test_result, "ring":ring, "work":self.work, "batch":self.work.plan, "key":self.key, "files":files,
            "idleSeconds":crate::abi::IDLE_SECONDS,"tpm":tpm=="ready", "tpmStatus":tpm, "desktopRings":desktop,
            "profiles":profiles, "profile":self.profile.as_ref().map(Profile::projection), "rings":rings,
            "error":error||problem, "message":if problem && !error {"Lecture des trousseaux ou des profils impossible."}else{message},
            "networkVerified":crate::isolation::sockets_blocked(),
            "localDescriptors":crate::isolation::local_descriptors(),
            "landlock":crate::isolation::landlock_abi(),
            "swap":crate::isolation::swap_disabled(), "workers":rayon::current_num_threads()
        })
    }
    fn lock(&mut self) {
        self.items.clear();
        self.profile = None;
        self.close_ring();
    }
    fn ring(&mut self) -> Result<&mut Ring> {
        self.ring.as_mut().ok_or(LOCKED)
    }
    fn add(&mut self, paths: Vec<String>) -> Result<()> {
        check(paths.len() <= 256, LIMIT)?;
        let mut batch = Vec::<Item>::new();
        let mut added = Vec::new();
        for p in paths {
            let path = PathBuf::from(p);
            let id = if let Some(item) = self.items.iter().chain(&batch).find(|e| e.path == path) {
                item.id.clone()
            } else if let Some(id) = self.profile.as_ref().and_then(|p| p.reference(&path)) {
                id.to_owned()
            } else {
                check(batch.len() + self.items.len() < 256, LIMIT)?;
                let item = Item::load(path, &self.store.root)?;
                let id = item.id.clone();
                batch.push(item);
                id
            };
            if !added.contains(&id) {
                added.push(id);
            }
        }
        self.work.added = added;
        self.items.extend(batch);
        Ok(())
    }
    fn apply(&mut self, req: Request, pw: &[u8], second: &[u8]) -> Result<String> {
        let a = req.action.fields();
        a.validate()?;
        a.validate_paths(&req.paths)?;
        let op = a.op.as_str();
        if matches!(
            op,
            "init" | "new" | "newDesktop" | "profileNew" | "profileRemove" | "profileImport"
        ) || self
            .devices
            .as_ref()
            .is_some_and(|d| d.0.elapsed().as_secs() >= 3)
        {
            self.devices = None;
        }
        self.test_result = None;
        self.work.added.clear();
        self.work.saved_ids.clear();
        if op != "executeBatch" {
            self.work.plan = None;
        }
        check(
            a.key_ids.is_empty() || matches!(op, "assignKeys" | "exportSet"),
            INVALID,
        )?;
        if matches!(
            op,
            "assignKeys" | "resolveKeys" | "prepareBatch" | "closeRing"
        ) {
            check(
                self.ring.is_some()
                    && self.work.epoch == a.epoch
                    && self
                        .profile
                        .as_ref()
                        .map(|p| p.id.as_str())
                        .unwrap_or_default()
                        == a.profile,
                LOCKED,
            )?;
        }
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
                        result.map_err(|e| if e == AUTH { PATTERN_AUTH } else { e })?
                    }
                };
                self.profile = Some(profile);
                self.sync_saved();
                if op == "profileImport" {
                    "Profil restauré. Reliez les fichiers à leur emplacement actuel.".into()
                } else {
                    "Profil déverrouillé".into()
                }
            }
            "libraryAdd" | "libraryRelink" => {
                let profile = Profile::require(self.profile.as_mut(), &a.profile)?;
                let msg = profile.add_from_picker(
                    id,
                    req.paths,
                    &self.store.root,
                    op == "libraryRelink",
                    &mut profiles::Checker {
                        ring: self.ring.as_mut(),
                        report: &workshop::report(&self.out, &self.operation.cancelled, id),
                    },
                )?;
                self.work.forget_checks();
                self.sync_saved();
                msg
            }
            "recover" => self.recover(id, &a.profile)?,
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
                drop(result.map_err(|e| if e == AUTH { PATTERN_AUTH } else { e })?);
                if op == "profileRemove" {
                    let cleaned = profile.remove()?;
                    self.work.clear_stored();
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
            | "libraryMove" | "libraryForget" | "libraryLink" => {
                let msg = Profile::require(self.profile.as_mut(), &a.profile)?.edit(
                    &a,
                    &self.items,
                    &self.store.root,
                    path,
                    &mut profiles::Checker {
                        ring: self.ring.as_mut(),
                        report: &workshop::report(&self.out, &self.operation.cancelled, id),
                    },
                )?;
                if op == "libraryLink" {
                    self.work.remove(id);
                }
                if op == "libraryForget" {
                    for id in &a.ids {
                        self.work.remove(id);
                    }
                }
                if matches!(op, "librarySave" | "libraryLink") {
                    self.sync_saved();
                }
                msg
            }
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
                self.work.start(&r)?;
                self.ring = Some(r);
                "".into()
            }
            "generate" => {
                let bytes = keys::KeySize::try_from(a.key_bytes.unwrap_or(0)).map_err(Error)?;
                self.key = self.ring()?.generate(&a.name, bytes)?;
                self.keys_changed()?;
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
                self.ring()?.proofs.remove(id);
                self.work.deleted(id);
                self.work.invalidate()?;
                "Clé retirée".into()
            }
            "testBackup" => {
                self.test_result = Some(crate::backups::test(
                    path.ok_or(INVALID)?,
                    pw,
                    self.ring.as_mut(),
                )?);
                "Sauvegarde restaurée en mémoire puis refermée.".into()
            }
            "import" => {
                self.key = self.ring()?.import(path.ok_or(INVALID)?, pw)?;
                self.keys_changed()?;
                "Import vérifié".into()
            }
            "exportSet" => {
                let p = path.ok_or(INVALID)?;
                check(
                    !p.starts_with(&self.store.root) && !a.key_ids.is_empty(),
                    INVALID,
                )?;
                self.ring()?.export_set(a.key_ids, p, pw, true)?;
                "Sauvegarde des clés vérifiée".into()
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
                for item in &self.items {
                    self.work.remove(&item.id);
                }
                self.items.clear();
                String::new()
            }
            "remove" => {
                check(self.items.iter().any(|item| item.id == *id), INVALID)?;
                self.items.retain(|e| e.id != *id);
                self.work.remove(id);
                String::new()
            }
            "closeRing" => {
                self.close_ring();
                "Trousseau fermé. Sélection conservée.".into()
            }
            "assignKeys" => {
                self.assign(&a)?;
                String::new()
            }
            "resolveKeys" => {
                self.resolve(&a.ids)?;
                String::new()
            }
            "prepareBatch" => {
                self.prepare(&a)?;
                String::new()
            }
            "executeBatch" => self.execute(id, path)?,
            _ => return Err(INVALID),
        })
    }
}
// An ordinary cancellation is scoped to the requests already in the pipe.
// Revocation also suppresses the obsolete (potentially private) reply.
#[derive(Default)]
struct Operation {
    cancelled: AtomicBool,
    revoked: AtomicBool,
}

#[derive(Default)]
struct InFlight(Vec<std::sync::Weak<Operation>>);
impl InFlight {
    fn begin(&mut self) -> Arc<Operation> {
        self.0.retain(|op| op.strong_count() != 0);
        let op = Arc::new(Operation::default());
        self.0.push(Arc::downgrade(&op));
        op
    }
    fn interrupt(&self, revoke: bool) {
        for op in self.0.iter().filter_map(std::sync::Weak::upgrade) {
            if revoke {
                op.revoked.store(true, Ordering::Release);
            }
            op.cancelled.store(true, Ordering::Release);
        }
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
    let (tx, rx) = std::sync::mpsc::sync_channel(2);
    std::thread::spawn(move || {
        let mut active = InFlight::default();
        while let Ok(raw) = ipc::read(&mut input) {
            if raw == b"cancel" {
                active.interrupt(false);
                continue;
            }
            if raw == b"lock" {
                crate::device::cancel();
                active.interrupt(true);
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
            if tx.send(Some((req, secret, extra, active.begin()))).is_err() {
                break;
            }
        }
        crate::device::cancel();
        active.interrupt(true);
    });
    let mut engine = Engine {
        store,
        profile: None,
        attempts: Attempts::default(),
        ring: None,
        key: String::new(),
        work: Workspace::default(),
        test_result: None,
        devices: None,
        items: vec![],
        out,
        operation: Arc::default(),
    };
    let mut revision = 0u64;
    for command in rx {
        let acknowledge = command.is_none();
        let result = if let Some((req, mut pw, mut extra, operation)) = command {
            engine.operation = operation;
            if req.revision != revision {
                engine.work.plan = None;
                Err(STALE)
            } else if engine.operation.cancelled.load(Ordering::Acquire) {
                Err(CANCEL)
            } else {
                engine.apply(
                    req,
                    pw.bytes(),
                    extra.as_mut().map(Password::bytes).unwrap_or_default(),
                )
            }
        } else {
            engine.lock();
            Ok("Session verrouillée".into())
        };
        if !acknowledge && engine.operation.revoked.load(Ordering::Acquire) {
            engine.lock();
            continue;
        }
        if result.is_err() {
            engine.work.plan = None;
        }
        let mut value = match &result {
            Ok(msg) => engine.snapshot(msg, false),
            Err(e) if *e == viewer::LOCK_REQUEST => {
                engine.lock();
                engine.snapshot("Session verrouillée", false)
            }
            Err(e) => engine.snapshot(e.0, *e != CANCEL),
        };
        if let Err(e) = &result
            && *e != viewer::LOCK_REQUEST
        {
            value["fault"] = serde_json::to_value(e.fault())?;
        }
        if matches!(result, Err(viewer::ISOLATION_ERROR)) {
            value["viewerIsolationFailed"] = true.into();
        }
        if acknowledge || result == Err(viewer::LOCK_REQUEST) {
            value["lockAck"] = true.into();
        }
        revision = revision.checked_add(1).ok_or(LIMIT)?;
        value["revision"] = revision.into();
        ipc::send(&mut engine.out, &serde_json::to_vec(&value)?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_cancel_and_lock_cannot_cross_request_boundaries() {
        let mut active = InFlight::default();
        let first = active.begin();
        active.interrupt(false);
        let second = active.begin();
        assert!(first.cancelled.load(Ordering::Acquire));
        assert!(!first.revoked.load(Ordering::Acquire));
        assert!(!second.cancelled.load(Ordering::Acquire));
        active.interrupt(true);
        assert!(first.revoked.load(Ordering::Acquire));
        assert!(second.revoked.load(Ordering::Acquire));
        assert!(second.cancelled.load(Ordering::Acquire));
        let next = active.begin();
        assert!(!next.cancelled.load(Ordering::Acquire));
        assert!(!next.revoked.load(Ordering::Acquire));
    }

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
