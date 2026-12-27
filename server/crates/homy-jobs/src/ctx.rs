//! What a running job knows of itself: its progress, and whether it was asked to stop.

use crate::Job;
use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

tokio::task_local! {
    pub(crate) static CURRENT: JobCtx;
}

thread_local! {
    static KILL: RefCell<Option<JobCtx>> = const { RefCell::new(None) };
}

/// Shared by a job's handler and the worker that runs it.
#[derive(Clone)]
pub struct JobCtx(pub(crate) Arc<Inner>);

pub(crate) struct Inner {
    done: AtomicI64,
    /// Negative while unknown.
    total: AtomicI64,
    /// Asked to stop after the item at hand.
    pub(crate) pause: AtomicBool,
    /// Stopped: programs it started must end.
    pub(crate) kill: AtomicBool,
}

impl Default for JobCtx {
    fn default() -> Self {
        Self(Arc::new(Inner {
            done: AtomicI64::new(0),
            total: AtomicI64::new(-1),
            pause: AtomicBool::new(false),
            kill: AtomicBool::new(false),
        }))
    }
}

/// The job this code runs in. Outside of one (a test, a request), a context nobody reads.
pub fn current() -> JobCtx {
    CURRENT.try_with(Clone::clone).unwrap_or_default()
}

impl JobCtx {
    pub(crate) fn of(job: &Job) -> Self {
        let ctx = Self::default();
        ctx.0.done.store(job.progress_done, Ordering::Relaxed);
        ctx.0
            .total
            .store(job.progress_total.unwrap_or(-1), Ordering::Relaxed);
        ctx
    }

    /// How far it has come: items done, of how many when known.
    pub fn progress(&self) -> (i64, Option<i64>) {
        let total = self.0.total.load(Ordering::Relaxed);
        (
            self.0.done.load(Ordering::Relaxed),
            (total >= 0).then_some(total),
        )
    }

    /// Say how far it has come.
    pub fn set(&self, done: i64, total: i64) {
        self.0.done.store(done, Ordering::Relaxed);
        self.0.total.store(total, Ordering::Relaxed);
    }

    /// At the start of a turn: how many items are left, on top of those done in earlier turns.
    pub fn left(&self, items: i64) {
        let done = self.progress().0;
        self.set(done, done + items);
    }

    /// Some more items are done.
    pub fn step(&self, items: i64) {
        self.0.done.fetch_add(items, Ordering::Relaxed);
    }

    /// Whether to end this turn after the item at hand: a manager paused the job.
    pub fn should_stop(&self) -> bool {
        self.0.pause.load(Ordering::Relaxed)
    }
}

/// `spawn_blocking` for a job's work: what it runs can ask [`killed`] whether the job was stopped.
pub fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> tokio::task::JoinHandle<T> {
    let ctx = current();
    let action = homy_logs::current();
    tokio::task::spawn_blocking(move || {
        KILL.with(|k| *k.borrow_mut() = Some(ctx));
        let out = homy_logs::blocking_scope(action, f);
        KILL.with(|k| *k.borrow_mut() = None);
        out
    })
}

/// Inside [`blocking`]: whether the job was stopped, so a program it waits for must be ended.
pub fn killed() -> bool {
    KILL.with(|k| {
        k.borrow()
            .as_ref()
            .is_some_and(|c| c.0.kill.load(Ordering::Relaxed))
    })
}
