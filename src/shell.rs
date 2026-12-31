//! The WebView can send intentions only. Paths, dialogs and passwords are
//! exclusively managed by native code on the main GTK thread.
use crate::{
    abi,
    commands::{Command, Intent, Internal, Public, Request},
    error::*,
    ipc::{self, Password},
};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    ffi::{CStr, CString, c_char},
    io::Write,
    os::{fd::AsRawFd, unix::net::UnixStream},
    sync::mpsc::{self, Receiver, TryRecvError},
};
unsafe extern "C" {
    fn gcd_last_input() -> u64;
    fn gcd_session(paused: i32, deadline: u64);
    fn gcd_pattern(purpose: i32, label: *const c_char, page: *mut u8) -> i32;
    fn gcd_request_tpm() -> i32;
    fn gcd_lock_cause() -> i32;
    fn gcd_pending_lock() -> i32;
    fn gcd_authorizing() -> i32;
    fn gcd_network_error();
    fn gcd_header_network(level: i32, label: *const c_char, detail: *const c_char);
    fn gcd_run(html: *const c_char, engine_fd: i32) -> i32;
    fn gcd_emit(json: *const c_char, locked: i32, busy: i32, activity: i32);
    fn gcd_prompt(
        title: *const c_char,
        detail: *const c_char,
        kind: i32,
        buffer: *mut u8,
        code: *const c_char,
    ) -> i32;
    fn gcd_pick(kind: i32, filename: *const c_char) -> *mut *const c_char;
    fn g_strfreev(paths: *mut *const c_char);
}
fn emit(value: &Value) {
    if let Ok(s) = CString::new(value.to_string()) {
        let (locked, busy, activity) = match value["kind"].as_str() {
            Some("state") => (
                i32::from(
                    value["ring"].is_null()
                        && value["otherRings"].as_array().is_none_or(Vec::is_empty)
                        && value["clipboardMs"].as_u64().unwrap_or_default() == 0
                        && value["profile"].is_null()
                        && value["files"].as_array().is_none_or(Vec::is_empty),
                ),
                0,
                0,
            ),
            Some("busy") => (-1, 1, 0),
            Some("progress") => (-1, -1, i32::from(value["phase"] == "viewerInput")),
            Some("locking" | "fatal") => (1, 1, 0),
            _ => (-1, -1, 0),
        };
        unsafe {
            gcd_emit(s.as_ptr(), locked, busy, activity);
        }
    }
}
// Values shared with gcd_prompt in native/shell.c.
#[repr(i32)]
#[derive(Clone, Copy)]
enum Prompt {
    Confirm = abi::PROMPT_CONFIRM,
    Unlock = abi::PROMPT_UNLOCK,
    NewPassword = abi::PROMPT_NEW,
    DeleteBackup = abi::PROMPT_DELETE,
    DeleteCovered = abi::PROMPT_DELETE_COVERED,
    Replace = abi::PROMPT_REPLACE,
    RemoveProfiles = abi::PROMPT_REMOVE_PROFILES,
    RemoveRing = abi::PROMPT_REMOVE_RING,
    UpdateBundle = abi::PROMPT_UPDATE_BUNDLE,
}
enum Choice {
    Confirm,
    BackupFirst,
}
fn ask(title: &str, detail: &str, kind: Prompt, pw: &mut Password) -> Result<Choice> {
    ask_native(title, detail, kind, pw, None)
}
fn ask_native(
    title: &str,
    detail: &str,
    kind: Prompt,
    pw: &mut Password,
    code: Option<&CStr>,
) -> Result<Choice> {
    check(
        matches!(kind, Prompt::RemoveRing) == code.is_some(),
        INVALID,
    )?;
    let t = CString::new(title).map_err(|_| INVALID)?;
    let d = CString::new(detail).map_err(|_| INVALID)?;
    match unsafe {
        gcd_prompt(
            t.as_ptr(),
            d.as_ptr(),
            kind as i32,
            pw.buffer().as_mut_ptr(),
            code.map_or(std::ptr::null(), CStr::as_ptr),
        )
    } {
        1 => Ok(Choice::Confirm),
        2 if matches!(kind, Prompt::DeleteBackup) => Ok(Choice::BackupFirst),
        _ => Err(CANCEL),
    }
}
fn prompt(title: &str, detail: &str, kind: Prompt, pw: &mut Password) -> Result<()> {
    ask(title, detail, kind, pw).map(|_| ())
}
fn short_key_id(id: &str) -> Result<String> {
    check(
        id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()),
        INVALID,
    )?;
    Ok(format!("{} {} {}", &id[20..24], &id[24..28], &id[28..]).to_ascii_uppercase())
}
fn ring_description(state: &Value, id: &str, desktop: bool) -> Result<String> {
    let list = if desktop { "desktopRings" } else { "rings" };
    check(
        crate::profiles::valid_id(id)
            && state[list]
                .as_array()
                .is_some_and(|ids| ids.iter().any(|entry| entry == id)),
        INVALID,
    )?;
    let code = format!("{} {} {}", &id[..4], &id[4..8], &id[8..12]).to_ascii_uppercase();
    let detail = if desktop {
        "Utilisez votre phrase secrète et le trousseau de connexion de ce compte Linux."
    } else {
        "Saisissez le mot de passe de ce trousseau. Le TPM de cet ordinateur est également requis."
    };
    Ok(format!("Trousseau {code}\n\n{detail}"))
}
fn key_description(key: &Value) -> Result<String> {
    Ok(format!(
        "Clé « {} » · {} octets · {}",
        key["name"].as_str().ok_or(LOCKED)?,
        key["bytes"],
        short_key_id(key["id"].as_str().ok_or(LOCKED)?)?
    ))
}
// Only choose the native input widget here. The engine independently validates
// the entire format and authenticates the document, including its header.
fn backup_pattern_kind(path: &std::path::Path) -> Result<bool> {
    use std::io::Read;
    let mut file = crate::storage::regular(path)?;
    check(file.metadata()?.len() <= crate::envelope::MAX_INPUT, LIMIT)?;
    let mut tag = [0; 8];
    file.read_exact(&mut tag).map_err(|_| INVALID)?;
    match &tag {
        crate::envelope::BACKUP => Ok(true),
        crate::envelope::LEGACY_BACKUP => Ok(false),
        _ => Err(INVALID),
    }
}
// Inspect the final name (including an automatically appended suffix) before
// asking for a password. Only the engine may authenticate and replace a bundle.
fn existing_bundle(path: &std::path::Path) -> Result<Option<crate::storage::Stamp>> {
    use std::{io::Read, os::unix::fs::MetadataExt};
    match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
        Ok(meta) => check(meta.is_file() && meta.nlink() == 1, BUNDLE_TARGET)?,
    }
    let mut file = crate::storage::regular(path).map_err(|_| BUNDLE_TARGET)?;
    let meta = file.metadata()?;
    let mut header = [0; 8];
    check(
        meta.len() <= crate::envelope::MAX_INPUT
            && file.read_exact(&mut header).is_ok()
            && &header == crate::envelope::BUNDLE,
        BUNDLE_TARGET,
    )?;
    Ok(Some(crate::storage::stamp(&meta)))
}
fn pattern(purpose: i32, id: &str, pw: &mut Password) -> Result<()> {
    let identity = if purpose == abi::PATTERN_IMPORT {
        "Sauvegarde portable · .kprofile".into()
    } else if purpose == abi::PATTERN_RESTORE_LOCAL {
        "Nouveau profil local · Compte Linux".into()
    } else if id.is_empty() && purpose == abi::PATTERN_OPEN {
        "Reprendre la session · Profil local".into()
    } else if id.is_empty() {
        "Nouveau profil · Compte Linux".into()
    } else {
        check(crate::profiles::valid_id(id), INVALID)?;
        format!("Profil · {}", id[..8].to_ascii_uppercase())
    };
    let label = CString::new(identity).map_err(|_| INVALID)?;
    check(
        unsafe { gcd_pattern(purpose, label.as_ptr(), pw.buffer().as_mut_ptr()) } == 1,
        CANCEL,
    )
}
fn paths(mut ptr: *const *const c_char) -> Result<Vec<String>> {
    check(!ptr.is_null(), CANCEL)?;
    let mut list = Vec::new();
    unsafe {
        while !(*ptr).is_null() {
            check(list.len() < 256, LIMIT)?;
            list.push(
                CStr::from_ptr(*ptr)
                    .to_str()
                    .map_err(|_| INVALID)?
                    .to_owned(),
            );
            ptr = ptr.add(1);
        }
    }
    check(!list.is_empty(), CANCEL)?;
    Ok(list)
}
fn pick(kind: i32, default: &CStr) -> Result<Vec<String>> {
    unsafe {
        let p = gcd_pick(kind, default.as_ptr());
        let names = paths(p);
        g_strfreev(p);
        names
    }
}
#[path = "confirmation.rs"]
mod confirmation;
#[path = "projection.rs"]
mod projection;
use projection::project_event;

fn revoked_state(v: &Value) -> bool {
    let valid_session = match v["sessionPhase"].as_str() {
        Some("locked") => ["sessionDeadline", "resumeSeconds", "resumeAttempts"]
            .iter()
            .all(|field| v[field].is_null()),
        Some("suspended") => {
            v["sessionDeadline"].as_u64().is_some_and(|s| s > 0)
                && v["resumeSeconds"]
                    .as_u64()
                    .is_some_and(|s| s <= abi::FULL_IDLE_SECONDS as u64)
                && v["resumeAttempts"]
                    .as_u64()
                    .is_some_and(|a| (1..=abi::RESUME_ATTEMPTS as u64).contains(&a))
        }
        _ => false,
    };
    valid_session
        && v["resumeReady"] == false
        && (v["sessionPhase"] != "suspended"
            || ["rings", "desktopRings", "ringColors", "profiles"]
                .iter()
                .all(|field| v[field].as_array().is_some_and(Vec::is_empty)))
        && v["ring"].is_null()
        && (v["otherRings"].is_null() || v["otherRings"].as_array().is_some_and(Vec::is_empty))
        && v["profile"].is_null()
        && (v["clipboardMs"].is_null() || v["clipboardMs"] == 0)
        && v["batch"].is_null()
        && v["ringRemoval"].is_null()
        && v["profileRemoval"].is_null()
        && v["backupTest"].is_null()
        && v["key"] == ""
        && v["files"].as_array().is_some_and(Vec::is_empty)
        && v["work"]["epoch"] == ""
        && v["work"]["summary"].is_null()
        && ["added", "common"]
            .iter()
            .all(|field| v["work"][field].as_array().is_some_and(Vec::is_empty))
        && ["overrides", "matches", "results", "savedIds"]
            .iter()
            .all(|field| {
                v["work"][field].is_null()
                    || v["work"][field].as_object().is_some_and(|m| m.is_empty())
            })
}
// GTK consumes the intermediate revision containing the private plan. The
// browser can only cancel against the last revision that it actually saw.
#[derive(Default)]
struct BrowserCursor {
    revision: u64,
    serial: u64,
}
impl BrowserCursor {
    fn accept(&mut self, intent: &Intent) -> Result<()> {
        if matches!(intent.action, Public::Lock {}) {
            return Ok(());
        }
        check(
            intent.revision == self.revision && intent.request_id > self.serial,
            STALE,
        )?;
        self.serial = intent.request_id;
        Ok(())
    }
}
struct Client {
    network: crate::isolation::Network,
    socket: UnixStream,
    rx: Receiver<Vec<u8>>,
    last: Value,
    busy: bool,
    viewing: bool,
    lock_message: Option<&'static str>,
    locking: bool,
    pausing: bool,
    closed: bool,
    ready: bool,
    pending: Option<confirmation::Pending>,
    browser: BrowserCursor,
    revision: u64,
    last_event: std::time::Instant,
    child: std::process::Child,
}
thread_local! {
    static CLIENT: RefCell<Option<Client>> = const { RefCell::new(None) };
    // Same GTK thread, separate borrow during a nested native dialog. No
    // callbacks run while dispatch() writes a request and its secret buffers.
    static INPUT: RefCell<Option<UnixStream>> = const { RefCell::new(None) };
}
impl Client {
    fn opened(&self) -> impl Iterator<Item = &Value> {
        std::iter::once(&self.last["ring"])
            .filter(|v| !v.is_null())
            .chain(self.last["otherRings"].as_array().into_iter().flatten())
    }
    fn inactivity_message(&self) -> &'static str {
        if self.busy && !self.viewing {
            "Verrouillage après 5 min sans activité pendant un traitement. Vérifiez les résultats avant de le relancer."
        } else if self.opened().any(|r| r["id"] == "temp") {
            "Verrouillage après 5 min sans activité. Un trousseau temporaire empêchait la reprise."
        } else if self.last["profile"].is_null() {
            "Verrouillage après 5 min sans activité. Pour reprendre par schéma, ouvrez un profil puis choisissez « Ouvrir avec reprise »."
        } else if self.last["ring"].is_null() {
            "Verrouillage après 5 min sans activité. Aucun trousseau ouvert pour la reprise."
        } else {
            "Verrouillage après 5 min sans activité. Choisissez « Ouvrir avec reprise » pour chaque trousseau du profil."
        }
    }
    fn contains_ring(&self, id: &str, desktop: bool) -> bool {
        self.opened()
            .any(|ring| ring["id"] == id && ring["desktop"] == desktop)
    }
    fn key(&self, id: &str) -> Option<&Value> {
        self.last["ring"]["keys"]
            .as_array()?
            .iter()
            .find(|k| k["id"] == id)
    }
    fn request(&mut self, command: Public, dropped: Option<Vec<String>>) -> Result<()> {
        let action = command.clone().fields();
        let op = action.op.as_str();
        if op == "init" {
            self.ready = true;
            self.poll();
            if self.closed {
                return Ok(());
            }
        }
        if self.closed {
            return Err(LOCKED);
        }
        if op == "cancel" {
            self.pending = None;
            return if self.busy && !self.locking {
                ipc::send(&mut self.socket, b"cancel")
            } else {
                Ok(())
            };
        }
        // Revocation must remain possible when memory for a password cannot be locked.
        if matches!(op, "lock" | "suspend") {
            let pause = op == "suspend";
            if self.locking && (!self.pausing || pause) {
                return Ok(());
            }
            if pause {
                check(
                    (!self.busy || self.viewing) && self.last["resumeReady"] == true,
                    LOCKED,
                )?;
            } else {
                self.lock_message = match unsafe { gcd_lock_cause() } {
                    abi::LOCK_DESKTOP => Some(
                        "Session verrouillée à la demande du bureau Linux (verrouillage, mise en veille ou changement de session).",
                    ),
                    abi::LOCK_EXPIRED => Some(
                        "Durée de reprise atteinte. Verrouillage complet après 30 min sans activité ou 4 h depuis la première autorisation.",
                    ),
                    abi::LOCK_DIALOG => {
                        Some("Verrouillage après 5 min sans activité pendant un dialogue sécurisé.")
                    }
                    _ => self.lock_message,
                };
            }
            self.pending = None;
            self.pausing = pause;
            self.locking = true;
            self.last_event = std::time::Instant::now();
            self.last = Value::Null;
            emit(&json!({"kind":"locking"}));
            let sent = if pause {
                let mut control = b"suspend:".to_vec();
                control.extend(unsafe { gcd_last_input() }.to_be_bytes());
                ipc::send(&mut self.socket, &control)
            } else {
                ipc::send(&mut self.socket, b"lock")
            };
            if sent.is_err() {
                self.terminate("Liaison interrompue. Le moteur a été arrêté.");
                return Err(LOCKED);
            }
            return Ok(());
        }
        if self.locking || self.busy {
            return Err(Error("Une opération est déjà en cours."));
        }
        action.validate()?;
        let permission = action.op.check_session(
            self.last["sessionPhase"] == "suspended",
            self.last["ring"]["confirmationRequired"] == true,
            self.opened().any(|r| r["confirmationRequired"] == true),
        );
        if permission == Err(REAUTH) {
            return self.confirm_before(command);
        }
        permission?;
        if !action.profile.is_empty() {
            check(self.last["profile"]["id"] == action.profile, LOCKED)?;
        }
        let mut pw = Password::new()?;
        let mut files = vec![];
        let mut extra = None;
        match op {
            "init" | "add" | "select" | "setKeyColor" | "setRingColor" | "rename" | "remove"
            | "clear" | "clearClipboard" | "copyText" | "session" | "generate" | "resolveKeys"
            | "assignKeys" | "prepareBatch" | "disableResume" => {
                if op == "add" {
                    files = match dropped {
                        Some(v) => v,
                        None => pick(abi::PICK_ADD, c"")?,
                    };
                }
            }
            "tpmAccess" => {
                check(
                    unsafe { gcd_authorizing() } == 0,
                    Error("Autorisation déjà en cours."),
                )?;
                if crate::device::tpm_status() != "permission" {
                    // The account or device may have changed since the last snapshot.
                    emit(&json!({"kind":"tpmRequest","step":"refresh"}));
                    return Ok(());
                }
                prompt(
                    "Autoriser l’accès au TPM ?",
                    "Le service système externe demandera une autorisation d’administration pour ajouter votre compte au groupe tss. Après l’ajout, fermez puis rouvrez votre session Linux. Tous les programmes de ce compte pourront alors communiquer avec le TPM. Cette opération ne réinitialise pas le TPM.",
                    Prompt::Confirm,
                    &mut pw,
                )?;
                match unsafe { gcd_request_tpm() } {
                    1 => {
                        self.report_network();
                        return Ok(());
                    }
                    2 => {
                        emit(&json!({"kind":"tpmRequest","step":"refresh"}));
                        return Ok(());
                    }
                    _ => {
                        return Err(Error(
                            "Demande système indisponible. Vérifiez systemd utilisateur, polkit et les droits du groupe tss.",
                        ));
                    }
                }
            }
            "newDesktop" => prompt(
                "Créer un trousseau Linux",
                "Choisissez une phrase secrète de 12 caractères minimum. Votre mot de passe et le trousseau de connexion Linux seront nécessaires. Exportez vos clés séparément.",
                Prompt::NewPassword,
                &mut pw,
            )?,
            "resume" => pattern(abi::PATTERN_OPEN, "", &mut pw)?,
            "authorizeResume" | "confirmRing" | "openResumable" => {
                let opening = op == "openResumable";
                let confirm = op == "confirmRing";
                check(
                    !action.profile.is_empty()
                        && (opening || self.last["epoch"] == action.epoch)
                        && self.contains_ring(&action.id, action.desktop) != opening,
                    STALE,
                )?;
                let mut description = ring_description(&self.last, &action.id, action.desktop)?;
                if !opening {
                    let name = self
                        .opened()
                        .find(|r| r["id"] == action.id && r["desktop"] == action.desktop)
                        .and_then(|r| r["name"].as_str())
                        .ok_or(STALE)?;
                    description = format!("« {name} » · {description}");
                }
                let profile = self.last["profile"]["name"].as_str().ok_or(LOCKED)?;
                let code = action.profile[..8].to_ascii_uppercase();
                let detail = if confirm {
                    description
                } else {
                    format!(
                        "{description}\n\nLe schéma de « {profile} » ({code}) pourra rouvrir ce trousseau après une pause, sur ce poste uniquement. Autorisation limitée à 4 h et révoquée au verrouillage complet."
                    )
                };
                prompt(
                    if confirm {
                        "Confirmer le mot de passe"
                    } else if opening {
                        "Ouvrir avec reprise par schéma"
                    } else {
                        "Autoriser la reprise par schéma"
                    },
                    &detail,
                    Prompt::Unlock,
                    &mut pw,
                )?;
            }
            "openDesktop" | "open" => {
                let desktop = op == "openDesktop";
                check(!self.contains_ring(&action.id, desktop), STALE)?;
                prompt(
                    if desktop {
                        "Ouvrir le trousseau Linux"
                    } else {
                        "Ouvrir le trousseau TPM 2.0"
                    },
                    &ring_description(&self.last, &action.id, desktop)?,
                    Prompt::Unlock,
                    &mut pw,
                )?
            }
            "profileNew" => pattern(abi::PATTERN_CREATE, "", &mut pw)?,
            "profileOpen" => pattern(abi::PATTERN_OPEN, &action.id, &mut pw)?,
            "profilePattern" => pattern(abi::PATTERN_OPEN, &action.profile, &mut pw)?,
            "focusRing" => {
                check(
                    self.last["epoch"] == action.epoch
                        && self.contains_ring(&action.id, action.desktop),
                    STALE,
                )?;
            }
            "prepareRingRemoval" | "prepareLockedRingRemoval" => {
                let active = &self.last["ring"];
                let listed = if action.desktop {
                    "desktopRings"
                } else {
                    "rings"
                };
                check(
                    self.last["epoch"] == action.epoch
                        && self.last[listed]
                            .as_array()
                            .is_some_and(|ids| ids.iter().any(|entry| entry == &action.id))
                        && if op == "prepareLockedRingRemoval" {
                            !active.is_null() && !self.contains_ring(&action.id, action.desktop)
                        } else {
                            active.is_null()
                                || (active["id"] == action.id
                                    && active["desktop"] == action.desktop)
                        },
                    STALE,
                )?;
            }
            "prepareProfileRemoval" => {
                check(self.last["profile"].is_null(), LOCKED)?;
                let listed = self.last["profiles"].as_array().ok_or(INVALID)?;
                check(
                    !action.ids.is_empty()
                        && action
                            .ids
                            .iter()
                            .all(|id| listed.iter().any(|entry| entry == id)),
                    INVALID,
                )?;
            }
            "profileRemove" => {
                let name = self.last["profile"]["name"].as_str().ok_or(INVALID)?;
                prompt(
                    "Supprimer ce profil ?",
                    &format!(
                        "Le classement « {name} » sera perdu sans sauvegarde. Vos documents et vos clés seront conservés. Confirmez ensuite avec le schéma actuel."
                    ),
                    Prompt::Confirm,
                    &mut pw,
                )?;
                pattern(abi::PATTERN_OPEN, &action.profile, &mut pw)?;
            }
            "profileImport" => {
                files = pick(abi::PICK_OPEN_PROFILE, c"")?;
                if backup_pattern_kind(std::path::Path::new(files.first().ok_or(CANCEL)?))? {
                    pattern(abi::PATTERN_IMPORT, "", &mut pw)?;
                } else {
                    prompt(
                        "Ancienne sauvegarde de profil",
                        "Saisissez le mot de passe de cet ancien export .kprofile, puis choisissez le schéma du nouveau profil local.",
                        Prompt::Unlock,
                        &mut pw,
                    )?;
                }
            }
            "profileBackup" => {
                files = pick(abi::PICK_SAVE_PROFILE, c"bibliotheque.kprofile")?;
                let dest = files.first_mut().ok_or(CANCEL)?;
                if !dest.ends_with(".kprofile") {
                    dest.push_str(".kprofile");
                }
                pattern(abi::PATTERN_EXPORT, &action.profile, &mut pw)?;
            }
            "groupRemove" => prompt(
                "Retirer ce groupe ?",
                "Les fichiers seront classés dans « Sans groupe ». Les documents sur le disque resteront intacts.",
                Prompt::Confirm,
                &mut pw,
            )?,
            "libraryForget" => prompt(
                "Retirer du profil ?",
                "Vous retirerez les références sélectionnées du profil. Les fichiers resteront à leur emplacement.",
                Prompt::Confirm,
                &mut pw,
            )?,
            "libraryAdd" | "libraryRelink" => files = pick(abi::PICK_ADD, c"")?,
            "closeRing" => {
                if self.last["ring"]["id"] == "temp"
                    && self.last["ring"]["keys"]
                        .as_array()
                        .is_some_and(|keys| keys.iter().any(|k| k["covered"] != true))
                {
                    prompt(
                        "Fermer la session temporaire ?",
                        "Les clés temporaires sans sauvegarde seront perdues. Annulez pour les exporter d’abord.",
                        Prompt::Confirm,
                        &mut pw,
                    )?;
                }
            }
            "libraryLink" => files = pick(abi::PICK_LINK, c"")?,
            "librarySave" | "libraryMove" | "groupNew" | "groupRename" | "profileRename" => {}
            "new" => prompt(
                "Créer le trousseau",
                "Ce mot de passe et le TPM de cet ordinateur seront nécessaires. Conservez une sauvegarde indépendante.",
                Prompt::NewPassword,
                &mut pw,
            )?,
            "recover" => {}
            "testBackup" | "testOpenBackups" => {
                files = pick(abi::PICK_TEST, c"")?;
                prompt(
                    "Tester ma sauvegarde",
                    if op == "testOpenBackups" {
                        "Le test associera cette copie aux clés correspondantes de tous les trousseaux ouverts. Les emplacements seront mémorisés dans chaque trousseau local concerné."
                    } else {
                        "Entrez le mot de passe de l’export. La restauration de contrôle a lieu en mémoire dans une session séparée."
                    },
                    Prompt::Unlock,
                    &mut pw,
                )?;
            }
            "import" => {
                files = pick(abi::PICK_IMPORT, c"")?;
                prompt(
                    "Importer une sauvegarde",
                    &format!(
                        "Destination · {}\n\nUtilisez le mot de passe de l’export .kring ou .kkey.",
                        self.last["ring"]["name"].as_str().ok_or(LOCKED)?
                    ),
                    Prompt::Unlock,
                    &mut pw,
                )?;
            }
            "export" => {
                let name = if action.id.is_empty() {
                    c"trousseau.kring"
                } else {
                    self.key(&action.id).ok_or(LOCKED)?;
                    c"cle.kkey"
                };
                files = pick(abi::PICK_EXPORT, name)?;
                let dest = files.first_mut().ok_or(CANCEL)?;
                let suffix = if action.id.is_empty() {
                    ".kring"
                } else {
                    ".kkey"
                };
                if !dest.ends_with(suffix) {
                    dest.push_str(suffix)
                }
                let target = if action.id.is_empty() {
                    format!(
                        "Trousseau « {} »",
                        self.last["ring"]["name"].as_str().ok_or(LOCKED)?
                    )
                } else {
                    key_description(self.key(&action.id).ok_or(LOCKED)?)?
                };
                if action.id.is_empty()
                    && let Some(expected) = existing_bundle(std::path::Path::new(dest))?
                {
                    let name = crate::engine::display_name(std::path::Path::new(dest));
                    let epoch = self.last["epoch"].as_str().ok_or(LOCKED)?.to_owned();
                    let profile = self.last["profile"]["id"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned();
                    prompt(
                        "Mettre à jour la sauvegarde ?",
                        &format!(
                            "{target} · {name}\n\nToutes les clés du trousseau seront sauvegardées avec le mot de passe actuel de cet export. Le fichier ne sera remplacé qu’après vérification et si aucune ancienne clé ne manque."
                        ),
                        Prompt::UpdateBundle,
                        &mut pw,
                    )?;
                    return self.dispatch(
                        Command::Internal(Internal::UpdateBundle {
                            epoch,
                            profile,
                            expected,
                        }),
                        files,
                        pw,
                        None,
                    );
                }
                prompt(
                    "Protéger l’export",
                    &format!(
                        "{target}\n\nChoisissez une phrase secrète indépendante. Elle seule permettra de restaurer cette sauvegarde, même sans ce TPM."
                    ),
                    Prompt::NewPassword,
                    &mut pw,
                )?;
            }
            "delete" => {
                check(
                    self.last["epoch"] == action.epoch
                        && self.last["profile"]["id"].as_str().unwrap_or_default()
                            == action.profile,
                    STALE,
                )?;
                let key = self.key(&action.id).ok_or(LOCKED)?;
                let covered = key["covered"].as_bool().ok_or(INVALID)?;
                let backup = if covered {
                    "Sauvegarde vérifiée. Le moteur contrôlera sa présence avant de retirer la clé."
                } else {
                    "Aucune sauvegarde vérifiée disponible. Sauvegardez cette clé avant de la retirer."
                };
                let target = key_description(key)?;
                let affected = self.last["profile"]["files"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|f| {
                        [&f["recorded"], &f["recovery"]["keys"]].iter().any(|refs| {
                            refs.as_array()
                                .is_some_and(|keys| keys.iter().any(|k| k["id"] == action.id))
                        })
                    })
                    .filter_map(|f| f["name"].as_str())
                    .collect::<Vec<_>>();
                let count = affected.len();
                let examples = affected
                    .into_iter()
                    .take(3)
                    .map(|name| name.chars().take(42).collect::<String>())
                    .collect::<Vec<_>>()
                    .join(", ");
                let decision = ask(
                    "Retirer définitivement cette clé ?",
                    &format!(
                        "{target}\n\n{backup}\n\nRéférences connues du profil ouvert · {count} {examples}\n\nLes autres profils et les fichiers non classés ne sont pas recensés. La perte d’une clé obligatoire rend les fichiers concernés irrécupérables."
                    ),
                    if covered {
                        Prompt::DeleteCovered
                    } else {
                        Prompt::DeleteBackup
                    },
                    &mut pw,
                )?;
                if matches!(decision, Choice::BackupFirst) {
                    return self.request(Public::Export { id: action.id }, None);
                }
                return self.dispatch(
                    Command::Internal(Internal::CommitKeyRemoval {
                        id: action.id,
                        epoch: action.epoch,
                        profile: action.profile,
                        covered,
                    }),
                    vec![],
                    pw,
                    None,
                );
            }
            _ => return Err(INVALID),
        }
        let command = Command::Public(command);
        if command.two_secrets() {
            let mut secret = Password::new()?;
            let purpose = if op == "profileImport" {
                abi::PATTERN_RESTORE_LOCAL
            } else {
                abi::PATTERN_CREATE
            };
            pattern(purpose, &action.profile, &mut secret)?;
            extra = Some(secret);
        }
        self.dispatch(command, files, pw, extra)
    }
    fn dispatch(
        &mut self,
        action: Command,
        paths: Vec<String>,
        mut pw: Password,
        extra: Option<Password>,
    ) -> Result<()> {
        check(unsafe { gcd_pending_lock() } == 0, CANCEL)?;
        let op = action.fields().op.as_str();
        let req = Request {
            action,
            paths,
            revision: self.revision,
        };
        // A short write can leave a partial frame or a missing secret buffer.
        // Never reuse such a channel for a later command.
        let frame = serde_json::to_vec(&req)?;
        let sent = (|| -> Result<()> {
            ipc::send(&mut self.socket, &frame)?;
            self.socket.write_all(pw.buffer())?;
            if let Some(mut extra) = extra {
                self.socket.write_all(extra.buffer())?;
            }
            Ok(())
        })();
        if let Err(e) = sent {
            let _ = self.socket.shutdown(std::net::Shutdown::Both);
            let _ = self.child.kill();
            return Err(e);
        }
        self.busy = true;
        self.last_event = std::time::Instant::now();
        emit(&json!({"kind":"busy","op":op}));
        Ok(())
    }
    // The engine supplies the immutable file/key pairs. Only this native
    // branch can submit its private, single-use token on the engine channel.
    fn finish_batch(&mut self, plan: &Value) -> Result<()> {
        let mut pw = Password::new()?;
        let mut paths = Vec::new();
        let mode = plan["mode"].as_str().ok_or(INVALID)?;
        let token = plan["token"].as_str().ok_or(INVALID)?;
        let entries = plan["entries"].as_array().ok_or(INVALID)?;
        check(!entries.is_empty() && entries.len() <= 256, INVALID)?;
        match mode {
            "preview" => check(entries.len() == 1, INVALID)?,
            "copy" => paths = pick(abi::PICK_COPY, c"")?,
            "restore" => paths = pick(abi::PICK_RESTORE, c"")?,
            "replace" => {
                let mut lines = Vec::new();
                for e in entries {
                    let keys = e["keys"].as_array().ok_or(INVALID)?;
                    check(!keys.is_empty(), INVALID)?;
                    let mut group = vec![];
                    for value in keys {
                        let id = value.as_str().ok_or(INVALID)?;
                        let (ring, key) = self
                            .opened()
                            .find_map(|r| {
                                r["keys"]
                                    .as_array()?
                                    .iter()
                                    .find(|k| k["id"] == id && k["covered"] == true)
                                    .map(|k| (r, k))
                            })
                            .ok_or(BACKUP_REQUIRED)?;
                        group.push(format!(
                            "{} · {}",
                            key_description(key)?,
                            ring["name"].as_str().ok_or(LOCKED)?
                        ));
                    }
                    lines.push(format!(
                        "• {}\n  {}",
                        e["name"].as_str().ok_or(INVALID)?,
                        group.join("\n  ")
                    ));
                }
                let detail = format!(
                    "{} fichier{}. Vérifiez la liste des clés obligatoires. Chaque original sera supprimé après contrôle de la copie. Le nom reste visible et la suppression ne garantit pas l’effacement physique.\n\n{}",
                    entries.len(),
                    if entries.len() == 1 { "" } else { "s" },
                    lines.join("\n\n")
                );
                prompt(
                    "Remplacer les originaux ?",
                    &detail,
                    Prompt::Replace,
                    &mut pw,
                )?;
            }
            _ => return Err(INVALID),
        }
        let result = self.dispatch(
            Command::Internal(Internal::ExecuteBatch { id: token.into() }),
            paths,
            pw,
            None,
        );
        if result.is_ok() {
            emit(&json!({"kind":"busy","op":mode}));
        }
        result
    }
    fn finish_ring_removal(&mut self, plan: &Value) -> Result<()> {
        let token = plan["token"].as_str().ok_or(INVALID)?;
        let id = plan["id"].as_str().ok_or(INVALID)?;
        let desktop = plan["desktop"].as_bool().ok_or(INVALID)?;
        let opened = plan["opened"].as_bool().ok_or(INVALID)?;
        let code = plan["code"].as_str().ok_or(INVALID)?;
        let active = &self.last["ring"];
        let listed = if desktop { "desktopRings" } else { "rings" };
        check(
            crate::profiles::valid_id(token)
                && crate::profiles::valid_id(id)
                && matches!(code.len(), 12 | 32)
                && id[..code.len()].eq_ignore_ascii_case(code)
                && self.last[listed]
                    .as_array()
                    .is_some_and(|ids| ids.iter().any(|entry| entry == id))
                && opened == self.contains_ring(id, desktop),
            STALE,
        )?;
        let context = if opened {
            check(active["id"] == id && active["desktop"] == desktop, STALE)?;
            let n = active["keys"].as_array().ok_or(INVALID)?.len();
            match n {
                0 => "Ce trousseau est vide.".to_owned(),
                1 => "Une clé locale sera retirée. Sa sauvegarde a été vérifiée.".to_owned(),
                _ => format!(
                    "{n} clés locales seront retirées. Leurs sauvegardes ont été vérifiées."
                ),
            }
        } else {
            "Trousseau verrouillé. Impossible de vérifier son contenu ou ses sauvegardes. En cas de doute, annulez et ouvrez-le d’abord.".into()
        };
        let provider = if desktop { "Linux" } else { "TPM 2.0" };
        let title = format!("Supprimer le trousseau {provider} ?");
        let detail = format!(
            "Suppression définitive des clés locales. Sans sauvegarde de chaque clé requise, vos fichiers resteront illisibles.\n\n{context} Vos documents, profils et exports seront conservés."
        );
        let mut input = Password::new()?;
        let expected = CString::new(code).map_err(|_| INVALID)?;
        let command = match ask_native(
            &title,
            &detail,
            Prompt::RemoveRing,
            &mut input,
            Some(&expected),
        ) {
            Ok(Choice::Confirm) => {
                Command::Internal(Internal::CommitRingRemoval { id: token.into() })
            }
            Err(CANCEL) => Command::Public(Public::Init {}),
            Err(e) => return Err(e),
            _ => return Err(INVALID),
        };
        self.dispatch(command, vec![], input, None)
    }
    fn finish_profile_removal(&mut self, plan: &Value) -> Result<()> {
        let token = plan["token"].as_str().ok_or(INVALID)?;
        let ids = plan["ids"].as_array().ok_or(INVALID)?;
        check(
            crate::profiles::valid_id(token) && (1..=128).contains(&ids.len()),
            INVALID,
        )?;
        let listed = self.last["profiles"].as_array().ok_or(INVALID)?;
        check(self.last["profile"].is_null(), LOCKED)?;
        let mut codes = Vec::new();
        for entry in ids {
            let id = entry.as_str().ok_or(INVALID)?;
            check(
                crate::profiles::valid_id(id) && listed.contains(entry),
                STALE,
            )?;
            let short = &id[..8];
            let duplicate = listed
                .iter()
                .filter_map(Value::as_str)
                .any(|other| other != id && other.starts_with(short));
            let code = if duplicate { id } else { short };
            codes.push(format!("Profil · {}", code.to_ascii_uppercase()));
        }
        let title = if codes.len() == 1 {
            "Supprimer le profil verrouillé ?".into()
        } else {
            format!("Supprimer {} profils verrouillés ?", codes.len())
        };
        let mut pw = Password::new()?;
        let detail = format!(
            "Le classement et les informations de récupération locales seront perdus. Seul un export .kprofile existant permettra de retrouver le classement. Vos documents, trousseaux, clés et sauvegardes resteront intacts.\n\n{}",
            codes.join("\n")
        );
        let command = match prompt(&title, &detail, Prompt::RemoveProfiles, &mut pw) {
            Ok(()) => Command::Internal(Internal::CommitProfileRemoval { id: token.into() }),
            // Drop pinned descriptors immediately when the user declines.
            Err(CANCEL) => Command::Public(Public::Init {}),
            Err(e) => return Err(e),
        };
        self.dispatch(command, vec![], pw, None)
    }
    fn report_network(&mut self) {
        let Some(report) = self.network.refresh(unsafe { gcd_authorizing() } != 0) else {
            return;
        };
        let detail = format!("{}\n\n{}", report.lines.join("\n"), report.scope);
        if let (Ok(label), Ok(detail)) = (CString::new(report.label), CString::new(detail)) {
            unsafe {
                gcd_header_network(report.level as i32, label.as_ptr(), detail.as_ptr());
            }
        }
        emit(&json!({"kind":"network","report":report}));
    }
    fn terminate(&mut self, message: &str) {
        self.pending = None;
        self.closed = true;
        self.last = Value::Null;
        let _ = self.socket.shutdown(std::net::Shutdown::Both);
        let _ = self.child.kill();
        self.network.engine_stopped();
        self.report_network();
        emit(&json!({"kind":"fatal","message": message}));
    }
    fn poll(&mut self) {
        if self.closed {
            let _ = self.child.try_wait();
            return;
        }
        if !self.ready {
            return;
        }
        if (self.locking && self.last_event.elapsed().as_secs() > 10)
            || (self.busy && self.last_event.elapsed().as_secs() > 120)
        {
            self.terminate("Le moteur ne répond plus. La session a été arrêtée par sécurité.");
            return;
        }
        loop {
            match self.rx.try_recv() {
                Ok(bytes) => {
                    let Ok(mut v) = serde_json::from_slice::<Value>(&bytes) else {
                        self.terminate("Réponse du moteur illisible.");
                        return;
                    };
                    if v["kind"] == "clipboardCleared" {
                        // This event acknowledges no command and cannot renew
                        // activity or the watchdog. Project only its revision.
                        if !self.locking && v["revision"].as_u64() == Some(self.revision) {
                            emit(&json!({"kind":"clipboardCleared", "revision":self.revision}));
                        }
                        continue;
                    }
                    if !matches!(
                        v["kind"].as_str(),
                        Some("item" | "progress" | "fatal" | "state")
                    ) {
                        self.terminate("Événement du moteur inconnu.");
                        return;
                    }
                    if self.locking
                        && v["kind"] != "fatal"
                        && (v["kind"] != "state"
                            || v["lockAck"] != true
                            || (!self.pausing && v["sessionPhase"] == "suspended"))
                    {
                        continue;
                    }
                    if v["kind"] == "state"
                        && (!v["revision"].as_u64().is_some_and(|n| n > self.revision)
                            || (v["lockAck"] == true || v["sessionPhase"] == "suspended")
                                && !revoked_state(&v))
                    {
                        self.terminate("État de session incohérent.");
                        return;
                    }
                    self.last_event = std::time::Instant::now();
                    // A responsive renderer may remain open indefinitely.
                    // Heartbeats never reach GTK's activity timer or WebKit.
                    if v["kind"] == "progress" {
                        if v["phase"] == "viewerHeartbeat" {
                            continue;
                        }
                        // Only the isolated renderer handshake permits an
                        // idle pause while the engine is busy.
                        if v["phase"] == "view" {
                            self.viewing = true;
                        }
                    }
                    self.network.observe(&v);
                    let plan = v
                        .as_object_mut()
                        .and_then(|o| o.remove("batch"))
                        .unwrap_or_default();
                    let removal = v
                        .as_object_mut()
                        .and_then(|o| o.remove("profileRemoval"))
                        .unwrap_or_default();
                    let ring_removal = v
                        .as_object_mut()
                        .and_then(|o| o.remove("ringRemoval"))
                        .unwrap_or_default();
                    if v["kind"] == "state" {
                        unsafe {
                            gcd_session(
                                i32::from(v["sessionPhase"] == "suspended"),
                                v["sessionDeadline"].as_u64().unwrap_or_default(),
                            )
                        };
                    }
                    project_event(&mut v);
                    if v["kind"] == "state" {
                        self.revision = v["revision"].as_u64().unwrap_or(self.revision);
                        self.busy = false;
                        self.viewing = false;
                        if let Some(reason) = self.lock_message.take()
                            && v["lockAck"] == true
                            && v["sessionPhase"] == "locked"
                            && v["error"] == false
                        {
                            v["message"] = reason.into();
                        }
                        self.locking = false;
                        self.pausing = false;
                        // The shell needs catalog metadata for native prompts only.
                        self.last = json!({"sessionPhase":v["sessionPhase"],"resumeReady":v["resumeReady"],"ring":v["ring"],"otherRings":v["otherRings"], "rings":v["rings"], "epoch":v["work"]["epoch"],
                                "desktopRings":v["desktopRings"],"profile":v["profile"], "profiles":v["profiles"]});
                        let pending = self.pending.take();
                        if let Some(pending) = pending {
                            if v["error"] == false
                                && v["fault"].is_null()
                                && v["lockAck"] != true
                                && plan.is_null()
                                && removal.is_null()
                                && ring_removal.is_null()
                            {
                                // Re-enter the normal validation path once. Further restricted
                                // rings get their own prompt. Never replay after a cancellation.
                                match pending
                                    .take(&self.last, self.revision)
                                    .and_then(|intent| self.request(intent, None))
                                {
                                    Ok(()) => continue,
                                    Err(CANCEL) => v["message"] = "".into(),
                                    Err(e) => {
                                        v["error"] = true.into();
                                        v["message"] = e.0.into();
                                        v["fault"] = json!(e.fault());
                                    }
                                }
                            }
                        } else if (!plan.is_null() || !removal.is_null() || !ring_removal.is_null())
                            && v["error"] != true
                        {
                            let outcome =
                                match (plan.is_null(), removal.is_null(), ring_removal.is_null()) {
                                    (false, true, true) => self.finish_batch(&plan),
                                    (true, false, true) => self.finish_profile_removal(&removal),
                                    (true, true, false) => self.finish_ring_removal(&ring_removal),
                                    _ => Err(INVALID),
                                };
                            match outcome {
                                Ok(()) => continue,
                                Err(e) if e == CANCEL => {}
                                Err(e) => {
                                    v["error"] = true.into();
                                    v["message"] = e.0.into();
                                    v["fault"] = serde_json::json!(e.fault());
                                }
                            }
                        }
                        self.browser.revision = self.revision;
                    }
                    if v["kind"] == "fatal" {
                        self.terminate(v["message"].as_str().unwrap_or("Le moteur s’est arrêté."));
                        return;
                    }
                    emit(&v);
                }
                Err(TryRecvError::Disconnected) => {
                    self.terminate("Le moteur s’est arrêté de façon inattendue.");
                    return;
                }
                Err(TryRecvError::Empty) => {
                    self.report_network();
                    return;
                }
            }
        }
    }
}
#[unsafe(no_mangle)]
extern "C" fn gcd_activity(at: u64) {
    INPUT.with(|slot| {
        if let Some(socket) = slot.borrow_mut().as_mut() {
            let mut frame = b"activity:".to_vec();
            frame.extend(at.to_be_bytes());
            if ipc::send(socket, &frame).is_err() {
                let _ = socket.shutdown(std::net::Shutdown::Both);
            }
        }
    })
}
#[unsafe(no_mangle)]
extern "C" fn gcd_idle() {
    CLIENT.with(|x| {
        if let Ok(mut c) = x.try_borrow_mut()
            && let Some(c) = c.as_mut()
            && !c.closed
            && !c.locking
            && c.request(Public::Suspend {}, None).is_err()
        {
            c.lock_message = Some(c.inactivity_message());
            let _ = c.request(Public::Lock {}, None);
        }
    })
}
#[unsafe(no_mangle)]
extern "C" fn gcd_tick() {
    CLIENT.with(|x| {
        if let Ok(mut c) = x.try_borrow_mut()
            && let Some(c) = c.as_mut()
        {
            c.poll()
        }
    })
}
#[unsafe(no_mangle)]
extern "C" fn gcd_request(raw: *const c_char, drop: *const *const c_char) {
    let result = (|| -> Result<()> {
        let body = unsafe { CStr::from_ptr(raw) }.to_bytes();
        check(body.len() <= abi::INTENT_MAX as usize, INVALID)?;
        let native_lock = body == br#"{"op":"lock"}"#;
        let intent = if native_lock || !drop.is_null() {
            None
        } else {
            Some(serde_json::from_slice::<Intent>(body)?)
        };
        let files = if drop.is_null() {
            None
        } else {
            Some(paths(drop)?)
        };
        CLIENT.with(|x| {
            let mut slot = x.try_borrow_mut().map_err(|_| CANCEL)?;
            let c = slot.as_mut().ok_or(LOCKED)?;
            let public = if let Some(intent) = intent {
                c.browser.accept(&intent)?;
                intent.action
            } else if native_lock {
                Public::Lock {}
            } else {
                Public::Add {}
            };
            c.request(public, files)
        })
    })();
    if let Err(e) = result {
        emit(
            &json!({"kind":"notice","message":if e==CANCEL{""}else{e.0},"error":e!=CANCEL,"fault":e.fault()}),
        )
    }
}
pub fn start() -> Result<()> {
    let html =
        CString::new(include_str!("../dist/gen-cypher-desktop.html")).map_err(|_| INVALID)?;
    let network = crate::isolation::desktop().inspect_err(|_| unsafe { gcd_network_error() })?;
    let (child, socket) = ipc::process("--engine")?;
    // The client owns this descriptor throughout gcd_run. GTK watches
    // hangups even during nested dialogs, without consuming any IPC frames.
    let engine_fd = socket.as_raw_fd();
    socket.set_write_timeout(Some(std::time::Duration::from_secs(2)))?;
    let (tx, rx) = mpsc::sync_channel(64);
    let mut stream = socket.try_clone()?;
    let input = socket.try_clone()?;
    INPUT.with(|slot| *slot.borrow_mut() = Some(input));
    std::thread::spawn(move || {
        while let Ok(data) = ipc::read_event(&mut stream) {
            if tx.send(data).is_err() {
                break;
            }
        }
    });
    CLIENT.with(|x| {
        *x.borrow_mut() = Some(Client {
            network,
            socket,
            rx,
            last: Value::Null,
            busy: false,
            viewing: false,
            lock_message: None,
            locking: false,
            pausing: false,
            closed: false,
            ready: false,
            pending: None,
            browser: BrowserCursor::default(),
            revision: 0,
            last_event: std::time::Instant::now(),
            child,
        })
    });
    let code = unsafe { gcd_run(html.as_ptr(), engine_fd) };
    INPUT.with(|slot| slot.borrow_mut().take());
    CLIENT.with(|x| {
        if let Some(mut c) = x.borrow_mut().take() {
            // End requests immediately. The reader can still drain a final
            // lock acknowledgement while the engine drops its vaults.
            let _ = c.socket.shutdown(std::net::Shutdown::Write);
            ipc::reap(&mut c.child, std::time::Duration::from_secs(1));
        }
    });
    check(code == 0, Error("Impossible d’ouvrir l’interface GTK."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancellation_belongs_to_the_current_visible_operation_but_lock_always_wins() {
        let mut browser = BrowserCursor {
            revision: 3,
            serial: 7,
        };
        let mut cancel = Intent {
            revision: 3,
            request_id: 8,
            action: Public::Cancel {},
        };
        assert_eq!(browser.accept(&cancel), Ok(()));
        assert_eq!(browser.accept(&cancel), Err(STALE));
        browser.revision = 5;
        cancel.request_id = 9;
        assert_eq!(browser.accept(&cancel), Err(STALE));
        assert_eq!(
            browser.accept(&Intent {
                revision: 0,
                request_id: 1,
                action: Public::Lock {}
            }),
            Ok(())
        );
        assert_eq!(browser.serial, 8);
    }

    #[test]
    fn native_bundle_prompt_uses_the_actual_destination_and_never_follows_a_link() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("backup.kring");
        assert_eq!(existing_bundle(&file), Ok(None));
        std::fs::write(&file, b"KRYKEY01").unwrap();
        assert_eq!(existing_bundle(&file), Err(BUNDLE_TARGET));
        std::fs::write(&file, b"KRYRNG01").unwrap();
        assert!(existing_bundle(&file).unwrap().is_some());
        let link = d.path().join("link.kring");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert_eq!(existing_bundle(&link), Err(BUNDLE_TARGET));
        std::fs::hard_link(&file, d.path().join("other")).unwrap();
        assert_eq!(existing_bundle(&file), Err(BUNDLE_TARGET));
    }

    #[test]
    fn native_profile_prompt_uses_format_and_rejects_unknown_or_truncated_headers() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("backup.kprofile");
        for (tag, result) in [
            (b"KRYPBK01".as_slice(), Ok(false)),
            (b"KRYPBK02", Ok(true)),
            (b"KRYPBK0", Err(INVALID)),
            (b"KRYPBK03", Err(INVALID)),
            (b"KRYPRF01", Err(INVALID)),
        ] {
            std::fs::write(&file, tag).unwrap();
            assert_eq!(backup_pattern_kind(&file), result);
        }
    }

    #[test]
    fn native_unlock_shows_only_a_listed_id_for_the_requested_provider() {
        let id = "e38c40403b424f7dbda62dfa219b93c1";
        let state = json!({"desktopRings":[id],"rings":[]});
        let text = ring_description(&state, id, true).unwrap();
        assert!(text.starts_with("Trousseau E38C 4040 3B42\n"));
        assert!(!text.contains("4f7d"));
        assert_eq!(ring_description(&state, id, false), Err(INVALID));
        assert_eq!(ring_description(&Value::Null, id, true), Err(INVALID));
        assert_eq!(ring_description(&state, "abc", true), Err(INVALID));
    }

    #[test]
    fn lock_requires_a_fully_empty_workspace() {
        let v = json!({"key":"","files":[],"work":{"epoch":"","common":[],"added":[]},"sessionPhase":"locked","resumeReady":false});
        assert!(revoked_state(&v));
        for (field, value) in [
            ("sessionPhase", json!("unlocked")),
            ("resumeReady", json!(true)),
            ("sessionDeadline", json!(42)),
            ("resumeAttempts", json!(3)),
        ] {
            let mut stale = v.clone();
            stale[field] = value;
            assert!(!revoked_state(&stale));
        }
        let mut paused = v.clone();
        paused["sessionPhase"] = "suspended".into();
        paused["sessionDeadline"] = 3600.into();
        paused["resumeSeconds"] = 1500.into();
        paused["resumeAttempts"] = 3.into();
        for field in ["rings", "desktopRings", "ringColors", "profiles"] {
            paused[field] = json!([]);
        }
        assert!(revoked_state(&paused));
        for (field, value) in [
            ("sessionDeadline", 0),
            ("resumeSeconds", abi::FULL_IDLE_SECONDS + 1),
            ("resumeAttempts", 0),
            ("resumeAttempts", abi::RESUME_ATTEMPTS + 1),
        ] {
            let mut stale = paused.clone();
            stale[field] = value.into();
            assert!(!revoked_state(&stale));
        }
        for field in ["rings", "desktopRings", "ringColors", "profiles"] {
            let mut leak = paused.clone();
            leak[field] = json!(["previous"]);
            assert!(!revoked_state(&leak));
        }
        let mut extra = v.clone();
        extra["otherRings"] = json!([{"id":"stale"}]);
        assert!(!revoked_state(&extra));
        extra = v.clone();
        extra["clipboardMs"] = 1.into();
        assert!(!revoked_state(&extra));
        for ptr in [
            "/files",
            "/key",
            "/work/added",
            "/work/epoch",
            "/work/common",
        ] {
            let mut stale = v.clone();
            *stale.pointer_mut(ptr).unwrap() = json!(["previous"]);
            assert!(!revoked_state(&stale));
        }
        for field in ["profile", "ring", "batch", "backupTest"] {
            let mut stale = v.clone();
            stale[field] = json!({"id":"previous"});
            assert!(!revoked_state(&stale));
        }
    }

    #[test]
    fn public_events_exclude_engine_only_fields() {
        for kind in ["state", "progress", "item", "fatal", "unknown"] {
            let mut value = json!({
                "kind":kind, "revision":7, "id":"public", "batch":{"token":"private"}, "profileRemoval":{"token":"private"},
                "secret":"private","path":"private","networkVerified":true,
                "localDescriptors":true, "viewerIsolationFailed":true, "workers":5
            });
            project_event(&mut value);
            let expected = match kind {
                "state" => json!({"kind":kind,"revision":7}),
                "progress" | "item" => json!({"kind":kind,"id":"public"}),
                "fatal" => json!({"kind":kind}),
                _ => json!({}),
            };
            assert_eq!(value, expected);
        }
    }
}
