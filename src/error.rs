use std::io;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Error(pub &'static str);
pub type Result<T> = std::result::Result<T, Error>;
pub const INVALID: Error = Error("Format invalide ou version non prise en charge.");
pub const AUTH: Error = Error("Clé ou mot de passe incorrect, ou données endommagées.");
pub const LOCKED: Error = Error("Trousseau ou contexte indisponible. Vérifiez la session active.");
pub const CHANGED: Error = Error("Le fichier a changé. Opération interrompue.");
pub const CANCEL: Error = Error("Opération annulée.");
pub const LIMIT: Error = Error("Limite de taille ou de ressources atteinte.");
pub const TPM: Error = Error(
    "TPM indisponible, autorisation refusée ou mot de passe incorrect. Vérifiez le TPM avant de réessayer.",
);
pub const COLLISION: Error = Error("La destination existe déjà. Aucun écrasement.");
pub fn check(ok: bool, problem: Error) -> Result<()> {
    if ok { Ok(()) } else { Err(problem) }
}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::AlreadyExists => COLLISION,
            io::ErrorKind::UnexpectedEof => INVALID,
            io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => PERMISSION,
            io::ErrorKind::NotFound => NOT_FOUND,
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => NO_SPACE,
            _ => Error("Erreur de lecture ou d’écriture. Vérifiez le support et les permissions."),
        }
    }
}
impl From<gen_cypher::Error> for Error {
    fn from(e: gen_cypher::Error) -> Self {
        match e {
            gen_cypher::Error::Io(e) => e.into(),
            gen_cypher::Error::Limit(_) => LIMIT,
            _ => AUTH,
        }
    }
}
impl From<gen_cypher::vault::VaultError> for Error {
    fn from(_: gen_cypher::vault::VaultError) -> Self {
        AUTH
    }
}
impl From<serde_json::Error> for Error {
    fn from(_: serde_json::Error) -> Self {
        INVALID
    }
}
pub fn random<const N: usize>() -> Result<[u8; N]> {
    let mut out = [0; N];
    getrandom::fill(&mut out).map_err(|_| Error("Aléa système indisponible."))?;
    Ok(out)
}

pub const BACKUP_REQUIRED: Error = Error(
    "Avant de remplacer les originaux, testez ou exportez toutes les clés requises dans cette session.",
);
pub const NO_SPACE: Error = Error("Espace disque ou quota insuffisant.");
pub const DESTINATION_CHANGED: Error =
    Error("Le dossier de destination a changé ou n’est plus disponible. Vérifiez le support.");
pub const PROTECTED_SOURCE: Error = Error(
    "Trousseau, profil ou sauvegarde détecté. Créez une copie chiffrée pour conserver l’accès aux clés.",
);
pub const UNSAFE_REPLACEMENT: Error = Error(
    "Remplacement refusé dans un dossier partagé ou pour un fichier lié. Choisissez une copie.",
);
pub const PATTERN_AUTH: Error = Error("Schéma incorrect ou profil endommagé.");
pub const FULL_PROFILE: Error =
    Error("Le profil ne peut pas contenir toutes les références de ce lot.");
pub const RECOVER: Error = Error("Une opération interrompue doit être examinée dans le profil.");
pub const RECONNECT: Error =
    Error("Le fichier ne correspond pas à la référence authentifiée du profil.");
pub const STALE: Error = Error("Cette action a expiré. Vérifiez la sélection.");
pub const MISSING: Error = Error(
    "Un fichier a été déplacé ou modifié. Utilisez « Relier » pour le sélectionner à nouveau.",
);
pub const NOT_FOUND: Error = Error("Fichier ou dossier introuvable.");
pub const NOT_READY: Error =
    Error("Certaines clés manquent ou le fichier est altéré. Vérifiez la sélection.");
pub const CATALOG: Error = Error(
    "La mise à jour du profil a échoué. Vérifiez les fichiers sur le disque et examinez la récupération.",
);
pub const PERMISSION: Error = Error("Accès refusé par le système.");
pub const PREVIEW: Error = Error("La consultation isolée nécessite Landlock ABI 8.");
pub const UNSUPPORTED: Error = Error(
    "Restauration privée indisponible ici. Choisissez un dossier prenant en charge O_TMPFILE.",
);

#[derive(serde::Serialize)]
pub struct Fault {
    code: &'static str,
    category: &'static str,
    action: &'static str,
}
impl Error {
    pub fn fault(self) -> Fault {
        let (code, category, action) = match self {
            NO_SPACE => ("NO_SPACE", "storage", "destination"),
            DESTINATION_CHANGED => ("DESTINATION_CHANGED", "storage", "destination"),
            PROTECTED_SOURCE => ("PROTECTED_SOURCE", "key", "copy"),
            UNSAFE_REPLACEMENT => ("UNSAFE_REPLACEMENT", "file", "copy"),
            COLLISION => ("TARGET_EXISTS", "storage", "destination"),
            UNSUPPORTED => ("PRIVATE_OUTPUT_UNAVAILABLE", "storage", "destination"),
            PERMISSION => ("PERMISSION", "storage", "destination"),
            FULL_PROFILE => ("PROFILE_FULL", "profile", "organize"),
            MISSING | CHANGED | NOT_FOUND => ("SOURCE_CHANGED", "file", "relink"),
            RECONNECT => ("IDENTITY_MISMATCH", "file", "relink"),
            BACKUP_REQUIRED => ("BACKUP_REQUIRED", "key", "backup"),
            NOT_READY => ("KEY_UNAVAILABLE", "key", "import"),
            LOCKED => ("CONTEXT_CLOSED", "session", "unlock"),
            AUTH | PATTERN_AUTH => ("AUTHENTICATION", "authentication", "check"),
            PREVIEW | crate::viewer::ISOLATION_ERROR => {
                ("VIEWER_UNAVAILABLE", "viewer", "security")
            }
            CANCEL => ("INTERRUPTED", "operation", "review"),
            CATALOG | RECOVER => ("RECOVERY_REQUIRED", "profile", "repair"),
            STALE => ("STALE_OPERATION", "session", "review"),
            LIMIT => ("LIMIT", "operation", "review"),
            INVALID => ("INVALID", "input", "review"),
            TPM => ("TPM_UNAVAILABLE", "device", "security"),
            _ => ("OPERATION_FAILED", "operation", "review"),
        };
        Fault {
            code,
            category,
            action,
        }
    }
}
