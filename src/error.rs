use std::io;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Error(pub &'static str);
pub type Result<T> = std::result::Result<T, Error>;
pub const INVALID: Error = Error("Format invalide ou version non prise en charge.");
pub const AUTH: Error = Error("Clé ou mot de passe incorrect, ou données endommagées.");
pub const LOCKED: Error = Error("Déverrouillez le trousseau et sélectionnez une clé.");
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
            io::ErrorKind::PermissionDenied => Error("Accès refusé par le système."),
            io::ErrorKind::NotFound => Error("Fichier ou dossier introuvable."),
            io::ErrorKind::StorageFull => Error("Espace disque insuffisant."),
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
