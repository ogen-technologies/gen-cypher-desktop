//! A summary is scoped to the open workspace. No paths or keys are retained.
use super::*;
#[derive(Serialize)]
pub(super) struct Summary {
    mode: String,
    pub processed: u64,
    pub size: u64,
    elapsed: u64,
    rows: Vec<Outcome>,
}
#[derive(Serialize)]
struct Outcome {
    id: String,
    status: &'static str,
    detail: &'static str,
    retry: bool,
    fault: Option<Fault>,
}
#[derive(Clone, Copy)]
pub(super) struct Meter {
    start: Instant,
    pub position: usize,
    count: usize,
    processed: u64,
    size: u64,
}
impl Summary {
    fn new(plan: &Plan) -> Self {
        Self {
            mode: plan.mode.clone(),
            processed: 0,
            size: plan.entries.iter().map(|j| j.source.size).sum(),
            elapsed: 0,
            rows: plan
                .entries
                .iter()
                .map(|e| Outcome {
                    id: e.id.clone(),
                    status: "waiting",
                    detail: "Non traité",
                    retry: false,
                    fault: None,
                })
                .collect(),
        }
    }
}
impl Meter {
    pub fn fields(&self) -> (usize, usize, u64, u64, u64) {
        (
            self.position,
            self.count,
            self.processed,
            self.size,
            self.start.elapsed().as_millis() as u64,
        )
    }
}
impl Engine {
    pub(in crate::engine) fn execute(
        &mut self,
        token: &str,
        dest: Option<&Path>,
    ) -> Result<String> {
        let mut plan = self.work.plan.take().ok_or(STALE)?;
        check(
            plan.token == token
                && dest.is_some() == matches!(plan.mode.as_str(), "copy" | "restore"),
            INVALID,
        )?;
        if let Some(dir) = dest {
            check(!dir.starts_with(&self.store.root), INVALID)?;
        }
        let start = Instant::now();
        let mut summary = Summary::new(&plan);
        let result = self.run_plan(&mut plan, dest, start, &mut summary);
        summary.elapsed = start.elapsed().as_millis() as u64;
        if plan.mode != "preview" {
            self.work.summary = Some(summary);
        }
        result
    }
    fn run_plan(
        &mut self,
        plan: &mut Plan,
        dest: Option<&Path>,
        start: Instant,
        summary: &mut Summary,
    ) -> Result<String> {
        let total = plan.entries.len();
        for job in &plan.entries {
            self.work.results.remove(&job.id);
        }
        let mut current = None;
        if let Err(e) = self.preflight(plan, dest, &mut current) {
            if let Some(index) = current {
                let row = &mut summary.rows[index];
                row.status = if e == CANCEL { "cancelled" } else { "error" };
                row.detail = e.0;
                row.fault = Some(e.fault());
                row.retry = matches!(
                    e,
                    NO_SPACE | PERMISSION | COLLISION | UNSUPPORTED | DESTINATION_CHANGED
                ) && checked_file(&plan.entries[index].source).is_ok();
                if matches!(e, CHANGED | AUTH | INVALID | NOT_FOUND | MISSING) {
                    self.work.matches.insert(row.id.clone(), Match::error(e));
                }
            }
            return Err(e);
        }
        let mut first = None;
        for (index, job) in plan.entries.drain(..).enumerate() {
            let row = &mut summary.rows[index];
            let meter = Meter {
                start,
                position: index + 1,
                count: total,
                processed: summary.processed,
                size: summary.size,
            };
            let result = if self.operation.cancelled.load(Ordering::Acquire) {
                Err(CANCEL)
            } else {
                self.process(&job, &plan.mode, dest, meter)
            };
            let id = &job.id;
            match result {
                Ok(detail) => {
                    row.detail = detail;
                    row.status = "done";
                    summary.processed += job.source.size;
                }
                Err(e) => {
                    if e == viewer::LOCK_REQUEST {
                        return Err(e);
                    }
                    row.detail = e.0;
                    row.fault = Some(e.fault());
                    row.status = if e == CANCEL { "cancelled" } else { "error" };
                    row.retry = matches!(
                        e,
                        NO_SPACE | PERMISSION | COLLISION | UNSUPPORTED | DESTINATION_CHANGED
                    ) && checked_file(&job.source).is_ok()
                        && (job.source.encrypted || id.len() == 24);
                    if matches!(e, CHANGED | AUTH | INVALID | NOT_FOUND) {
                        self.work.matches.insert(id.clone(), Match::error(e));
                    }
                    first.get_or_insert(e);
                }
            }
            self.work.results.insert(id.clone(), row.detail.into());
            if let Some(item) = self.items.iter_mut().find(|i| i.id == *id) {
                item.status = row.status.into();
                item.detail = row.detail.into();
            }
            ipc::send(
                &mut self.out.try_clone()?,
                &serde_json::to_vec(
                    &json!({"kind":"item","id":id,"status":row.status,"detail":row.detail,"fault":row.fault}),
                )?,
            )?;
            if let Err(e) = result
                && (matches!(
                    e,
                    CANCEL | CATALOG | NO_SPACE | DESTINATION_CHANGED | BACKUP_REQUIRED
                ) || plan.mode == "preview")
            {
                return Err(e);
            }
        }
        if let Some(error) = first {
            return Err(error);
        }
        let plural = if total > 1 { "s" } else { "" };
        Ok(format!(
            "{total} fichier{plural} traité{plural} avec succès."
        ))
    }
}
