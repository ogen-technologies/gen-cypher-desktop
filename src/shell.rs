//! The WebView can send intentions only. Paths, dialogs and passwords are
//! exclusively managed by native code on the main GTK thread.
use crate::{
    error::*,
    ipc::{self, Action, Password, Request},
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
                i32::from(value["ring"].is_null() && value["profile"].is_null()),
                0,
                0,
            ),
            Some("busy") => (-1, 1, 0),
            Some("progress") => (-1, -1, 1),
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
    Confirm,
    Unlock,
    NewPassword,
    ReplaceUnsaved,
    ReplaceSaved,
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
        2 if matches!(kind, Prompt::ReplaceUnsaved) => Ok(Choice::BackupFirst),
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
struct Client {
    network: crate::isolation::Network,
    socket: UnixStream,
    rx: Receiver<Vec<u8>>,
    last: Value,
    busy: bool,
    locking: bool,
    closed: bool,
    ready: bool,
}
thread_local! {static CLIENT:RefCell<Option<Client>>=const{RefCell::new(None)};}
impl Client {
    fn key(&self, id: &str) -> Option<&Value> {
        self.last["ring"]["keys"]
            .as_array()?
            .iter()
            .find(|k| k["id"] == id)
    }
    fn request(&mut self, action: Action, dropped: Option<Vec<String>>) -> Result<()> {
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
            self.last = Value::Null;
            emit(&json!({"kind":"locking"}));
            if ipc::send(&mut self.socket, b"lock").is_err() {
                let _ = self.socket.shutdown(std::net::Shutdown::Both);
                return Err(LOCKED);
            }
            return Ok(());
        }
        if self.locking || self.busy {
            return Err(Error("Une opération est déjà en cours."));
        }
        check(
            action.id.len() <= 64
                && action.name.len() <= 256
                && action.profile.len() <= 32
                && action.ids.len() <= 512
                && action.ids.iter().all(|id| id.len() <= 32),
            INVALID,
        )?;
        if !action.profile.is_empty() {
            check(self.last["profile"]["id"] == action.profile, LOCKED)?;
        }
        let mut pw = Password::new()?;
        let mut files = vec![];
        let mut extra = None;
        match op {
            "init" | "add" | "select" | "rename" | "remove" | "clear" | "session" | "generate"
            | "preview" => {
                if op == "add" {
                    files = match dropped {
                        Some(v) => v,
                        None => pick(0, c"")?,
                    };
                }
            }
            "tpmAccess" => {
                check(
                    crate::device::tpm_status() == "permission",
                    Error("Vérifiez à nouveau l’état du TPM."),
                )?;
                prompt(
                    "Autoriser l’accès au TPM ?",
                    "Le service système externe demandera une autorisation d’administration pour ajouter votre compte au groupe tss. Tous les programmes de votre compte pourront communiquer avec le TPM après reconnexion. Cette opération ne réinitialise pas le TPM.",
                    Prompt::Confirm,
                    &mut pw,
                )?;
                match unsafe { gcd_request_tpm() } {
                    1 => {
                        self.report_network();
                        return Ok(());
                    }
                    2 => {
                        return Err(Error(
                            "Compte déjà membre de tss. Fermez puis rouvrez votre session Linux. Si le refus persiste, contactez l’administration du poste.",
                        ));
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
            "openDesktop" => prompt(
                "Ouvrir le trousseau Linux",
                "Utilisez votre phrase secrète et le trousseau de connexion de ce compte Linux.",
                Prompt::Unlock,
                &mut pw,
            )?,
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
                files = pick(6, c"")?;
                prompt(
                    "Restaurer la bibliothèque",
                    "Entrez le mot de passe de l’export .kprofile. Vous définirez ensuite un nouveau schéma. Reliez les fichiers après restauration.",
                    Prompt::Unlock,
                    &mut pw,
                )?;
            }
            "profileBackup" => {
                files = pick(5, c"bibliotheque.kprofile")?;
                let dest = files.first_mut().ok_or(CANCEL)?;
                if !dest.ends_with(".kprofile") {
                    dest.push_str(".kprofile");
                }
                prompt(
                    "Protéger la bibliothèque",
                    "Cet export contient le classement et les noms. Les fichiers, leurs chemins et les clés sont exclus. Choisissez une phrase secrète indépendante de 12 caractères minimum.",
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
                "Retirer de la bibliothèque ?",
                "Vous retirerez les références sélectionnées du profil. Les fichiers resteront à leur emplacement.",
                Prompt::Confirm,
                &mut pw,
            )?,
            "libraryAdd" | "libraryRelink" => files = pick(0, c"")?,
            "libraryPreview" => {}
            "libraryLink" => files = pick(4, c"")?,
            "libraryLoad" | "librarySave" | "libraryMove" | "groupNew" | "groupRename"
            | "profileRename" => {}
            "new" => prompt(
                "Créer le trousseau",
                "Ce mot de passe et le TPM de cet ordinateur seront nécessaires. Conservez une sauvegarde indépendante.",
                Prompt::NewPassword,
                &mut pw,
            )?,
            "open" => prompt(
                "Déverrouiller le trousseau",
                "Saisissez le mot de passe associé au TPM de cet ordinateur.",
                Prompt::Unlock,
                &mut pw,
            )?,
            "import" => {
                files = pick(1, c"")?;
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
                files = pick(3, name)?;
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
                prompt(
                    "Retirer définitivement cette clé ?",
                    &format!(
                        "{target}\n\nCette clé sera supprimée du trousseau. Sans sauvegarde, les fichiers associés seront irrécupérables."
                    ),
                    Prompt::Confirm,
                    &mut pw,
                )?;
            }
            "copy" | "restore" => {
                files = pick(2, c"")?;
            }
            "replace" => {
                let key = self
                    .key(self.last["key"].as_str().ok_or(LOCKED)?)
                    .ok_or(LOCKED)?;
                let list = self.last["files"]
                    .as_array()
                    .ok_or(INVALID)?
                    .iter()
                    .filter(|v| v["encrypted"] == false && v["status"] != "done")
                    .filter_map(|v| v["name"].as_str())
                    .collect::<Vec<_>>();
                check(!list.is_empty(), INVALID)?;
                let saved = key["saved"] == true;
                let warning = if saved {
                    ""
                } else if self.last["ring"]["id"] == "temp" {
                    "\n\nCette clé temporaire n’a jamais été exportée. La fermeture ou le verrouillage, y compris après 5 minutes d’inactivité, la détruira. Sans elle, les fichiers seront perdus. Exportez-la puis relancez le chiffrement."
                } else {
                    "\n\nCette clé n’a pas de sauvegarde vérifiée. Si elle est perdue, ces fichiers seront irrécupérables. Exportez-la puis relancez le chiffrement."
                };
                let detail = format!(
                    "{}\n\nAprès vérification, chaque original sera remplacé par sa version .gcypher. Cette action est irréversible.{}\n\n{} {}\n{}",
                    key_description(key)?,
                    warning,
                    list.len(),
                    if list.len() == 1 {
                        "fichier sélectionné"
                    } else {
                        "fichiers sélectionnés"
                    },
                    list.join("\n")
                );
                let kind = if saved {
                    Prompt::ReplaceSaved
                } else {
                    Prompt::ReplaceUnsaved
                };
                if let Choice::BackupFirst =
                    ask("Remplacer les originaux ?", &detail, kind, &mut pw)?
                {
                    // A backup is its own operation. It grants no consent to replace files later.
                    drop(pw);
                    return self.request(
                        Action {
                            op: "export".into(),
                            id: key["id"].as_str().ok_or(LOCKED)?.into(),
                            ..Default::default()
                        },
                        None,
                    );
                }
            }
            _ => return Err(INVALID),
        }
        if action.two_secrets() {
            let mut secret = Password::new()?;
            pattern(true, &action.profile, &mut secret)?;
            extra = Some(secret);
        }
        let req = Request {
            action,
            paths: files,
        };
        ipc::send(&mut self.socket, &serde_json::to_vec(&req)?)?;
        self.socket.write_all(pw.buffer())?;
        if let Some(mut extra) = extra {
            self.socket.write_all(extra.buffer())?;
        }
        self.busy = true;
        emit(&json!({"kind":"busy","op":req.action.op}));
        Ok(())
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
    fn poll(&mut self) {
        if self.closed || !self.ready {
            return;
        }
        loop {
            match self.rx.try_recv() {
                Ok(bytes) => {
                    if let Ok(v) = serde_json::from_slice::<Value>(&bytes) {
                        if self.locking
                            && v["kind"] != "fatal"
                            && (v["kind"] != "state"
                                || !v["ring"].is_null()
                                || !v["profile"].is_null()
                                || v["lockAck"] != true)
                        {
                            continue;
                        }
                        self.network.observe(&v);
                        if v["kind"] == "state" {
                            self.busy = false;
                            self.locking = false;
                            self.last = v.clone();
                        }
                        if v["kind"] == "fatal" {
                            self.closed = true;
                            self.last = Value::Null;
                            self.report_network();
                            emit(&v);
                            return;
                        }
                        emit(&v);
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    self.closed = true;
                    self.last = Value::Null;
                    self.network.engine_stopped();
                    self.report_network();
                    emit(
                        &json!({"kind":"fatal","message":"Le moteur s’est arrêté. Fermez puis relancez Gen-Cypher Desktop."}),
                    );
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
        check(body.len() <= 32768, INVALID)?;
        let a = serde_json::from_slice::<Action>(body)?;
        let files = if drop.is_null() {
            None
        } else {
            Some(paths(drop)?)
        };
        CLIENT.with(|x| {
            x.try_borrow_mut()
                .map_err(|_| CANCEL)?
                .as_mut()
                .ok_or(LOCKED)?
                .request(a, files)
        })
    })();
    if let Err(e) = result {
        emit(&json!({"kind":"notice","message":if e==CANCEL{""}else{e.0},"error":e!=CANCEL}))
    }
}
pub fn start() -> Result<()> {
    let network = crate::isolation::desktop().inspect_err(|_| unsafe { gcd_network_error() })?;
    let (mut child, socket) = ipc::process("--engine")?;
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
        })
    });
    let html =
        CString::new(include_str!("../dist/gen-cypher-desktop.html")).map_err(|_| INVALID)?;
    let code = unsafe { gcd_run(html.as_ptr()) };
    CLIENT.with(|x| {
        if let Some(c) = x.borrow_mut().take() {
            let _ = c.socket.shutdown(std::net::Shutdown::Both);
        }
    });
    let _ = child.wait();
    check(code == 0, Error("Impossible d’ouvrir l’interface GTK."))
}
