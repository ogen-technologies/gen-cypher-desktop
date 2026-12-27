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
    os::unix::net::UnixStream,
    sync::mpsc::{self, Receiver, TryRecvError},
};
unsafe extern "C" {
    fn gcd_pattern(create: i32, label: *const c_char, page: *mut u8) -> i32;
    fn gcd_request_tpm() -> i32;
    fn gcd_pending_lock() -> i32;
    fn gcd_authorizing() -> i32;
    fn gcd_network_error();
    fn gcd_header_network(level: i32, label: *const c_char, detail: *const c_char);
    fn gcd_run(html: *const c_char) -> i32;
    fn gcd_emit(json: *const c_char, locked: i32, busy: i32, activity: i32);
    fn gcd_prompt(title: *const c_char, detail: *const c_char, kind: i32, buffer: *mut u8) -> i32;
    fn gcd_pick(kind: i32, filename: *const c_char) -> *mut *const c_char;
    fn g_strfreev(paths: *mut *const c_char);
}
fn emit(value: &Value) {
    if let Ok(s) = CString::new(value.to_string()) {
        let (locked, busy, activity) = match value["kind"].as_str() {
            Some("state") => (
                i32::from(
                    value["ring"].is_null()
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
    Replace = abi::PROMPT_REPLACE,
}
enum Choice {
    Confirm,
    BackupFirst,
}
fn ask(title: &str, detail: &str, kind: Prompt, pw: &mut Password) -> Result<Choice> {
    let t = CString::new(title).map_err(|_| INVALID)?;
    let d = CString::new(detail).map_err(|_| INVALID)?;
    match unsafe {
        gcd_prompt(
            t.as_ptr(),
            d.as_ptr(),
            kind as i32,
            pw.buffer().as_mut_ptr(),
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
        "Saisissez le mot de passe associé au TPM de cet ordinateur."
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
fn pattern(create: bool, id: &str, pw: &mut Password) -> Result<()> {
    let identity = if id.is_empty() {
        "Nouveau profil · Trousseau Linux".into()
    } else {
        check(crate::profiles::valid_id(id), INVALID)?;
        format!("Profil · {}", id[..8].to_ascii_uppercase())
    };
    let label = CString::new(identity).map_err(|_| INVALID)?;
    check(
        unsafe { gcd_pattern(create.into(), label.as_ptr(), pw.buffer().as_mut_ptr()) } == 1,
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
#[path = "projection.rs"]
mod projection;
use projection::project_event;

fn revoked_state(v: &Value) -> bool {
    v["ring"].is_null()
        && v["profile"].is_null()
        && v["batch"].is_null()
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
    locking: bool,
    closed: bool,
    ready: bool,
    browser: BrowserCursor,
    revision: u64,
    last_event: std::time::Instant,
    child: std::process::Child,
}
thread_local! {static CLIENT:RefCell<Option<Client>>=const{RefCell::new(None)};}
impl Client {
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
            return if self.busy && !self.locking {
                ipc::send(&mut self.socket, b"cancel")
            } else {
                Ok(())
            };
        }
        // Revocation must remain possible when memory for a password cannot be locked.
        if op == "lock" {
            if self.locking {
                return Ok(());
            }
            self.locking = true;
            self.last_event = std::time::Instant::now();
            self.last = Value::Null;
            emit(&json!({"kind":"locking"}));
            if ipc::send(&mut self.socket, b"lock").is_err() {
                let _ = self.socket.shutdown(std::net::Shutdown::Both);
                let _ = self.child.kill();
                return Err(LOCKED);
            }
            return Ok(());
        }
        if self.locking || self.busy {
            return Err(Error("Une opération est déjà en cours."));
        }
        action.validate()?;
        if !action.profile.is_empty() {
            check(self.last["profile"]["id"] == action.profile, LOCKED)?;
        }
        let mut pw = Password::new()?;
        let mut files = vec![];
        let mut extra = None;
        match op {
            "init" | "add" | "select" | "rename" | "remove" | "clear" | "session" | "generate"
            | "resolveKeys" | "assignKeys" | "prepareBatch" => {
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
            "openDesktop" | "open" => {
                let desktop = op == "openDesktop";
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
            "profileNew" => pattern(true, "", &mut pw)?,
            "profileOpen" => pattern(false, &action.id, &mut pw)?,
            "profilePattern" => pattern(false, &action.profile, &mut pw)?,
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
                pattern(false, &action.profile, &mut pw)?;
            }
            "profileImport" => {
                files = pick(abi::PICK_OPEN_PROFILE, c"")?;
                prompt(
                    "Restaurer un profil",
                    "Entrez le mot de passe de l’export .kprofile. Vous définirez ensuite un nouveau schéma. Reliez les fichiers après restauration.",
                    Prompt::Unlock,
                    &mut pw,
                )?;
            }
            "profileBackup" => {
                files = pick(abi::PICK_SAVE_PROFILE, c"bibliotheque.kprofile")?;
                let dest = files.first_mut().ok_or(CANCEL)?;
                if !dest.ends_with(".kprofile") {
                    dest.push_str(".kprofile");
                }
                prompt(
                    "Protéger le profil",
                    "Cet export contient le classement, les noms et les identifiants des clés associées. Les fichiers, leurs chemins et les clés sont exclus. Choisissez une phrase secrète indépendante de 12 caractères minimum.",
                    Prompt::NewPassword,
                    &mut pw,
                )?;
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
            "testBackup" => {
                files = pick(abi::PICK_TEST, c"")?;
                prompt(
                    "Tester ma sauvegarde",
                    "Entrez le mot de passe de l’export. La restauration de contrôle a lieu en mémoire dans une session séparée.",
                    Prompt::Unlock,
                    &mut pw,
                )?;
            }
            "import" => {
                files = pick(abi::PICK_IMPORT, c"")?;
                prompt(
                    "Importer une sauvegarde",
                    "Utilisez le mot de passe de l’export .kring ou .kkey.",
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
                let key = self.key(&action.id).ok_or(LOCKED)?;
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
                        "{target}\n\nRéférences connues du profil ouvert · {count} {examples}\n\nLes autres profils et les fichiers non classés ne sont pas recensés. La perte d’une clé obligatoire rend les fichiers concernés irrécupérables."
                    ),
                    Prompt::DeleteBackup,
                    &mut pw,
                )?;
                if matches!(decision, Choice::BackupFirst) {
                    return self.request(Public::Export { id: action.id }, None);
                }
            }
            _ => return Err(INVALID),
        }
        let command = Command::Public(command);
        if command.two_secrets() {
            let mut secret = Password::new()?;
            pattern(true, &action.profile, &mut secret)?;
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
                        let key = self.key(id).ok_or(LOCKED)?;
                        check(key["covered"] == true, BACKUP_REQUIRED)?;
                        group.push(key_description(key)?);
                    }
                    lines.push(format!(
                        "• {}\n  {}",
                        e["name"].as_str().ok_or(INVALID)?,
                        group.join("\n  ")
                    ));
                }
                let detail = format!(
                    "{} fichier(s). Vérifiez la liste des clés obligatoires. Chaque original sera supprimé après contrôle de la copie. Le nom reste visible et la suppression ne garantit pas l’effacement physique.\n\n{}",
                    entries.len(),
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
                    if !matches!(
                        v["kind"].as_str(),
                        Some("item" | "progress" | "fatal" | "state")
                    ) {
                        self.terminate("Événement du moteur inconnu.");
                        return;
                    }
                    if self.locking
                        && v["kind"] != "fatal"
                        && (v["kind"] != "state" || v["lockAck"] != true)
                    {
                        continue;
                    }
                    if v["kind"] == "state"
                        && (!v["revision"].as_u64().is_some_and(|n| n > self.revision)
                            || v["lockAck"] == true && !revoked_state(&v))
                    {
                        self.terminate("État de session incohérent.");
                        return;
                    }
                    self.last_event = std::time::Instant::now();
                    // A responsive renderer may remain open indefinitely.
                    // Heartbeats never reach GTK's activity timer or WebKit.
                    if v["kind"] == "progress" && v["phase"] == "viewerHeartbeat" {
                        continue;
                    }
                    self.network.observe(&v);
                    let plan = v
                        .as_object_mut()
                        .and_then(|o| o.remove("batch"))
                        .unwrap_or_default();
                    project_event(&mut v);
                    if v["kind"] == "state" {
                        self.revision = v["revision"].as_u64().unwrap_or(self.revision);
                        self.busy = false;
                        self.locking = false;
                        // The shell needs catalog metadata for native prompts only.
                        self.last = json!({"ring":v["ring"], "rings":v["rings"],
                                "desktopRings":v["desktopRings"],"profile":v["profile"]});
                        if !plan.is_null() && v["error"] != true {
                            match self.finish_batch(&plan) {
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
    let network = crate::isolation::desktop().inspect_err(|_| unsafe { gcd_network_error() })?;
    let (child, socket) = ipc::process("--engine")?;
    socket.set_write_timeout(Some(std::time::Duration::from_secs(2)))?;
    let (tx, rx) = mpsc::sync_channel(64);
    let mut stream = socket.try_clone()?;
    std::thread::spawn(move || {
        while let Ok(data) = ipc::read(&mut stream) {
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
            locking: false,
            closed: false,
            ready: false,
            browser: BrowserCursor::default(),
            revision: 0,
            last_event: std::time::Instant::now(),
            child,
        })
    });
    let html =
        CString::new(include_str!("../dist/gen-cypher-desktop.html")).map_err(|_| INVALID)?;
    let code = unsafe { gcd_run(html.as_ptr()) };
    CLIENT.with(|x| {
        if let Some(c) = x.borrow_mut().take() {
            let _ = c.socket.shutdown(std::net::Shutdown::Both);
            let mut child = c.child;
            for _ in 0..50 {
                if child.try_wait().ok().flatten().is_some() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let _ = child.kill();
            let _ = child.wait();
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
        let v = json!({"key":"","files":[],"work":{"epoch":"","common":[],"added":[]}});
        assert!(revoked_state(&v));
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
                "kind":kind, "revision":7, "id":"public", "batch":{"token":"private"},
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
