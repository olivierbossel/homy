//! Everything that waits for the member's answer, as one list. What waits stays in its own app: each
//! source here only reads it, so an answer given in the app is an answer given in the Inbox. A new
//! kind of entry is a [`Thing`] and its source in [`list`].

use super::{InboxItem, InboxQuery, SELECT};
use crate::Result;
use crate::apps::AppId;
use crate::auth::AuthContext;
use crate::calendar::{self, Event};
use crate::spaces::Viewer;
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

/// How long what Homy accepted by itself is still shown.
const ACCEPTED_DAYS: i32 = 7;
/// The most documents in one answer; `documents_total` says how many there are.
const MAX_DOCUMENTS: i64 = 500;

/// What an entry is about.
#[derive(Debug, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[schema(as = InboxThing)]
pub enum Thing {
    /// A file that arrived: accept, edit or reject it.
    Document { item: Box<InboxItem> },
    /// An event the member is invited to.
    Event { event: Box<Event> },
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InboxEntry {
    pub id: Uuid,
    /// When it arrived.
    pub at: DateTime<Utc>,
    pub thing: Thing,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InboxFeed {
    /// What waits, the latest first.
    pub entries: Vec<InboxEntry>,
    /// Documents waiting or being read, whichever `entries` has.
    pub documents_total: i64,
    /// Files being read now.
    pub processing: i64,
    /// What Homy accepted by itself in the last days, the latest first.
    pub accepted: Vec<InboxItem>,
}

pub async fn list(db: &PgPool, ctx: &AuthContext) -> Result<InboxFeed> {
    let v = Viewer::of(ctx);
    let mut entries = Vec::new();

    let documents = super::list(
        db,
        &v,
        InboxQuery {
            status: None,
            limit: Some(MAX_DOCUMENTS),
        },
    )
    .await?;
    let counts = documents.counts;
    entries.extend(documents.items.into_iter().map(|item| InboxEntry {
        id: item.id,
        at: item.created_at,
        thing: Thing::Document {
            item: Box::new(item),
        },
    }));

    if ctx.apps.contains(AppId::Calendar) {
        let invitations = calendar::scheduling::invitations(db, &v).await?;
        entries.extend(invitations.into_iter().map(|event| InboxEntry {
            id: event.id,
            at: event.created_at,
            thing: Thing::Event {
                event: Box::new(event),
            },
        }));
    }

    entries.sort_by(|a, b| b.at.cmp(&a.at).then(b.id.cmp(&a.id)));
    Ok(InboxFeed {
        entries,
        documents_total: counts.review + counts.processing + counts.failed,
        processing: counts.processing,
        accepted: accepted(db, &v).await?,
    })
}

async fn accepted(db: &PgPool, v: &Viewer) -> Result<Vec<InboxItem>> {
    Ok(sqlx::query_as::<_, InboxItem>(&format!(
        "{SELECT} WHERE i.household_id = $1 AND i.status = 'filed' AND i.accepted_by_homy
           AND i.updated_at > now() - make_interval(days => $2) AND {}
         ORDER BY i.updated_at DESC LIMIT 100",
        Viewer::sql("i.space_id", 3)
    ))
    .bind(v.household_id)
    .bind(ACCEPTED_DAYS)
    .bind(v.bind_list())
    .fetch_all(db)
    .await?
    .into_iter()
    .map(InboxItem::scored)
    .collect())
}
