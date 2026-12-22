//! Background job handlers.

use crate::state::AppState;
use homy_core::documents;
use homy_jobs::{Job, Worker};
use uuid::Uuid;

fn id_from(job: &Job, field: &str) -> Result<Uuid, String> {
    job.payload[field]
        .as_str()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("job payload is missing {field}"))
}

/// The worker with every module's handlers registered.
pub fn worker(state: &AppState) -> Worker {
    let s = state.clone();
    Worker::builder(state.db.clone())
        .handler(documents::INDEX_JOB, move |job: Job| {
            let s = s.clone();
            async move {
                let id = id_from(&job, "document_id")?;
                let result = documents::index(&s.db, &s.storage, &s.config.ai, id).await;
                if result.is_err() && job.attempts >= job.max_attempts {
                    let _ = documents::mark_failed(&s.db, id).await;
                }
                result.map_err(|e| e.to_string())
            }
        })
        .build()
}
