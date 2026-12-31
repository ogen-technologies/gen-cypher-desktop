//! Single-use continuation for an action requested after a pattern resume.
//! Only the shell owns it. Never retain a password, path, plan or grant.
//! The engine still authorizes each command using its own current state.
use super::{Client, Prompt, Public, prompt, ring_description};
use crate::{commands::Command, error::*, ipc::Password};
use serde_json::Value;

#[derive(PartialEq, Eq)]
struct Context {
    profile: String,
    epoch: String,
    // Focus is first. Check both the identifier and storage backend.
    rings: Vec<(String, bool)>,
}
impl Context {
    fn read(state: &Value) -> Result<Self> {
        check(state["sessionPhase"] == "unlocked", LOCKED)?;
        let profile = state["profile"]["id"].as_str().ok_or(LOCKED)?;
        let epoch = state["epoch"].as_str().ok_or(LOCKED)?;
        check(
            crate::profiles::valid_id(profile) && crate::profiles::valid_id(epoch),
            STALE,
        )?;
        let rings = opened(state)
            .map(|r| {
                Ok((
                    r["id"].as_str().ok_or(LOCKED)?.to_owned(),
                    r["desktop"].as_bool().ok_or(LOCKED)?,
                ))
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            profile: profile.into(),
            epoch: epoch.into(),
            rings,
        })
    }
}
fn opened(state: &Value) -> impl Iterator<Item = &Value> {
    std::iter::once(&state["ring"]).chain(state["otherRings"].as_array().into_iter().flatten())
}

pub(super) struct Pending {
    intent: Public,
    context: Context,
    revision: u64,
    target: usize,
}

impl Pending {
    fn prepare(intent: Public, state: &Value, revision: u64) -> Result<Self> {
        let context = Context::read(state)?;
        match &intent {
            Public::Export { .. } => {}
            Public::ProfileBackup { profile }
            | Public::ProfilePattern { profile }
            | Public::ProfileRemove { profile } => check(*profile == context.profile, STALE)?,
            Public::Delete { epoch, profile, .. }
            | Public::PrepareRingRemoval { epoch, profile, .. }
            | Public::PrepareLockedRingRemoval { epoch, profile, .. } => check(
                *epoch == context.epoch && *profile == context.profile,
                STALE,
            )?,
            _ => return Err(REAUTH),
        }
        let target = opened(state)
            .position(|r| r["confirmationRequired"] == true)
            .ok_or(STALE)?;
        Ok(Self {
            intent,
            context,
            revision,
            target,
        })
    }

    fn reason(&self) -> &'static str {
        match self.intent {
            Public::Export { .. } => {
                "Avant l’export, confirmez le mot de passe du trousseau. La sauvegarde a son propre mot de passe."
            }
            Public::Delete { .. } => {
                "Confirmez votre accès avant d’examiner la suppression de la clé."
            }
            Public::ProfileBackup { .. } => {
                "Confirmez les trousseaux repris avant d’exporter le profil."
            }
            Public::ProfilePattern { .. } => {
                "Confirmez les trousseaux repris avant de modifier le schéma."
            }
            Public::ProfileRemove { .. } => {
                "Confirmez les trousseaux repris avant d’examiner la suppression du profil."
            }
            _ => "Confirmez votre accès avant d’examiner la suppression du trousseau.",
        }
    }

    pub(super) fn take(self, state: &Value, revision: u64) -> Result<Public> {
        check(
            self.revision.checked_add(1) == Some(revision)
                && Context::read(state)? == self.context
                && opened(state)
                    .nth(self.target)
                    .is_some_and(|r| r["confirmationRequired"] == false),
            STALE,
        )?;
        Ok(self.intent)
    }
}

impl Client {
    pub(super) fn confirm_before(&mut self, intent: Public) -> Result<()> {
        let pending = Pending::prepare(intent, &self.last, self.revision)?;
        let (id, desktop) = &pending.context.rings[pending.target];
        let description = ring_description(&self.last, id, *desktop)?;
        let mut pw = Password::new()?;
        prompt(
            "Confirmer le mot de passe",
            &format!("{}\n\n{description}", pending.reason()),
            Prompt::Unlock,
            &mut pw,
        )?;
        self.dispatch(
            Command::Public(Public::ConfirmRing {
                id: id.clone(),
                desktop: *desktop,
                profile: pending.context.profile.clone(),
                epoch: pending.context.epoch.clone(),
            }),
            vec![],
            pw,
            None,
        )?;
        self.pending = Some(pending);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn continuation_requires_the_exact_confirmation_and_session() {
        let id = "a".repeat(32);
        let state = json!({"sessionPhase":"unlocked","epoch":"b".repeat(32),"profile":{"id":id},
            "ring":{"id":"c".repeat(32),"desktop":true,"confirmationRequired":false},
            "otherRings":[{"id":"d".repeat(32),"desktop":false,"confirmationRequired":true}]});
        let prepare = || {
            Pending::prepare(
                Public::ProfileBackup {
                    profile: id.clone(),
                },
                &state,
                3,
            )
            .unwrap()
        };
        assert!(Pending::prepare(Public::Resume {}, &state, 3).is_err());
        assert!(prepare().take(&state, 4).is_err());
        let mut approved = state.clone();
        approved["otherRings"][0]["confirmationRequired"] = false.into();
        assert!(matches!(
            prepare().take(&approved, 4),
            Ok(Public::ProfileBackup { .. })
        ));
        assert!(prepare().take(&approved, 5).is_err());
        for path in [
            "/ring/id",
            "/otherRings/0/desktop",
            "/epoch",
            "/profile/id",
            "/sessionPhase",
            "/otherRings/0/confirmationRequired",
        ] {
            let mut changed = approved.clone();
            *changed.pointer_mut(path).unwrap() = Value::Null;
            assert!(prepare().take(&changed, 4).is_err());
        }
    }
}
