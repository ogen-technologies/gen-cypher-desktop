//! Only the serial engine worker may publish changes. Bind its current request
//! for the duration of apply(). Rayon workers, the input thread and code outside
//! a request have no implicit permission to publish.
use crate::error::{CANCEL, LOCKED, Result, check};
use std::{
    cell::RefCell,
    marker::PhantomData,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

pub(crate) fn boot_seconds() -> u64 {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    if unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut time) } != 0 {
        return u64::MAX; // Fail closed on loss of the trusted clock.
    }
    u64::try_from(time.tv_sec).unwrap_or(u64::MAX)
}

// GTK normally suspends or locks at five minutes. If its event loop stalls,
// the engine independently revokes access. Allow for the native 250 ms tick,
// whole-second timestamps and scheduling delay. No request renews this lease.
#[derive(Default)]
pub(crate) struct Inactivity(AtomicU64);
impl Inactivity {
    const LIMIT: u64 = crate::abi::IDLE_SECONDS as u64 + 2;

    pub(crate) fn sync(&self, unlocked: bool) {
        if unlocked {
            let _ = self.0.compare_exchange(
                0,
                boot_seconds().saturating_add(Self::LIMIT),
                Ordering::AcqRel,
                Ordering::Acquire,
            );
        } else {
            self.0.store(0, Ordering::Release);
        }
    }

    pub(crate) fn input(&self, at: u64) {
        self.input_at(at, boot_seconds());
    }

    fn input_at(&self, at: u64, now: u64) {
        if at <= now {
            let next = at.saturating_add(Self::LIMIT);
            let _ = self
                .0
                .fetch_update(Ordering::AcqRel, Ordering::Acquire, |until| {
                    (now < until && next > until).then_some(next)
                });
        }
    }

    pub(crate) fn armed(&self) -> bool {
        self.0.load(Ordering::Acquire) != 0
    }

    pub(crate) fn expired(&self) -> bool {
        let until = self.0.load(Ordering::Acquire);
        until != 0 && boot_seconds() >= until
    }
}

// An ordinary cancellation is scoped to the requests already in the pipe.
// Revocation also suppresses the obsolete (potentially private) reply.
#[derive(Default)]
pub(crate) struct Operation {
    pub(crate) cancelled: AtomicBool,
    pub(crate) revoked: AtomicBool,
    deadline: AtomicU64,
    idle: Option<Arc<Inactivity>>,
}

thread_local! {
    static CURRENT: RefCell<Option<Arc<Operation>>> = const { RefCell::new(None) };
}

// The scope must be dropped on the thread where it was created.
#[must_use]
pub(crate) struct Scope(PhantomData<Rc<()>>);

impl Drop for Scope {
    fn drop(&mut self) {
        CURRENT.with(|slot| slot.take());
    }
}

impl Operation {
    pub(crate) fn expire_at(&self, deadline: u64) {
        self.deadline.store(deadline, Ordering::Relaxed);
    }
    fn live(&self) -> Result<()> {
        // Check the absolute bound again immediately before publication,
        // even if the native event loop is waiting for an external service.
        let deadline = self.deadline.load(Ordering::Relaxed);
        if (deadline != 0 && boot_seconds() >= deadline)
            || self.idle.as_ref().is_some_and(|clock| clock.expired())
        {
            self.cancelled.store(true, Ordering::Release);
        }
        check(
            !self.revoked.load(Ordering::Acquire) && !self.cancelled.load(Ordering::Acquire),
            CANCEL,
        )
    }

    pub(crate) fn enter(self: &Arc<Self>) -> Result<Scope> {
        self.live()?;
        CURRENT.with(|slot| {
            let mut active = slot.borrow_mut();
            check(active.is_none(), LOCKED)?;
            *active = Some(self.clone());
            Ok(Scope(PhantomData))
        })
    }
}

/// Recheck after blocking work, at the last point where aborting is safe.
/// A committed rename/unlink still requires durability and recovery cleanup.
pub(crate) fn checkpoint() -> Result<()> {
    CURRENT.with(|slot| slot.borrow().as_ref().ok_or(LOCKED)?.live())
}

#[cfg(test)]
pub(crate) fn test_scope() -> Scope {
    Arc::new(Operation::default()).enter().unwrap()
}

#[derive(Default)]
pub(crate) struct InFlight {
    requests: Vec<std::sync::Weak<Operation>>,
    idle: Option<Arc<Inactivity>>,
}
impl InFlight {
    pub(crate) fn watch(idle: Arc<Inactivity>) -> Self {
        Self {
            idle: Some(idle),
            ..Self::default()
        }
    }
    pub(crate) fn begin(&mut self) -> Arc<Operation> {
        self.requests.retain(|op| op.strong_count() != 0);
        let op = Arc::new(Operation {
            idle: self.idle.clone(),
            ..Operation::default()
        });
        self.requests.push(Arc::downgrade(&op));
        op
    }
    pub(crate) fn interrupt(&self, revoke: bool) {
        for op in self.requests.iter().filter_map(std::sync::Weak::upgrade) {
            if revoke {
                op.revoked.store(true, Ordering::Release);
            }
            op.cancelled.store(true, Ordering::Release);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_fresh_native_input_extends_a_live_session() {
        let idle = Arc::new(Inactivity::default());
        idle.input_at(42, 42);
        assert!(!idle.armed());
        idle.sync(true);
        assert!(idle.armed());
        idle.0.store(90, Ordering::Release);
        idle.sync(true);
        idle.input_at(60, 59);
        assert_eq!(idle.0.load(Ordering::Acquire), 90);
        idle.input_at(60, 61);
        idle.input_at(40, 62);
        assert_eq!(idle.0.load(Ordering::Acquire), 60 + Inactivity::LIMIT);
        idle.input_at(500, 500);
        assert_eq!(idle.0.load(Ordering::Acquire), 60 + Inactivity::LIMIT);
        idle.sync(false);
        assert!(!idle.armed());
        let op = InFlight::watch(idle.clone()).begin();
        let _scope = op.enter().unwrap();
        idle.0.store(boot_seconds().max(1), Ordering::Release);
        assert_eq!(checkpoint(), Err(CANCEL));
    }

    #[test]
    fn expiration_revokes_an_existing_write_scope() {
        let op = Arc::new(Operation::default());
        let _scope = op.enter().unwrap();
        assert_eq!(checkpoint(), Ok(()));
        op.expire_at(boot_seconds().max(1));
        assert_eq!(checkpoint(), Err(CANCEL));
    }

    #[test]
    fn authorization_is_scoped_to_one_request_on_one_worker() {
        let mut inflight = InFlight::default();
        assert_eq!(checkpoint(), Err(LOCKED));
        for lock in [false, true] {
            let op = inflight.begin();
            let scope = op.enter().unwrap();
            assert_eq!(checkpoint(), Ok(()));
            assert!(matches!(op.enter(), Err(LOCKED)));
            assert_eq!(std::thread::spawn(checkpoint).join().unwrap(), Err(LOCKED));
            inflight.interrupt(lock);
            assert_eq!(checkpoint(), Err(CANCEL));
            drop(scope);
            assert_eq!(checkpoint(), Err(LOCKED));
            assert!(matches!(op.enter(), Err(CANCEL)));
        }
    }
}
