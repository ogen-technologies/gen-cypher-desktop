use std::io;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Error(pub &'static str);
pub type Result<T> = std::result::Result<T, Error>;
pub const INVALID: Error = Error("Format invalide ou version non prise en charge.");
pub const AUTH: Error = Error("Clé ou mot de passe incorrect, ou données endommagées.");
pub const LOCKED: Error = Error("Trousseau ou contexte indisponible. Vérifiez la session active.");
pub const REAUTH: Error = Error("Confirmez le mot de passe dans Sécurité avant cette action.");
pub const CHANGED: Error = Error("Le fichier a changé. Opération interrompue.");
pub const CANCEL: Error = Error("Opération annulée.");
pub const LIMIT: Error = Error("Limite de taille ou de ressources atteinte.");
pub const TPM: Error = Error("Impossible d’initialiser la protection TPM sur cet ordinateur.");
pub const TPM_UNLOCK: Error = Error(
    "Le trousseau TPM n’a pas pu être ouvert. Vérifiez le mot de passe et l’accès au TPM sur cet ordinateur.",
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

pub const KEY_BACKUP_CHANGED: Error = Error(
    "La sauvegarde n’est plus disponible ou a changé. La clé est conservée. Revérifiez vos copies.",
);
pub const RING_BACKUP: Error = Error(
    "Testez ou exportez une sauvegarde de toutes les clés du trousseau dans cette session avant de le supprimer.",
);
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
    "Écriture autorisée au groupe. Impossible de confirmer qu’il s’agit de votre groupe personnel.",
);
pub const COLOR_STORAGE: Error =
    Error("Couleur non enregistrée. Les préférences locales sont inaccessibles ou ont changé.");
pub const SOURCE_LINKS: Error = Error(
    "Plusieurs liens physiques pointent vers ce fichier. Le remplacer laisserait une autre copie en clair.",
);
pub const SOURCE_OWNER: Error = Error("Ce fichier appartient à un autre compte.");
pub const DIRECTORY_OWNER: Error =
    Error("Le dossier contenant ce fichier appartient à un autre compte.");
pub const SHARED_DIRECTORY: Error = Error("Le dossier autorise tous les comptes à écrire.");
pub const SHARED_SOURCE: Error = Error("Ce fichier autorise tous les comptes à écrire.");
pub const REPLACEMENT_ACL: Error = Error(
    "Des droits étendus (ACL) existent ou n’ont pas pu être vérifiés. L’écriture peut être partagée.",
);
pub const SOURCE_BUSY: Error = Error(
    "Verrou exclusif impossible. Fermez les applications qui utilisent ce fichier et réessayez.",
);
pub const BUNDLE_TARGET: Error = Error(
    "Ce fichier ne peut pas être mis à jour en sécurité. Choisissez un nouveau nom pour l’export.",
);
pub const BUNDLE_CHANGED: Error =
    Error("La sauvegarde a changé pendant la mise à jour. Sélectionnez-la à nouveau.");
pub const BUNDLE_MISSING_KEYS: Error =
    Error("Cette sauvegarde contient des clés absentes du trousseau ouvert. Elle a été conservée.");
pub const BUNDLE_AUTH: Error =
    Error("Mot de passe incorrect ou sauvegarde de trousseau endommagée.");
pub const BUNDLE_RECOVERY: Error = Error(
    "État de la mise à jour incertain. Conservez les fichiers du dossier, y compris les fichiers cachés .gcypher-, puis testez la sauvegarde.",
);
pub const BACKUP_PATTERN_AUTH: Error = Error("Schéma incorrect ou sauvegarde endommagée.");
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
            COLOR_STORAGE => ("COLOR_STORAGE", "storage", "colors"),
            SOURCE_LINKS => ("SOURCE_LINKS", "file", "copy"),
            SOURCE_OWNER => ("SOURCE_OWNER", "file", "copy"),
            DIRECTORY_OWNER => ("DIRECTORY_OWNER", "file", "copy"),
            SHARED_DIRECTORY => ("SHARED_DIRECTORY", "file", "copy"),
            SHARED_SOURCE => ("SHARED_SOURCE", "file", "copy"),
            REPLACEMENT_ACL => ("REPLACEMENT_ACL", "file", "copy"),
            SOURCE_BUSY => ("SOURCE_BUSY", "file", "review"),
            UNSAFE_REPLACEMENT => ("UNSAFE_REPLACEMENT", "file", "copy"),
            BUNDLE_TARGET => ("BACKUP_TARGET", "storage", "newBackup"),
            BUNDLE_CHANGED => ("BACKUP_CHANGED", "storage", "check"),
            BUNDLE_MISSING_KEYS => ("BACKUP_MISSING_KEYS", "key", "mergeBackup"),
            BUNDLE_AUTH => ("AUTHENTICATION", "authentication", "backupPassword"),
            BUNDLE_RECOVERY => ("BACKUP_RECOVERY", "storage", "backup"),
            COLLISION => ("TARGET_EXISTS", "storage", "destination"),
            UNSUPPORTED => ("PRIVATE_OUTPUT_UNAVAILABLE", "storage", "destination"),
            PERMISSION => ("PERMISSION", "storage", "destination"),
            FULL_PROFILE => ("PROFILE_FULL", "profile", "organize"),
            MISSING | CHANGED | NOT_FOUND => ("SOURCE_CHANGED", "file", "relink"),
            RECONNECT => ("IDENTITY_MISMATCH", "file", "relink"),
            KEY_BACKUP_CHANGED => ("KEY_BACKUP_CHANGED", "key", "backup"),
            RING_BACKUP => ("RING_BACKUP_REQUIRED", "key", "backup"),
            BACKUP_REQUIRED => ("BACKUP_REQUIRED", "key", "backup"),
            NOT_READY => ("KEY_UNAVAILABLE", "key", "import"),
            LOCKED => ("CONTEXT_CLOSED", "session", "unlock"),
            REAUTH => ("PASSWORD_REQUIRED", "authentication", "confirm"),
            AUTH | PATTERN_AUTH | BACKUP_PATTERN_AUTH => {
                ("AUTHENTICATION", "authentication", "check")
            }
            PREVIEW | crate::viewer::ISOLATION_ERROR => {
                ("VIEWER_UNAVAILABLE", "viewer", "security")
            }
            CANCEL => ("INTERRUPTED", "operation", "review"),
            CATALOG | RECOVER => ("RECOVERY_REQUIRED", "profile", "repair"),
            STALE => ("STALE_OPERATION", "session", "review"),
            LIMIT => ("LIMIT", "operation", "review"),
            INVALID => ("INVALID", "input", "review"),
            TPM => ("TPM_UNAVAILABLE", "device", "tpm"),
            TPM_UNLOCK => ("TPM_UNLOCK", "authentication", "tpm"),
            _ => ("OPERATION_FAILED", "operation", "review"),
        };
        Fault {
            code,
            category,
            action,
        }
    }
}
