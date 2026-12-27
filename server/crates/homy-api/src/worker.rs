//! Background job handlers.

use crate::state::AppState;
use homy_core::{accounts, documents, inbox, mailboxes, photos, storage::place};
use homy_jobs::{Job, OnStopped, Worker};
use uuid::Uuid;

fn id_from(job: &Job, field: &str) -> Result<Uuid, String> {
    job.payload[field]
        .as_str()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("job payload is missing {field}"))
}

/// Puts what a stopped job worked on in a state members can act on.
struct Stopped(AppState);

#[async_trait::async_trait]
impl OnStopped for Stopped {
    async fn stopped(&self, job: &Job) {
        let AppState { db, storage, .. } = &self.0;
        if let Err(e) = homy_core::activity::stopped(db, storage, &job.kind, &job.payload).await {
            tracing::warn!(job = %job.id, kind = %job.kind, "stopped job: {e}");
        }
    }
}

/// The worker with every module's handlers registered.
pub fn worker(state: &AppState) -> Worker {
    let s = state.clone();
    Worker::builder(state.db.clone())
        .logs(state.logs.clone(), homy_core::activity::app_of)
        .retry(state.config.job_retry)
        .on_stopped(Stopped(state.clone()))
        .handler(documents::INDEX_JOB, move |job: Job| {
            let s = s.clone();
            async move {
                let id = id_from(&job, "document_id")?;
                let reindex = job.payload["reindex"].as_bool().unwrap_or(false);
                let result =
                    documents::index(&s.db, &s.storage, &s.config.ai, &s.models, id, reindex)
                        .await;
                if result.is_err() && job.attempts >= job.max_attempts {
                    let _ = documents::mark_failed(&s.db, id).await;
                }
                result.map_err(|e| e.to_string())
            }
        })
        .handler(documents::text_layers::JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let hid = job.household_id.ok_or("job has no household")?;
                    documents::text_layers::run_batch(
                        &s.db,
                        &s.storage,
                        &s.config.ai,
                        &s.models,
                        hid,
                    )
                    .await
                    .map_err(|e| e.to_string())
                }
            }
        })
        .handler(documents::translations::JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let id = id_from(&job, "translation_id")?;
                    let result =
                        documents::translations::run(&s.db, &s.config.ai, &s.models, id).await;
                    if result.is_err() && job.attempts >= job.max_attempts {
                        let _ = documents::translations::mark_failed(&s.db, id).await;
                    }
                    result.map_err(|e| e.to_string())
                }
            }
        })
        .handler(documents::meaning::JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let hid = job.household_id.ok_or("job has no household")?;
                    documents::meaning::run_batch(&s.db, &s.config.ai, &s.models, hid)
                        .await
                        .map_err(|e| e.to_string())
                }
            }
        })
        .handler(homy_core::apps::money::merchants::LINK_JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let hid = job.household_id.ok_or("job has no household")?;
                    homy_core::apps::money::merchants::link_pending(&s.db, hid)
                        .await
                        .map(|n| tracing::info!(household = %hid, linked = n, "merchants linked"))
                        .map_err(|e| e.to_string())
                }
            }
        })
        .handler(accounts::CATEGORIZE_JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let hid = job.household_id.ok_or("job has no household")?;
                    accounts::categorize(&s.db, &s.config.ai, &s.models, hid)
                        .await
                        .map(|n| tracing::info!(household = %hid, categorized = n, "transactions categorized"))
                        .map_err(|e| e.to_string())
                }
            }
        })
        .handler(inbox::PROCESS_JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let id = id_from(&job, "item_id")?;
                    let result = inbox::process(&s.db, &s.storage, &s.config.ai, &s.models, id).await;
                    if let Err(e) = &result
                        && job.attempts >= job.max_attempts
                    {
                        let _ = inbox::mark_failed(&s.db, id, &e.to_string()).await;
                    }
                    result.map_err(|e| e.to_string())
                }
            }
        })
        .handler(mailboxes::POLL_JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let id = id_from(&job, "mailbox_id")?;
                    mailboxes::poll(&s.db, &s.config.calendar_providers, &s.storage, &s.config.ai, Some(&s.models), s.config.max_upload_bytes, id)
                        .await
                        .map(|c| {
                            if c.read > 0 {
                                tracing::info!(mailbox = %id, read = c.read, picked = c.picked, "mail checked");
                            }
                        })
                        .map_err(|e| e.to_string())
                }
            }
        })
        .handler(photos::THUMB_JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let id = id_from(&job, "photo_id")?;
                    let result = photos::make_thumbnail(&s.db, &s.storage, id).await;
                    if result.is_err() && job.attempts >= job.max_attempts {
                        let _ = photos::mark_failed(&s.db, id).await;
                    }
                    result.map_err(|e| e.to_string())
                }
            }
        })
        .handler(photos::analysis::ANALYZE_JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let id = id_from(&job, "photo_id")?;
                    photos::analysis::analyze(&s.db, &s.storage, &s.config.ai, &s.models, id)
                        .await
                        .map_err(|e| e.to_string())
                }
            }
        })
        .handler(photos::analysis::BACKFILL_JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let hid = job.household_id.ok_or("job has no household")?;
                    photos::analysis::backfill_batch(&s.db, &s.storage, &s.config.ai, &s.models, hid)
                        .await
                        .map_err(|e| e.to_string())
                }
            }
        })
        .handler(photos::analysis::FACES_BACK_JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let person = id_from(&job, "person_id")?;
                    let after = job.payload["after"].as_str().and_then(|a| a.parse().ok());
                    photos::analysis::faces_back_batch(&s.db, &s.storage, &s.models, person, after)
                        .await
                        .map_err(|e| e.to_string())
                }
            }
        })
        .handler(photos::compression::COMPRESS_JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let id = id_from(&job, "photo_id")?;
                    let force = job.payload["force"].as_bool().unwrap_or(false);
                    photos::compression::compress_with(&s.db, &s.storage, id, force)
                        .await
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                }
            }
        })
        .handler(photos::compression::LIBRARY_JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let hid = job.household_id.ok_or("job has no household")?;
                    photos::compression::library_batch(&s.db, &s.storage, hid)
                        .await
                        .map_err(|e| e.to_string())
                }
            }
        })
        .handler(place::PLACE_JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let id = id_from(&job, "file_id")?;
                    place::place(&s.db, &s.storage, id)
                        .await
                        .map_err(|e| e.to_string())
                }
            }
        })
        .handler(homy_core::portable::EXPORT_JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let id = id_from(&job, "export_id")?;
                    homy_core::portable::export::run(&s.db, &s.storage, id)
                        .await
                        .map_err(|e| e.to_string())
                }
            }
        })
        .handler(homy_core::portable::IMPORT_JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let id = id_from(&job, "import_id")?;
                    homy_core::portable::import::run(&s.db, &s.storage, id)
                        .await
                        .map_err(|e| e.to_string())
                }
            }
        })
        .handler(homy_core::storage::import::SCAN_JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let id = id_from(&job, "import_id")?;
                    homy_core::storage::import::scan(&s.db, &s.storage, id)
                        .await
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                }
            }
        })
        .handler(place::DELETE_JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let location = id_from(&job, "location_id")?;
                    let key = job.payload["key"].as_str().ok_or("job payload is missing key")?;
                    place::delete(&s.db, &s.storage, location, key)
                        .await
                        .map_err(|e| e.to_string())
                }
            }
        })
        .handler(homy_core::calendar::scheduling::INVITE_JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let id = id_from(&job, "event_id")?;
                    // Answer links point at the address the change came from, else the public one.
                    let base = job.payload["base_url"]
                        .as_str()
                        .map(str::to_string)
                        .or_else(|| s.public_url());
                    homy_core::calendar::scheduling::send_invites(
                        &s.db,
                        s.config.mail.as_ref(),
                        s.storage.key(),
                        id,
                        base.as_deref(),
                    )
                    .await
                    .map(|n| if n > 0 { tracing::info!(event = %id, sent = n, "invitations sent") })
                    .map_err(|e| e.to_string())
                }
            }
        })
        .handler(homy_core::calendar::scheduling::CANCEL_JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let input = serde_json::from_value(job.payload.clone())
                        .map_err(|e| format!("bad cancel job: {e}"))?;
                    homy_core::calendar::scheduling::send_cancel(s.config.mail.as_ref(), input)
                        .await
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                }
            }
        })
        .handler(homy_core::calendar::providers::SYNC_JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let id = id_from(&job, "calendar_id")?;
                    let p = &s.config.calendar_providers;
                    homy_core::calendar::providers::run_sync(&s.db, p, s.storage.key(), id)
                        .await
                        .map_err(|e| e.to_string())
                }
            }
        })
        .handler(homy_core::contacts::remote::SYNC_JOB, {
            let s = state.clone();
            move |job: Job| {
                let s = s.clone();
                async move {
                    let id = id_from(&job, "address_book_id")?;
                    let p = &s.config.calendar_providers;
                    homy_core::contacts::remote::run_sync(&s.db, p, s.storage.key(), id)
                        .await
                        .map_err(|e| e.to_string())
                }
            }
        })
        .build()
}
