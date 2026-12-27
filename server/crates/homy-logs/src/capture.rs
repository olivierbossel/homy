//! Keeps `tracing` events: those of Homy's code, and warnings and errors of its libraries.

use crate::{ECHO, Entry, Level, ctx};
use serde_json::{Map, Value};
use std::fmt::Debug;
use tracing::field::{Field, Visit};
use tracing::{Event, Metadata, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::Context;

/// A layer for the server's subscriber.
pub struct Capture;

fn level_of(m: &Metadata<'_>) -> Level {
    match *m.level() {
        tracing::Level::ERROR => Level::Error,
        tracing::Level::WARN => Level::Warn,
        tracing::Level::INFO => Level::Info,
        _ => Level::Debug,
    }
}

fn wanted(m: &Metadata<'_>) -> bool {
    let target = m.target();
    if target == ECHO || *m.level() == tracing::Level::TRACE {
        return false;
    }
    target.starts_with("homy") || *m.level() <= tracing::Level::WARN
}

impl<S: Subscriber> Layer<S> for Capture {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let m = event.metadata();
        if !wanted(m) || ctx::is_quiet() {
            return;
        }
        let mut f = Fields::default();
        event.record(&mut f);
        let mut e = Entry::new(level_of(m), m.target().replace("::", "."), f.message);
        if e.level >= Level::Warn {
            e = e.code("log");
            if let (Some(file), Some(line)) = (m.file(), m.line()) {
                e = e.with("at", format!("{file}:{line}"));
            }
        }
        for (k, v) in f.rest {
            e = e.with(&k, v);
        }
        e.keep(ctx::current());
    }
}

#[derive(Default)]
struct Fields {
    message: String,
    rest: Map<String, Value>,
}

impl Visit for Fields {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        let text = format!("{value:?}");
        match field.name() {
            "message" => self.message = text,
            name => {
                self.rest.insert(name.into(), text.into());
            }
        }
    }
    fn record_str(&mut self, field: &Field, value: &str) {
        match field.name() {
            "message" => self.message = value.into(),
            name => {
                self.rest.insert(name.into(), value.into());
            }
        }
    }
    fn record_i64(&mut self, field: &Field, value: i64) {
        self.rest.insert(field.name().into(), value.into());
    }
    fn record_u64(&mut self, field: &Field, value: u64) {
        self.rest.insert(field.name().into(), value.into());
    }
    fn record_bool(&mut self, field: &Field, value: bool) {
        self.rest.insert(field.name().into(), value.into());
    }
}
