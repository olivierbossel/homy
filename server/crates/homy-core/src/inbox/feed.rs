//! Everything that waits for the member's answer, as one list. What waits stays in its own app: each
//! source here only reads it, so an answer given in the app is an answer given in the Inbox. A new
//! kind of entry is a [`Thing`] and its source in [`list`].

use super::invitations::{self, MailInvitation};
use super::notices::{self, About, GivenTask};
use super::{InboxItem, InboxQuery, SELECT};
use crate::Result;
use crate::approvals::{self, Approval, PendingLink};
use crate::apps::AppId;
use crate::auth::AuthContext;
use crate::calendar::{self, Event};
use crate::chores::{self, PendingChore};
use crate::documents::entries::{self, WaitingEntry};
use crate::photos::shared::{self, VisitorPhoto};
use crate::rewards::wins::{self, RewardWin};
use crate::shared_items::SharedItem;
use crate::spaces::{SpaceInfo, Viewer};
use crate::subscriptions::{self, SubscriptionSuggestion};
use chrono::{DateTime, NaiveTime, Utc};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

/// How long what Homy accepted by itself is still shown.
const ACCEPTED_DAYS: i32 = 7;
/// The most documents in one answer; `documents_total` says how many there are.
const MAX_DOCUMENTS: i64 = 500;

/// Payments of the same amount before one is worth a question here. The page of subscriptions also
/// suggests what is less sure, such as fuel or groceries.
const MIN_PAYMENTS: i64 = 3;

/// What an entry is about.
#[derive(Debug, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[schema(as = InboxThing)]
pub enum Thing {
    /// A file that arrived: accept, edit or reject it.
    Document { item: Box<InboxItem> },
    /// An event the member is invited to.
    Event { event: Box<Event> },
    /// An event the member is invited to by email, a change of it, or its cancellation.
    MailInvitation { invitation: Box<MailInvitation> },
    /// A document or photo a child asked to share.
    Approval { approval: Approval },
    /// A link a child made, which opens once a guardian agrees.
    Link { link: PendingLink },
    /// A chore a child ticked.
    Chore { chore: PendingChore },
    /// Something with a reward that someone says is done (a task, a challenge).
    Reward { win: Box<RewardWin> },
    /// What one visitor sent to an album through its link.
    VisitorPhotos {
        album_id: Uuid,
        album_name: String,
        visitor_name: Option<String>,
        photos: Vec<VisitorPhoto>,
    },
    /// Something a document just read could give another app.
    DocumentEntry { suggestion: WaitingEntry },
    /// What someone shared with the member, by one person in one go. Nothing to decide.
    Shared {
        by_name: String,
        space_id: Uuid,
        items: Vec<SharedItem>,
        /// For `POST /inbox/notices/read`.
        notices: Vec<Uuid>,
    },
    /// A space the member was added to. Nothing to decide.
    Space {
        by_name: String,
        space: Box<SpaceInfo>,
        notices: Vec<Uuid>,
    },
    /// A task given to the member. Nothing to decide.
    Task {
        by_name: String,
        task: GivenTask,
        notices: Vec<Uuid>,
    },
    /// The member won something. Nothing to decide.
    Won {
        by_name: String,
        win: Box<RewardWin>,
        notices: Vec<Uuid>,
    },
    /// A payment that comes back regularly and isn't followed as a subscription.
    Subscription { suggestion: SubscriptionSuggestion },
}

/// The same id each time for what has none of its own.
fn stable_id(parts: &[&str]) -> Uuid {
    let mut hash = Sha256::new();
    for p in parts {
        hash.update(p.as_bytes());
        hash.update([0]);
    }
    let mut id = [0; 16];
    id.copy_from_slice(&hash.finalize()[..16]);
    Uuid::from_bytes(id)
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
        let mailed = invitations::list(db, ctx, &v).await?;
        entries.extend(mailed.into_iter().map(|invitation| InboxEntry {
            id: invitation.id,
            at: invitation.received_at,
            thing: Thing::MailInvitation {
                invitation: Box::new(invitation),
            },
        }));
    }

    entries.extend(
        approvals::list(db, ctx)
            .await?
            .into_iter()
            .map(|approval| InboxEntry {
                id: approval.id,
                at: approval.requested_at,
                thing: Thing::Approval { approval },
            }),
    );
    entries.extend(
        approvals::links(db, ctx)
            .await?
            .into_iter()
            .map(|link| InboxEntry {
                id: link.id,
                at: link.created_at,
                thing: Thing::Link { link },
            }),
    );
    if ctx.apps.contains(AppId::Chores) {
        entries.extend(
            chores::waiting(db, ctx)
                .await?
                .into_iter()
                .map(|chore| InboxEntry {
                    id: chore.completion_id,
                    at: chore.created_at,
                    thing: Thing::Chore { chore },
                }),
        );
    }
    if ctx.apps.contains(AppId::Rewards) {
        entries.extend(
            wins::waiting(db, ctx)
                .await?
                .into_iter()
                .map(|win| InboxEntry {
                    id: win.id,
                    at: win.created_at,
                    thing: Thing::Reward { win: Box::new(win) },
                }),
        );
    }
    if ctx.apps.contains(AppId::Photos) {
        entries.extend(visitors(shared::waiting(db, ctx, None).await?));
    }
    if ctx.apps.contains(AppId::Documents) {
        entries.extend(
            entries::waiting(db, &v)
                .await?
                .into_iter()
                .map(|s| InboxEntry {
                    id: stable_id(&["entry", &s.document_id.to_string(), s.entry.key()]),
                    at: s.at,
                    thing: Thing::DocumentEntry { suggestion: s },
                }),
        );
    }
    if ctx.apps.contains(AppId::Money) {
        let now = Utc::now();
        entries.extend(
            subscriptions::suggestions(db, &v, now.date_naive())
                .await?
                .into_iter()
                .filter(|s| s.same_amount && s.occurrences >= MIN_PAYMENTS)
                .map(|s| InboxEntry {
                    id: stable_id(&["subscription", &s.name.to_lowercase(), &s.currency]),
                    at: s.anchor_date.and_time(NaiveTime::MIN).and_utc().min(now),
                    thing: Thing::Subscription { suggestion: s },
                }),
        );
    }

    entries.extend(notices::list(db, ctx, &v).await?.into_iter().map(|told| {
        InboxEntry {
            // The first one told: it stays the same while others join the entry.
            id: told.ids.last().copied().unwrap_or_default(),
            at: told.at,
            thing: match told.about {
                About::Shared { space_id, items } => Thing::Shared {
                    by_name: told.by_name,
                    space_id,
                    items,
                    notices: told.ids,
                },
                About::Space(space) => Thing::Space {
                    by_name: told.by_name,
                    space,
                    notices: told.ids,
                },
                About::Task(task) => Thing::Task {
                    by_name: told.by_name,
                    task,
                    notices: told.ids,
                },
                About::Won(win) => Thing::Won {
                    by_name: told.by_name,
                    win,
                    notices: told.ids,
                },
            },
        }
    }));

    entries.sort_by(|a, b| b.at.cmp(&a.at).then(b.id.cmp(&a.id)));
    Ok(InboxFeed {
        entries,
        documents_total: counts.review + counts.processing + counts.failed,
        processing: counts.processing,
        accepted: accepted(db, &v).await?,
    })
}

/// One entry per album and visitor: a hundred photos of a wedding are one thing to answer.
fn visitors(photos: Vec<VisitorPhoto>) -> Vec<InboxEntry> {
    let mut groups: Vec<InboxEntry> = Vec::new();
    for p in photos {
        let same = groups.iter_mut().find(|g| {
            matches!(&g.thing, Thing::VisitorPhotos { album_id, visitor_name, .. }
                if *album_id == p.album_id && *visitor_name == p.visitor_name)
        });
        match same {
            Some(g) => {
                g.at = g.at.max(p.created_at);
                if let Thing::VisitorPhotos { photos, .. } = &mut g.thing {
                    photos.push(p);
                }
            }
            None => groups.push(InboxEntry {
                id: stable_id(&[
                    "visitor",
                    &p.album_id.to_string(),
                    p.visitor_name.as_deref().unwrap_or_default(),
                ]),
                at: p.created_at,
                thing: Thing::VisitorPhotos {
                    album_id: p.album_id,
                    album_name: p.album_name.clone(),
                    visitor_name: p.visitor_name.clone(),
                    photos: vec![p],
                },
            }),
        }
    }
    groups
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
