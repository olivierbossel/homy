//! Whose action the running code belongs to.

use crate::Logs;
use std::cell::RefCell;
use std::future::Future;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

tokio::task_local! {
    static CURRENT: Ctx;
    static QUIET: ();
}
thread_local! {
    static BLOCKING: RefCell<Option<Ctx>> = const { RefCell::new(None) };
}

/// What is known of the action. Filled in as it is learnt: a request starts with its route, then
/// signing in adds the member and household, then opening an item its space.
#[derive(Debug, Clone, Default)]
pub struct Data {
    pub trace_id: Option<Uuid>,
    /// `server`, `job`, `app` or `agent`.
    pub source: Option<&'static str>,
    pub household_id: Option<Uuid>,
    pub space_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
    pub token_id: Option<Uuid>,
    pub app: Option<&'static str>,
    pub route: Option<String>,
    pub job_id: Option<Uuid>,
    pub item_id: Option<Uuid>,
}

#[derive(Debug, Clone)]
pub struct Ctx(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    logs: Logs,
    data: Mutex<Data>,
}

impl Ctx {
    /// An action whose entries go to `logs`. Without a trace it starts one.
    pub fn new(logs: &Logs, mut data: Data) -> Self {
        data.trace_id.get_or_insert_with(Uuid::now_v7);
        Self(Arc::new(Inner {
            logs: logs.clone(),
            data: Mutex::new(data),
        }))
    }

    pub fn data(&self) -> Data {
        self.0
            .data
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn logs(&self) -> &Logs {
        &self.0.logs
    }

    pub fn set(&self, f: impl FnOnce(&mut Data)) {
        f(&mut self.0.data.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

/// The action this code runs for.
pub fn current() -> Option<Ctx> {
    CURRENT
        .try_with(Clone::clone)
        .ok()
        .or_else(|| BLOCKING.try_with(|b| b.borrow().clone()).ok().flatten())
}

/// Say more about the action this code runs for. Nothing happens outside of one.
pub fn set(f: impl FnOnce(&mut Data)) {
    if let Some(c) = current() {
        c.set(f);
    }
}

pub async fn scope<F: Future>(ctx: Ctx, f: F) -> F::Output {
    CURRENT.scope(ctx, f).await
}

/// Run `f` as an action of its own: each turn of a scheduler.
pub async fn new_trace<F: Future>(logs: &Logs, f: F) -> F::Output {
    let data = Data {
        source: Some("server"),
        ..Data::default()
    };
    scope(Ctx::new(logs, data), f).await
}

/// Run `f` as an action of its own, started from the current one (a chat's message from the loop
/// that receives them). It knows what the current one does, and what `more` adds.
pub async fn subtrace<F: Future>(more: impl FnOnce(&mut Data), f: F) -> F::Output {
    let Some(c) = current() else { return f.await };
    let mut data = c.data();
    data.trace_id = None;
    more(&mut data);
    scope(Ctx::new(c.logs(), data), f).await
}

/// `tokio::spawn` that stays part of the action.
pub fn spawn<F>(f: F) -> tokio::task::JoinHandle<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    match current() {
        Some(c) => tokio::spawn(scope(c, f)),
        None => tokio::spawn(f),
    }
}

/// Inside `spawn_blocking`: run `f` for `ctx`, taken with [`current`] before.
pub fn blocking_scope<T>(ctx: Option<Ctx>, f: impl FnOnce() -> T) -> T {
    struct Reset(Option<Ctx>);
    impl Drop for Reset {
        fn drop(&mut self) {
            BLOCKING.with(|b| *b.borrow_mut() = self.0.take());
        }
    }
    let _reset = Reset(BLOCKING.with(|b| b.replace(ctx)));
    f()
}

/// Run `f` without keeping what it logs: writing the logs, which must not log itself.
pub async fn quietly<F: Future>(f: F) -> F::Output {
    QUIET.scope((), f).await
}

pub(crate) fn is_quiet() -> bool {
    QUIET.try_with(|_| ()).is_ok()
}
