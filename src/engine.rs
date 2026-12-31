use crate::{
    colors,
    commands::Request,
    error::*,
    files,
    ipc::{self, Password},
    keys::{self, KeySource, OpenRings, Ring},
    operation::{InFlight, Inactivity, Operation},
    profiles::{self, Attempts, Profile},
    storage::{self, Store},
    viewer,
};
use serde_json::{Value, json};
#[path = "session.rs"]
mod session;
#[path = "workshop.rs"]
mod workshop;
use std::{
    io::Read,
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    sync::{Arc, atomic::Ordering},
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
#[derive(Clone, serde::Serialize, serde::Deserialize)]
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
struct Inventory {
    checked: Instant,
    hardware: Vec<String>,
    desktop: Vec<String>,
    profiles: Vec<String>,
    hints: Vec<colors::RingHint>,
    tpm: &'static str,
    problem: bool,
}
impl Inventory {
    fn read(store: &Store) -> Self {
        let hardware = store.list(".kdb");
        let desktop = store.list(".kds");
        let profiles = store.list(profiles::EXT);
        let problem = hardware.is_err() || desktop.is_err() || profiles.is_err();
        let hardware = hardware.unwrap_or_default();
        let desktop = desktop.unwrap_or_default();
        Self {
            checked: Instant::now(),
            hints: colors::hints(store, &hardware, &desktop),
            hardware,
            desktop,
            profiles: profiles.unwrap_or_default(),
            tpm: crate::device::tpm_status(),
            problem,
        }
    }
}
struct Engine {
    session: session::Session,
    profile: Option<Profile>,
    attempts: Attempts,
    removal: Option<profiles::RemovalPlan>,
    ring_removal: Option<keys::removal::Plan>,
    store: Store,
    rings: OpenRings,
    clipboard: Option<viewer::clipboard::Lease>,
    key: String,
    work: Workspace,
    test_result: Option<crate::backups::TestResult>,
    devices: Option<Inventory>,
    items: Vec<Item>,
    operation: Arc<Operation>,
    out: UnixStream,
}
impl Drop for Engine {
    fn drop(&mut self) {
        // EOF, a failed reply and unwinding must revoke the whole workspace
        // before the instance lock in Store is released.
        self.lock();
    }
}
impl Engine {
    fn snapshot(&mut self, message: &str, error: bool) -> Value {
        if self.session.suspended() {
            let mut state = json!({
                "kind":"state","clipboardMs":0,"ring":null,"otherRings":[],"work":Workspace::default(),
                "key":"","files":[],"idleSeconds":crate::abi::IDLE_SECONDS,
                "desktopRings":[],"rings":[],"ringColors":[],"profiles":[],"profile":null,
                "error":error,"message":message,
                "networkVerified":crate::isolation::sockets_blocked(),
                "localDescriptors":crate::isolation::local_descriptors(),
            });
            self.session_state(&mut state);
            return state;
        }
        // Whitelist the projection. In particular no path or sealed blob
        // belongs to the WebKit process.
        let project = |(order, r): (usize, &Ring)| {
            let covered = r.proofs.covered();
            let known = r.proofs.known();
            let keys = r
                .data
                .entries
                .iter()
                .map(|e| {
                    json!({
                        "name": display_text(&e.name), "id": e.id, "color": r.colors.key(&e.id),
                        "saved": e.saved || known.contains(e.id.as_str()), "tracked": known.contains(e.id.as_str()), "covered":covered.contains(e.id.as_str()), "bytes": e.bytes
                    })
                })
                .collect::<Vec<_>>();
            json!({"id": r.id, "order":order, "checksMemoryOnly": r.proofs.memory_only, "color": r.colors.ring, "name": display_text(&r.data.name),"desktop":r.is_desktop(), "keys": keys,
                "resumeApproved":self.session.approved(r),"confirmationRequired":self.session.restricted(r)})
        };
        let ring = self
            .rings
            .current()
            .map(|r| project((self.rings.active(), r)));
        let others = self
            .rings
            .all()
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != self.rings.active())
            .map(project)
            .collect::<Vec<_>>();
        let files = self
            .items
            .iter()
            .map(|f| {
                json!({
                    "name": display_name(&f.path), "copyable": viewer::clipboard::format(&f.path,f.encrypted).is_some(),
                    "id": f.id, "size": f.size, "encrypted": f.encrypted,
                    "status": f.status, "detail": f.detail, "recorded":f.trace.as_ref().map(|t|&t.keys)
                })
            })
            .collect::<Vec<_>>();
        let inventory = self
            .devices
            .get_or_insert_with(|| Inventory::read(&self.store));
        let mut state = json!({
            "kind":"state","clipboardMs":self.clipboard.as_ref().map_or(0,viewer::clipboard::Lease::remaining_ms), "backupTest": self.test_result, "ring":ring, "otherRings":others, "work":self.work, "batch":self.work.plan, "key":self.key, "files":files,
            "idleSeconds":crate::abi::IDLE_SECONDS, "tpm":inventory.tpm=="ready", "tpmStatus":inventory.tpm,
            "desktopRings":inventory.desktop, "rings":inventory.hardware, "ringColors":inventory.hints,
            "ringRemoval":self.ring_removal.as_ref().map(keys::removal::Plan::confirmation),
            "profileRemoval":self.removal.as_ref().map(profiles::RemovalPlan::confirmation),
            "profiles":inventory.profiles, "profile":self.profile.as_ref().map(Profile::projection),
            "error":error||inventory.problem, "message":if inventory.problem && !error {"Lecture des trousseaux ou des profils impossible."}else{message},
            "networkVerified":crate::isolation::sockets_blocked(),
            "localDescriptors":crate::isolation::local_descriptors(),
            "landlock":crate::isolation::landlock_abi(),
            "swap":crate::isolation::swap_disabled(), "workers":rayon::current_num_threads()
        });
        self.session_state(&mut state);
        state
    }
    fn lock(&mut self) {
        // Destroy the vaults before waiting for a clipboard process to exit.
        self.session = session::Session::default();
        self.rings = OpenRings::default();
        self.profile = None;
        self.removal = None;
        self.ring_removal = None;
        self.items.clear();
        self.key.clear();
        self.work = Workspace::default();
        self.test_result = None;
        self.clipboard = None;
    }
    fn ring(&mut self) -> Result<&mut Ring> {
        self.rings.current_mut()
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
        if let Some(deadline) = self.session.deadline() {
            self.operation.expire_at(deadline);
        }
        let _scope = self.operation.enter()?;
        // Any subsequent request consumes the native authorization, even on failure.
        let removal = self.removal.take();
        let ring_removal = self.ring_removal.take();
        let a = req.action.fields();
        a.validate()?;
        a.validate_paths(&req.paths)?;
        let op = a.op.as_str();
        a.op.check_session(
            self.session.suspended(),
            self.rings
                .current()
                .is_some_and(|r| self.session.restricted(r)),
            self.session.needs_confirmation(),
        )?;
        if matches!(
            op,
            "init"
                | "new"
                | "newDesktop"
                | "profileNew"
                | "profileRemove"
                | "profileImport"
                | "prepareProfileRemoval"
                | "commitProfileRemoval"
                | "prepareRingRemoval"
                | "prepareLockedRingRemoval"
                | "commitRingRemoval"
        ) || self
            .devices
            .as_ref()
            .is_some_and(|d| d.checked.elapsed().as_secs() >= 3)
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
            "assignKeys"
                | "authorizeResume"
                | "confirmRing"
                | "disableResume"
                | "resolveKeys"
                | "copyText"
                | "prepareBatch"
                | "closeRing"
                | "focusRing"
                | "testOpenBackups"
                | "delete"
                | "prepareRingRemoval"
                | "prepareLockedRingRemoval"
                | "setKeyColor"
                | "setRingColor"
                | "updateBundle"
        ) {
            check(
                (self.rings.current().is_some() || matches!(op, "prepareRingRemoval" | "copyText"))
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
        if matches!(op, "init" | "prepareRingRemoval" | "prepareBatch") {
            self.rings.refresh();
        }
        let id = &a.id;
        let path = req.paths.first().map(Path::new);
        Ok(match op {
            "init" => "".into(),
            "resume" => self.resume(pw)?,
            "authorizeResume" | "confirmRing" => self.authorize(&a, pw)?,
            "disableResume" => {
                self.session.disable();
                "Reprise désactivée. Verrouillage complet après cinq minutes.".into()
            }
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
                        ring: self.rings.source(),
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
                "Export du profil chiffré et vérifié".into()
            }
            "prepareRingRemoval" | "prepareLockedRingRemoval" => {
                let active = if op == "prepareLockedRingRemoval" {
                    check(!self.rings.contains(id, a.desktop), STALE)?;
                    None
                } else {
                    self.rings.current()
                };
                self.ring_removal = Some(keys::removal::Plan::prepare(
                    &self.store,
                    id,
                    a.desktop,
                    active,
                )?);
                String::new()
            }
            "commitRingRemoval" => {
                let plan = ring_removal.ok_or(STALE)?;
                let opened = plan.opened();
                let active = if opened { self.rings.current() } else { None };
                let message = plan.commit(&self.store, active, id, pw)?;
                if opened {
                    self.close_ring()?;
                }
                message
            }
            "prepareProfileRemoval" => {
                check(self.profile.is_none(), LOCKED)?;
                self.removal = Some(profiles::RemovalPlan::prepare(&self.store, &a.ids)?);
                String::new()
            }
            "commitProfileRemoval" => {
                check(self.profile.is_none(), LOCKED)?;
                removal
                    .ok_or(STALE)?
                    .commit(&self.store, id, &mut self.attempts)?
            }
            "profilePattern" | "profileRemove" => {
                let profile = Profile::require(self.profile.as_mut(), &a.profile)?;
                self.attempts.check(&a.profile)?;
                let result = Profile::open(&self.store, &a.profile, pw);
                self.attempts.record(&a.profile, &result);
                drop(result.map_err(|e| if e == AUTH { PATTERN_AUTH } else { e })?);
                if op == "profileRemove" {
                    let cleaned = profile.remove()?;
                    self.session.disable();
                    self.work.clear_stored();
                    self.profile = None;
                    self.clipboard = None;
                    if cleaned {
                        "Profil supprimé. Fichiers et trousseaux conservés.".into()
                    } else {
                        "Profil retiré. Son secret Linux peut encore être présent.".into()
                    }
                } else {
                    profile.change_pattern(second)?;
                    self.session.disable();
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
                        ring: self.rings.source(),
                        report: &workshop::report(&self.out, &self.operation.cancelled, id),
                    },
                )?;
                if op == "libraryLink" {
                    self.work.remove(id);
                }
                if op == "libraryForget" {
                    self.clipboard = None;
                    for id in &a.ids {
                        self.work.remove(id);
                    }
                }
                if matches!(op, "librarySave" | "libraryLink") {
                    self.sync_saved();
                }
                msg
            }
            "new" | "open" | "newDesktop" | "openDesktop" | "openResumable" | "session" => {
                let desktop = op == "openDesktop" || (op == "openResumable" && a.desktop);
                if op == "openResumable" {
                    check(
                        self.profile.as_ref().is_some_and(|p| p.id == a.profile),
                        LOCKED,
                    )?;
                }
                check(
                    !self
                        .rings
                        .contains(if op == "session" { "temp" } else { id }, desktop),
                    STALE,
                )?;
                match op {
                    "new" => self.store.check_ring_capacity(".kdb")?,
                    "newDesktop" => self.store.check_ring_capacity(".kds")?,
                    _ => {}
                }
                let r = match op {
                    "newDesktop" => Ring::desktop(&self.store.root, &a.name, pw)?,
                    "openDesktop" | "openResumable" if desktop => {
                        Ring::open(&self.store.object(id, ".kds")?, id, pw)?
                    }
                    "new" => Ring::new(&self.store.root, &a.name, pw)?,
                    "open" | "openResumable" => Ring::open(&self.store.path(id)?, id, pw)?,
                    _ => Ring::session()?,
                };
                let first = self.rings.all().iter().all(|r| r.data.entries.is_empty());
                self.rings.insert(r)?;
                if op == "openResumable" {
                    self.session
                        .approve(&a.profile, self.rings.current().ok_or(LOCKED)?)?;
                }
                self.focused_key();
                self.keys_changed(first)?;
                "".into()
            }
            "focusRing" => {
                self.rings.focus(id, a.desktop)?;
                self.focused_key();
                "".into()
            }
            "generate" => {
                let bytes = keys::KeySize::try_from(a.key_bytes.unwrap_or(0)).map_err(Error)?;
                check(self.rings.remaining() > 0, keys::keyrings::CAPACITY)?;
                let first = self.rings.all().iter().all(|r| r.data.entries.is_empty());
                self.key = self.ring()?.generate(&a.name, bytes)?;
                self.keys_changed(first)?;
                "Clé créée".into()
            }
            "select" => {
                self.ring()?.entry(id)?;
                self.key = id.clone();
                "".into()
            }
            "setRingColor" => {
                let ring = self.ring()?;
                check(ring.id == *id, LOCKED)?;
                ring.set_color(None, a.color)?;
                self.devices = None;
                "Couleur du trousseau modifiée".into()
            }
            "setKeyColor" => {
                self.ring()?.set_color(Some(id), a.color)?;
                "Couleur de la clé modifiée".into()
            }
            "rename" => {
                self.ring()?.edit(id, Some(&a.name))?;
                "Nom modifié".into()
            }
            "delete" => {
                self.clipboard = None;
                check(!id.is_empty(), INVALID)?;
                let expected = a.confirmed_coverage.ok_or(INVALID)?;
                let ring = self.ring()?;
                // A verified dialog must never silently become an unbacked removal.
                let covered = ring.proofs.covered().contains(id.as_str());
                check(!expected || covered, KEY_BACKUP_CHANGED)?;
                check(covered == expected, STALE)?;
                ring.edit(id, None)?;
                if self.key == *id {
                    self.key = self
                        .ring()?
                        .data
                        .entries
                        .first()
                        .map(|e| e.id.clone())
                        .unwrap_or_default();
                }
                self.rings.reindex();
                if self.rings.entry(id).is_err() {
                    self.work.deleted(id);
                }
                self.work.invalidate()?;
                "Clé retirée".into()
            }
            "testOpenBackups" => {
                self.test_result = Some(crate::backups::test_all(
                    path.ok_or(INVALID)?,
                    pw,
                    self.rings.all_mut(),
                )?);
                "Sauvegarde vérifiée".into()
            }
            "testBackup" => {
                self.test_result = Some(crate::backups::test(
                    path.ok_or(INVALID)?,
                    pw,
                    self.rings.current_mut().ok(),
                )?);
                "Sauvegarde restaurée en mémoire puis refermée.".into()
            }
            "import" => {
                let remaining = self.rings.remaining();
                let first = self.rings.all().iter().all(|r| r.data.entries.is_empty());
                let result = self
                    .ring()?
                    .import_bounded(path.ok_or(INVALID)?, pw, remaining);
                // The catalog can have committed before receipt validation failed.
                if result.is_ok() || self.rings.remaining() != remaining {
                    self.keys_changed(first)?;
                }
                self.key = result?;
                "Import vérifié".into()
            }
            "updateBundle" => {
                let p = path.ok_or(INVALID)?;
                check(!p.starts_with(&self.store.root), INVALID)?;
                let ring = self.rings.current_mut()?;
                ring.update_bundle(p, pw, a.expected.ok_or(INVALID)?, &self.operation.cancelled)?;
                let count = ring.data.entries.len();
                format!(
                    "Sauvegarde mise à jour et vérifiée · {count} {}",
                    if count == 1 { "clé" } else { "clés" }
                )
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
            "clearClipboard" => {
                self.clipboard = None;
                "Copie libérée par l’application.".into()
            }
            "copyText" => {
                self.copy_text(id)?;
                "Texte copié. Retrait automatique dans 30 secondes.".into()
            }
            "clear" => {
                self.clipboard = None;
                for item in &self.items {
                    self.work.remove(&item.id);
                }
                self.items.clear();
                String::new()
            }
            "remove" => {
                self.clipboard = None;
                check(self.items.iter().any(|item| item.id == *id), INVALID)?;
                self.items.retain(|e| e.id != *id);
                self.work.remove(id);
                String::new()
            }
            "closeRing" => {
                if self.close_ring()? {
                    "Trousseau fermé. Revoyez les choix qui utilisaient ses clés.".into()
                } else {
                    "Trousseau fermé. Sélection conservée.".into()
                }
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
enum Control {
    Lock,
    Suspend(u64),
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
    let idle = Arc::new(Inactivity::default());
    let activity = idle.clone();
    std::thread::spawn(move || {
        let mut active = InFlight::watch(activity.clone());
        while let Ok(raw) = ipc::read(&mut input) {
            if raw == b"cancel" {
                active.interrupt(false);
                continue;
            }
            if raw == b"lock" {
                active.interrupt(true);
                crate::device::cancel();
                if tx.send(Err(Control::Lock)).is_err() {
                    break;
                }
                continue;
            }
            // Only the native shell supplies a CLOCK_BOOTTIME timestamp. A
            // browser intent can request a pause but cannot set its duration.
            if let Some(bytes) = raw.strip_prefix(b"activity:") {
                let Ok(timestamp) = bytes.try_into() else {
                    break;
                };
                activity.input(u64::from_be_bytes(timestamp));
                continue;
            }
            if let Some(bytes) = raw.strip_prefix(b"suspend:") {
                let Ok(timestamp) = bytes.try_into() else {
                    break;
                };
                // Reap the foreground viewer and withdraw its clipboard
                // before creating the ticket. A full lock still revokes it.
                active.interrupt(false);
                if tx
                    .send(Err(Control::Suspend(u64::from_be_bytes(timestamp))))
                    .is_err()
                {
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
            if tx.send(Ok((req, secret, extra, active.begin()))).is_err() {
                break;
            }
        }
        active.interrupt(true);
        crate::device::cancel();
    });
    let mut engine = Engine {
        session: session::Session::default(),
        store,
        profile: None,
        attempts: Attempts::default(),
        removal: None,
        ring_removal: None,
        rings: OpenRings::default(),
        clipboard: None,
        key: String::new(),
        work: Workspace::default(),
        test_result: None,
        devices: None,
        items: vec![],
        out,
        operation: Arc::default(),
    };
    let mut revision = 0u64;
    loop {
        // Reap the single owner on expiry or when another app takes over.
        // Expiration remains independent of GTK, even during a modal prompt.
        if engine.clipboard.as_mut().is_some_and(|c| !c.live()) {
            engine.clipboard = None;
            // The previous offer is gone. Keep this notification independent
            // of pending requests, confirmations and the workspace revision.
            ipc::send(
                &mut engine.out,
                &serde_json::to_vec(&json!({"kind":"clipboardCleared","revision":revision}))?,
            )?;
        }
        let command = if idle.armed()
            || engine.clipboard.is_some()
            || engine.session.deadline().is_some()
        {
            use std::sync::mpsc::RecvTimeoutError;
            match rx.recv_timeout(std::time::Duration::from_millis(500)) {
                Ok(command) => command,
                Err(RecvTimeoutError::Timeout) if idle.expired() || engine.session.expired() => {
                    Err(Control::Lock)
                }
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            let Ok(command) = rx.recv() else {
                break;
            };
            command
        };
        let parked = engine.session.suspended();
        let mut acknowledge = command.is_err();
        let mut result = if let Some(reason) = engine.session.expiration(idle.expired()) {
            acknowledge = true;
            idle.sync(false);
            engine.lock();
            Ok(reason.into())
        } else if let Ok((req, mut pw, mut extra, operation)) = command {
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
        } else if let Err(Control::Suspend(last_input)) = command {
            engine.suspend(last_input)
        } else {
            engine.lock();
            Ok("Session verrouillée".into())
        };
        if !acknowledge && engine.operation.revoked.load(Ordering::Acquire) {
            engine.lock();
            continue;
        }
        if let Some(reason) = engine.session.expiration(idle.expired()) {
            engine.lock();
            result = Ok(reason.into());
            acknowledge = true;
        }
        if parked && !engine.session.suspended() && engine.profile.is_none() {
            acknowledge = true;
        }
        if result.is_err() {
            engine.removal = None;
            engine.ring_removal = None;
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
        idle.sync(value["sessionPhase"] == "unlocked");
        revision = revision.checked_add(1).ok_or(LIMIT)?;
        value["revision"] = revision.into();
        ipc::send_state(&mut engine.out, &serde_json::to_vec(&value)?)?;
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
