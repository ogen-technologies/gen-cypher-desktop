//! A pause destroys live vaults and all actionable workshop state. Only the
//! original local profile can authenticate the in-memory envelope. Its sealed
//! handles additionally need a fresh key held in a private locked mapping.
use super::*;
use crate::operation::boot_seconds as now;
use crate::{
    abi,
    keys::{ParkedCatalog, SealedAccess},
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use zeroize::Zeroizing;

const MAX_FAILURES: u8 = abi::RESUME_ATTEMPTS as u8;
type Identity = (String, bool);
fn identity(ring: &Ring) -> Identity {
    (ring.id.clone(), ring.is_desktop())
}

#[derive(Default)]
pub(super) struct Session {
    profile: String,
    approved: HashSet<Identity>,
    restricted: HashSet<Identity>,
    deadline: Option<u64>,
    parked: Option<Ticket>,
}

struct Ticket {
    root: Password,
    catalogs: Vec<ParkedCatalog>,
    profile_catalog: Vec<u8>,
    encrypted: Vec<u8>,
    expires: u64,
    failures: u8,
}

#[derive(Serialize, Deserialize)]
struct Payload {
    access: Vec<SealedAccess>,
    focus: Identity,
    choices: workshop::KeyChoices,
    key: String,
    items: Vec<Item>,
}

fn pause_until(last_input: u64, current: u64, absolute: u64) -> Result<u64> {
    let expires = absolute.min(last_input.saturating_add(abi::FULL_IDLE_SECONDS as u64));
    check(last_input <= current && current < expires, LOCKED)?;
    Ok(expires)
}

impl Session {
    pub(super) fn approved(&self, r: &Ring) -> bool {
        self.approved.contains(&identity(r))
    }
    pub(super) fn restricted(&self, r: &Ring) -> bool {
        self.restricted.contains(&identity(r))
    }
    pub(super) fn needs_confirmation(&self) -> bool {
        !self.restricted.is_empty()
    }
    pub(super) fn suspended(&self) -> bool {
        self.parked.is_some()
    }
    pub(super) fn deadline(&self) -> Option<u64> {
        self.parked.as_ref().map(|t| t.expires).or(self.deadline)
    }
    pub(super) fn expired(&self) -> bool {
        self.deadline().is_some_and(|until| now() >= until)
    }
    // Evaluate the cause at the decision point, including after a long
    // request. Once parked, only the ticket deadline applies.
    pub(super) fn expiration(&self, idle_expired: bool) -> Option<&'static str> {
        if self.expired() {
            if self.suspended() {
                Some(
                    "Délai de reprise écoulé. Verrouillage complet après 30 min sans activité ou 4 h depuis la première autorisation.",
                )
            } else {
                Some("Limite de 4 h depuis la première autorisation atteinte. Session verrouillée.")
            }
        } else if idle_expired && !self.suspended() {
            Some(
                "Verrouillage de sécurité. Le moteur n’a pas reçu la demande de suspension à temps.",
            )
        } else {
            None
        }
    }
    pub(super) fn forget(&mut self, r: &Ring) {
        self.approved.remove(&identity(r));
        self.restricted.remove(&identity(r));
        self.clear_if_empty();
    }
    fn clear_if_empty(&mut self) {
        if self.approved.is_empty() && self.restricted.is_empty() {
            *self = Self::default();
        }
    }
    pub(super) fn disable(&mut self) {
        self.approved.clear();
        // Disabling the feature must not bypass a pending password check.
        self.clear_if_empty();
    }
    pub(super) fn approve(&mut self, profile: &str, ring: &Ring) -> Result<()> {
        check(!profile.is_empty() && ring.id != "temp", LOCKED)?;
        check(self.profile.is_empty() || self.profile == profile, LOCKED)?;
        let deadline = now()
            .checked_add(abi::SESSION_SECONDS as u64)
            .ok_or(LOCKED)?;
        self.deadline.get_or_insert(deadline);
        self.profile = profile.into();
        self.approved.insert(identity(ring));
        Ok(())
    }
}

impl Engine {
    pub(super) fn can_suspend(&self) -> bool {
        self.profile
            .as_ref()
            .is_some_and(|p| p.id == self.session.profile)
            && self.rings.current().is_some()
            && self.rings.all().iter().all(|r| self.session.approved(r))
            && !self.session.expired()
    }
    pub(super) fn session_state(&self, state: &mut Value) {
        let phase = if self.session.suspended() {
            "suspended"
        } else if self.rings.current().is_some()
            || self.profile.is_some()
            || !self.items.is_empty()
            || self.clipboard.is_some()
        {
            "unlocked"
        } else {
            "locked"
        };
        state["sessionPhase"] = phase.into();
        state["resumeReady"] = self.can_suspend().into();
        state["sessionDeadline"] = self.session.deadline().into(); // native only
        if let Some(ticket) = &self.session.parked {
            state["resumeSeconds"] = ticket.expires.saturating_sub(now()).into();
            state["resumeAttempts"] = (MAX_FAILURES - ticket.failures).into();
        }
    }
    pub(super) fn authorize(&mut self, a: &crate::commands::Fields, pw: &[u8]) -> Result<String> {
        let ring = self
            .rings
            .all()
            .iter()
            .find(|r| r.id == a.id && r.is_desktop() == a.desktop)
            .ok_or(LOCKED)?;
        check(self.profile.is_some() && ring.id != "temp", LOCKED)?;
        ring.authenticate(pw)?;
        self.session.restricted.remove(&identity(ring));
        if a.op.as_str() == "confirmRing" {
            self.session.clear_if_empty();
            return Ok("Mot de passe confirmé pour ce trousseau.".into());
        }
        self.session.approve(&a.profile, ring)?;
        Ok("Reprise autorisée pour ce profil et ce trousseau.".into())
    }

    pub(super) fn suspend(&mut self, last_input: u64) -> Result<String> {
        // Any partial failure, including mlock failure, ends in a full lock.
        let result = self.park(last_input);
        let session = std::mem::take(&mut self.session);
        self.lock();
        if result.is_ok() && !session.expired() {
            self.session = session;
            Ok(String::new())
        } else {
            Err(Error(
                "Reprise indisponible. Session entièrement verrouillée.",
            ))
        }
    }
    fn park(&mut self, last_input: u64) -> Result<()> {
        check(self.can_suspend(), LOCKED)?;
        let expires = pause_until(last_input, now(), self.session.deadline.ok_or(LOCKED)?)?;
        self.clipboard = None;
        let mut root = Password::new()?;
        let key = &mut root.buffer()[..32];
        getrandom::fill(key).map_err(|_| LOCKED)?;
        let profile = self.profile.as_ref().ok_or(LOCKED)?;
        let focus = identity(self.rings.current().ok_or(LOCKED)?);
        let mut catalogs = Vec::new();
        let mut payload = Payload {
            focus,
            choices: self.work.take_choices(),
            key: std::mem::take(&mut self.key),
            access: Vec::new(),
            items: std::mem::take(&mut self.items),
        };
        for ring in std::mem::take(&mut self.rings).into_rings() {
            let (catalog, sealed) = ring.park(key)?;
            catalogs.push(catalog);
            payload.access.push(sealed);
        }
        let plain = Zeroizing::new(serde_json::to_vec(&payload)?);
        let encrypted = profile
            .session_cipher()?
            .encode(&plain, Some(&self.resume_aad()))?;
        self.session.parked = Some(Ticket {
            root,
            catalogs,
            profile_catalog: profile.encrypted_catalog().to_vec(),
            encrypted,
            expires,
            failures: 0,
        });
        Ok(())
    }
    fn resume_aad(&self) -> Vec<u8> {
        format!("gen-cypher-desktop/session/v1/{}", self.session.profile).into_bytes()
    }
    pub(super) fn resume(&mut self, pattern: &[u8]) -> Result<String> {
        let result = self.restore_session(pattern);
        if result == Err(PATTERN_AUTH)
            && let Some(ticket) = self.session.parked.as_mut()
        {
            ticket.failures += 1;
            if ticket.failures < MAX_FAILURES && !self.session.expired() {
                return Err(PATTERN_AUTH);
            }
        }
        if result.is_err() || self.session.expired() {
            self.lock();
            return Err(Error(
                "Reprise impossible. Session verrouillée. Rouvrez le profil et les trousseaux.",
            ));
        }
        Ok("Session reprise avec votre schéma.".into())
    }
    fn restore_session(&mut self, pattern: &[u8]) -> Result<()> {
        let id = &self.session.profile;
        self.attempts.check(id)?;
        let result = Profile::open(&self.store, id, pattern);
        self.attempts.record(id, &result);
        let profile = result.map_err(|e| if e == AUTH { PATTERN_AUTH } else { e })?;
        let mut ticket = self.session.parked.take().ok_or(LOCKED)?;
        check(
            now() < ticket.expires && profile.encrypted_catalog() == ticket.profile_catalog,
            CHANGED,
        )?;
        let plain = Zeroizing::new(
            profile
                .session_cipher()?
                .decode(&ticket.encrypted, Some(&self.resume_aad()))?,
        );
        let payload: Payload = serde_json::from_slice(&plain)?;
        check(ticket.catalogs.len() == payload.access.len(), INVALID)?;
        let mut rings = OpenRings::default();
        for (catalog, access) in ticket.catalogs.into_iter().zip(payload.access) {
            crate::operation::checkpoint()?;
            let ring = catalog.reopen(access, &ticket.root.buffer()[..32])?;
            check(self.session.approved(&ring), LOCKED)?;
            rings.insert(ring)?;
        }
        rings.focus(&payload.focus.0, payload.focus.1)?;
        check(now() < ticket.expires, LOCKED)?;
        self.work.restore_choices(payload.choices)?;
        self.session.restricted.clone_from(&self.session.approved);
        self.rings = rings;
        self.profile = Some(profile);
        self.items = payload.items;
        self.key = payload.key;
        self.sync_saved();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn idle_limit_includes_time_before_suspension() {
        assert_eq!(pause_until(10, 310, 14400), Ok(1810));
        assert_eq!(pause_until(10, 1809, 14400), Ok(1810));
        assert_eq!(pause_until(10, 1810, 14400), Err(LOCKED));
        assert_eq!(pause_until(10, 9, 14400), Err(LOCKED));
    }
    #[test]
    fn absolute_limit_truncates_even_a_new_pause() {
        assert_eq!(pause_until(14000, 14300, 14400), Ok(14400));
        assert_eq!(pause_until(14000, 14400, 14400), Err(LOCKED));
    }
}
