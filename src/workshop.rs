//! Selection, recognition and one-shot work orders belong to the engine.
//! The WebView never receives paths, private handles or execution tokens.
use super::*;
#[path = "batch.rs"]
mod batch;
#[path = "preflight.rs"]
mod preflight;
use crate::{
    commands::Fields,
    protection::{FileKey, KeyResolver, MAX_KEYS, Trace},
};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicBool;

const NEED_KEYS: Error = Error("Choisissez de 1 à 8 clés pour chaque fichier.");
#[derive(Serialize)]
struct Match {
    state: &'static str,
    complete: bool,
    changed: bool,
    found: Vec<String>,
    required: usize,
    detail: &'static str,
    #[serde(skip)]
    trace: Option<Trace>,
}
impl Match {
    fn complete(trace: Trace) -> Self {
        Self {
            complete: true,
            ..Self::verified(trace)
        }
    }
    fn verified(trace: Trace) -> Self {
        Self {
            state: "ready",
            complete: false,
            changed: false,
            found: trace.ids(),
            required: trace.keys.len(),
            detail: "",
            trace: Some(trace),
        }
    }
    fn error(error: Error) -> Self {
        Self {
            state: "error",
            complete: false,
            changed: matches!(error, CHANGED | MISSING | NOT_FOUND),
            found: Vec::new(),
            required: 0,
            detail: error.0,
            trace: None,
        }
    }
}
#[derive(Serialize)]
pub(super) struct Plan {
    token: String,
    mode: String,
    entries: Vec<Job>,
}
#[derive(Serialize)]
struct Job {
    name: String,
    id: String,
    keys: Vec<String>,
    #[serde(skip)]
    source: Item,
    #[serde(skip)]
    file_id: [u8; 32],
    #[serde(skip)]
    directory: Option<(PathBuf, (u64, u64))>,
}
#[derive(Default, Serialize)]
pub(super) struct Workspace {
    pub epoch: String,
    summary: Option<batch::Summary>,
    pub added: Vec<String>,
    // UI selection follows temporary references into the profile for one snapshot.
    #[serde(rename = "savedIds", skip_serializing_if = "HashMap::is_empty")]
    pub saved_ids: HashMap<String, String>,
    // Never auto-select a single replacement for a withdrawn choice.
    #[serde(skip)]
    require_choice: bool,
    common: Vec<String>,
    overrides: HashMap<String, Vec<String>>,
    matches: HashMap<String, Match>,
    results: HashMap<String, String>,
    #[serde(skip)]
    pub plan: Option<Plan>,
}
// A resume may retain user choices, never an old epoch, proof or write plan.
#[derive(Serialize, serde::Deserialize)]
pub(super) struct KeyChoices {
    common: Vec<String>,
    overrides: HashMap<String, Vec<String>>,
    require_choice: bool,
}
impl Workspace {
    pub(super) fn take_choices(&mut self) -> KeyChoices {
        KeyChoices {
            common: std::mem::take(&mut self.common),
            overrides: std::mem::take(&mut self.overrides),
            require_choice: self.require_choice,
        }
    }
    pub(super) fn restore_choices(&mut self, choices: KeyChoices) -> Result<()> {
        self.invalidate()?;
        self.common = choices.common;
        self.overrides = choices.overrides;
        self.require_choice = choices.require_choice;
        Ok(())
    }
    pub fn invalidate(&mut self) -> Result<()> {
        self.plan = None;
        self.summary = None;
        self.matches.clear();
        self.epoch = hex::encode(random::<16>()?);
        Ok(())
    }
    // Never turn a multi-key choice into a weaker one after a deletion.
    pub fn deleted(&mut self, id: &str) {
        self.require_choice |= self.common.iter().any(|k| k == id);
        for set in self
            .overrides
            .values_mut()
            .chain(std::iter::once(&mut self.common))
        {
            if set.iter().any(|k| k == id) {
                set.clear();
            }
        }
    }
    pub fn remove(&mut self, id: &str) {
        self.matches.remove(id);
        self.results.remove(id);
        self.overrides.remove(id);
    }
    pub fn forget_checks(&mut self) {
        self.matches.retain(|id, _| id.len() == 24);
        self.results.retain(|id, _| id.len() == 24);
    }
    pub fn clear_stored(&mut self) {
        self.forget_checks();
        self.overrides.retain(|id, _| id.len() == 24);
    }
    fn choice(&self, id: &str) -> &Vec<String> {
        self.overrides.get(id).unwrap_or(&self.common)
    }
}

fn selected(ids: &[String]) -> Result<()> {
    check(
        (1..=256).contains(&ids.len()) && ids.iter().collect::<HashSet<_>>().len() == ids.len(),
        INVALID,
    )
}
fn checked_file(item: &Item) -> Result<std::fs::File> {
    let file = storage::regular(&item.path)?;
    check(storage::stamp(&file.metadata()?) == item.stamp, CHANGED)?;
    Ok(file)
}
pub(super) fn report<'a>(
    socket: &'a UnixStream,
    cancel: &'a AtomicBool,
    id: &'a str,
) -> impl Fn(&str, u64, u64) -> Result<()> + 'a {
    progress(socket, cancel, id, None)
}
fn progress<'a>(
    socket: &'a UnixStream,
    cancel: &'a AtomicBool,
    id: &'a str,
    meter: Option<batch::Meter>,
) -> impl Fn(&str, u64, u64) -> Result<()> + 'a {
    let start = std::cell::Cell::new(Instant::now());
    let prev = std::cell::Cell::new(0);
    move |phase, done, total| {
        crate::operation::checkpoint()?;
        check(!cancel.load(Ordering::Acquire), CANCEL)?;
        if done == 0 {
            start.set(Instant::now());
            prev.set(0);
        }
        let ms = start.get().elapsed().as_millis() as u64;
        if done == 0 || done >= total || ms >= prev.get() + 80 {
            prev.set(ms);
            let (position, count, processed, size, elapsed) =
                meter.map(|m| m.fields()).unwrap_or_default();
            ipc::send(
                &mut socket.try_clone()?,
                &serde_json::to_vec(
                    &json!({"kind":"progress","id":id,"phase":phase,"done":done,"total":total,"ms":ms,"position":position,"count":count,"processed":processed,"size":size,"elapsed":elapsed}),
                )?,
            )?;
        }
        Ok(())
    }
}

impl Engine {
    pub(super) fn focused_key(&mut self) {
        self.key = self
            .rings
            .current()
            .and_then(|r| r.data.entries.first())
            .map(|e| e.id.clone())
            .unwrap_or_default();
    }
    pub(super) fn close_ring(&mut self) -> Result<bool> {
        self.test_result = None;
        self.clipboard = None;
        if let Some(ring) = self.rings.current() {
            self.session.forget(ring);
        }
        self.rings.close();
        self.focused_key();
        let mut affected = false;
        self.work.require_choice |= self
            .work
            .common
            .iter()
            .any(|id| self.rings.entry(id).is_err());
        for set in self
            .work
            .overrides
            .values_mut()
            .chain(std::iter::once(&mut self.work.common))
        {
            if set.iter().any(|id| self.rings.entry(id).is_err()) {
                set.clear();
                affected = true;
            }
        }
        // Keep only authenticated references on items. Their identity is
        // independent of access to the key but live matches must be recomputed.
        self.work.invalidate()?;
        if self.rings.current().is_none() {
            self.work.epoch.clear();
            self.work.results.clear();
        }
        Ok(affected)
    }
    pub(super) fn keys_changed(&mut self, first: bool) -> Result<()> {
        self.rings.reindex();
        self.work.invalidate()?;
        if first
            && !self.work.require_choice
            && let [only] = self.rings.ids().as_slice()
        {
            self.work.common = vec![only.clone()];
        }
        Ok(())
    }
    pub(super) fn sync_saved(&mut self) {
        let Some(profile) = &self.profile else {
            return;
        };
        self.items.retain(|item| {
            let Some(id) = profile.reference(&item.path) else {
                return true;
            };
            self.work.saved_ids.insert(item.id.clone(), id.to_owned());
            if let Some(keys) = self.work.overrides.remove(&item.id) {
                self.work.overrides.insert(id.to_owned(), keys);
            }
            self.work.remove(&item.id);
            false
        });
    }
    fn item(&self, id: &str) -> Result<Item> {
        if id.len() == 24 {
            return self
                .items
                .iter()
                .find(|f| f.id == id)
                .cloned()
                .ok_or(INVALID);
        }
        self.profile
            .as_ref()
            .ok_or(LOCKED)?
            .recall(&[id.to_owned()], &self.store.root)?
            .pop()
            .ok_or(INVALID)
    }
    pub(super) fn assign(&mut self, a: &Fields) -> Result<()> {
        let mut keys = a.key_ids.clone();
        keys.sort();
        check(
            keys.len() <= MAX_KEYS && !keys.windows(2).any(|p| p[0] == p[1]),
            INVALID,
        )?;
        for id in &keys {
            self.rings.entry(id)?;
        }
        match a.mode.as_str() {
            "common" if a.ids.is_empty() => {
                self.work.require_choice = true;
                self.work.common = keys;
            }
            "custom" | "inherit" => {
                selected(&a.ids)?;
                check(a.mode == "custom" || keys.is_empty(), INVALID)?;
                for id in &a.ids {
                    check(!self.item(id)?.encrypted, INVALID)?;
                }
                for id in &a.ids {
                    if a.mode == "inherit" {
                        self.work.overrides.remove(id);
                    } else {
                        self.work.overrides.insert(id.clone(), keys.clone());
                    }
                }
            }
            _ => return Err(INVALID),
        }
        Ok(())
    }
    pub(super) fn recover(&mut self, id: &str, profile: &str) -> Result<String> {
        let (reference, trace) = Profile::require(self.profile.as_mut(), profile)?.recover(
            id,
            &self.store.root,
            &mut profiles::Checker {
                ring: self.rings.source(),
                report: &report(&self.out, &self.operation.cancelled, id),
            },
        )?;
        self.work.remove(id);
        self.sync_saved();
        self.work.added.push(reference.clone());
        match trace {
            profiles::Recovered::Verified(trace) => {
                self.work.matches.insert(reference, Match::complete(trace));
                Ok("Contenu vérifié et profil réparé. Aucun fichier supprimé.".into())
            }
            profiles::Recovered::Original(mut keys) => {
                if !keys.iter().all(|k| self.rings.entry(k).is_ok()) {
                    keys.clear();
                }
                // Do not silently substitute the common choice for the planned set.
                self.work.overrides.insert(reference, keys);
                Ok(
                    "Original intact. Vérifiez les clés et la destination avant de relancer."
                        .into(),
                )
            }
        }
    }
    fn discover(&mut self, id: &str) -> Result<Match> {
        let item = self.item(id)?;
        check(item.encrypted, INVALID)?;
        let file = checked_file(&item)?;
        let preferred = item.trace.as_ref().map(Trace::ids).unwrap_or_default();
        let resolver = KeyResolver::read(&file)?;
        let report = report(&self.out, &self.operation.cancelled, id);
        let ring = &mut self.rings;
        let d = resolver.resolve(ring, &preferred, &report)?;
        check(storage::stamp(&file.metadata()?) == item.stamp, CHANGED)?;
        if let Some((_, trace)) = d.opened {
            check(
                item.trace.as_ref().is_none_or(|known| known == &trace),
                RECONNECT,
            )?;
            return Ok(Match::verified(trace));
        }
        Ok(Match {
            state: "missing",
            complete: false,
            changed: false,
            found: d.found,
            required: d.required,
            trace: None,
            detail: NOT_READY.0,
        })
    }
    pub(super) fn resolve(&mut self, ids: &[String]) -> Result<()> {
        selected(ids)?;
        let mut updates = vec![];
        let mut matches = Vec::with_capacity(ids.len());
        for id in ids {
            let m = match self.discover(id) {
                Ok(m) => m,
                Err(CANCEL) => return Err(CANCEL),
                Err(e) => Match::error(e),
            };
            if let Some(trace) = &m.trace {
                if let Some(item) = self.items.iter_mut().find(|i| i.id == *id) {
                    item.trace = Some(trace.clone());
                } else {
                    updates.push((id.clone(), trace.clone()));
                }
            }
            // Only project results for known entries. Rejected actions cannot grow the cache.
            if self.items.iter().any(|i| i.id == *id)
                || self.profile.as_ref().is_some_and(|p| p.contains(id))
            {
                matches.push((id.clone(), m));
            } else {
                return Err(INVALID);
            }
        }
        if !updates.is_empty() {
            self.profile
                .as_mut()
                .ok_or(LOCKED)?
                .remember(&updates)
                .map_err(|_| CATALOG)?;
        }
        self.work.matches.extend(matches);
        Ok(())
    }
    pub(super) fn copy_text(&mut self, id: &str) -> Result<()> {
        use viewer::clipboard;
        use zeroize::Zeroizing;
        check(
            !self.profile.as_ref().is_some_and(|p| p.pending(id)),
            RECOVER,
        )?;
        let item = self.item(id)?;
        let format = clipboard::format(&item.path, item.encrypted).ok_or(INVALID)?;
        let mut file = checked_file(&item)?;
        let mut verified = None;
        let body = if item.encrypted {
            check(self.rings.current().is_some(), LOCKED)?;
            self.resolve(&[id.to_owned()])?;
            let matched = self.work.matches.get(id).ok_or(NOT_READY)?;
            let expected =
                matched
                    .trace
                    .as_ref()
                    .ok_or(if matched.changed { CHANGED } else { NOT_READY })?;
            let (key, trace) = KeyResolver::read(&file)?.open(&mut self.rings, &expected.ids())?;
            check(expected == &trace, CHANGED)?;
            let notify = report(&self.out, &self.operation.cancelled, id);
            let reader = files::Reader::new(&file, &key, &notify)?;
            let len = clipboard::size(format, reader.len)?;
            let mut body = Zeroizing::new(Vec::with_capacity(len));
            reader.decode(
                "verify",
                |chunk, _| {
                    check(body.len() + chunk.len() <= len, AUTH)?;
                    body.extend_from_slice(chunk);
                    Ok(())
                },
                &notify,
            )?;
            verified = Some(trace);
            body
        } else {
            let mut body = Zeroizing::new(vec![0; clipboard::size(format, item.size)?]);
            file.read_exact(&mut body)?;
            body
        };
        let recheck = || checked_file(&item).map(drop);
        recheck()?;
        self.clipboard = Some(clipboard::copy(
            &display_name(&item.path),
            format,
            body,
            &self.operation.cancelled,
            &report(&self.out, &self.operation.cancelled, id),
            recheck,
        )?);
        if let Some(trace) = verified {
            self.work
                .matches
                .insert(id.to_owned(), Match::complete(trace));
        }
        Ok(())
    }
    pub(super) fn prepare(&mut self, a: &Fields) -> Result<()> {
        selected(&a.ids)?;
        let decrypt = match a.mode.as_str() {
            "preview" if a.ids.len() == 1 => true,
            "restore" => true,
            "copy" | "replace" => false,
            _ => return Err(INVALID),
        };
        if decrypt {
            let unknown = a
                .ids
                .iter()
                .filter(|id| !self.work.matches.contains_key(*id))
                .cloned()
                .collect::<Vec<_>>();
            if !unknown.is_empty() {
                self.resolve(&unknown)?;
            }
        }
        let mut entries = Vec::new();
        let mut paths = HashSet::new();
        for id in &a.ids {
            let source = self
                .item(id)
                .and_then(|item| {
                    checked_file(&item)?;
                    Ok(item)
                })
                .inspect_err(|&e| {
                    if self.items.iter().any(|f| f.id == *id)
                        || self.profile.as_ref().is_some_and(|p| p.contains(id))
                    {
                        self.work.matches.insert(id.clone(), Match::error(e));
                    }
                })?;
            check(
                source.encrypted == decrypt && paths.insert(source.path.clone()),
                INVALID,
            )?;
            let keys = if decrypt {
                self.work
                    .matches
                    .get(id)
                    .and_then(|m| m.trace.as_ref())
                    .ok_or(NOT_READY)?
                    .ids()
            } else {
                self.work.choice(id).clone()
            };
            check((1..=MAX_KEYS).contains(&keys.len()), NEED_KEYS)?;
            for k in &keys {
                self.rings.entry(k)?;
            }
            if a.mode == "replace" {
                self.rings.require(&keys)?;
            }
            entries.push(Job {
                name: display_name(&source.path),
                id: id.clone(),
                keys,
                source,
                file_id: random()?,
                directory: None,
            });
        }
        self.work.summary = None;
        self.work.plan = Some(Plan {
            token: hex::encode(random::<16>()?),
            mode: a.mode.clone(),
            entries,
        });
        Ok(())
    }
    fn process(
        &mut self,
        job: &Job,
        mode: &str,
        dest: Option<&Path>,
        meter: batch::Meter,
    ) -> Result<&'static str> {
        job.check_dir()?;
        let item = &job.source;
        let file = checked_file(item)?;
        let notify = progress(&self.out, &self.operation.cancelled, &job.id, Some(meter));
        let progress = |phase: &str, done, total| {
            if phase == "commit" {
                job.check_dir()?;
            }
            notify(phase, done, total)?;
            check(!self.operation.cancelled.load(Ordering::Acquire), CANCEL)
        };
        let ring = &mut self.rings;
        if item.encrypted {
            let (key, trace) = KeyResolver::read(&file)?.open(ring, &job.keys)?;
            check(
                self.work
                    .matches
                    .get(&job.id)
                    .and_then(|m| m.trace.as_ref())
                    == Some(&trace),
                CHANGED,
            )?;
            check(storage::stamp(&file.metadata()?) == item.stamp, CHANGED)?;
            if mode == "preview" {
                let complete = viewer::present(&file, &key, &progress, &self.operation.cancelled)?;
                checked_file(item)?;
                if complete {
                    self.work
                        .matches
                        .insert(job.id.clone(), Match::complete(trace));
                }
                return Ok("Consultation terminée");
            }
            files::restore_file(&file, &item.path, dest.ok_or(INVALID)?, &key, &progress)?;
            self.work
                .matches
                .insert(job.id.clone(), Match::complete(trace));
            return Ok("Copie restaurée");
        }
        let mut key = FileKey::create(ring, &job.keys)?;
        key.planned_id = Some(job.file_id);
        let progress = |stage: &str, done, total| {
            if stage == "commit" && mode == "replace" {
                ring.require(&job.keys)?;
            }
            progress(stage, done, total)
        };
        check(storage::stamp(&file.metadata()?) == item.stamp, CHANGED)?;
        let (output, trace, published) =
            files::encrypt_file(&file, &item.path, dest, &key, &progress)?;
        let mut fresh = Item::load(output, &self.store.root)?;
        check(
            fresh.encrypted && fresh.stamp == published,
            DESTINATION_CHANGED,
        )?;
        fresh.trace = Some(trace.clone());
        let stored = job.id.len() == 32;
        let mut result = Ok("Chiffré et vérifié");
        if mode == "replace" {
            fresh.id = job.id.clone();
            self.work.overrides.remove(&job.id);
            if stored {
                self.profile
                    .as_mut()
                    .ok_or(LOCKED)?
                    .replaced(&item.path, &fresh)
                    .map_err(|_| CATALOG)?;
            } else {
                *self
                    .items
                    .iter_mut()
                    .find(|i| i.id == job.id)
                    .ok_or(INVALID)? = fresh;
            }
            self.work
                .matches
                .insert(job.id.clone(), Match::complete(trace));
        } else if stored {
            let id = self
                .profile
                .as_mut()
                .ok_or(LOCKED)?
                .copied(&item.path, &fresh)
                .map_err(|_| CATALOG)?;
            self.work.matches.insert(id, Match::complete(trace));
        } else if self.items.len() < 256 {
            self.work
                .matches
                .insert(fresh.id.clone(), Match::complete(trace));
            self.items.push(fresh);
        } else {
            result = Ok("Copie vérifiée · ajoutez-la après avoir libéré la sélection");
        }
        result
    }
}
