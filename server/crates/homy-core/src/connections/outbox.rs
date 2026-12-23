//! Messages the assistant prepared to send. Nothing leaves until the member sends it, in the app
//! or by answering yes in their chat; an unconfirmed message expires after an hour.

use super::{
    MailAccess,
    mail::{self, Account, Outgoing},
    oauth::Providers,
};
use crate::{Error, Result, auth::AuthContext, new_id, secret::ServerKey};
use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

/// How long a prepared message waits for its member.
pub const EXPIRES_AFTER: Duration = Duration::hours(1);

/// A message waiting for its member's confirmation.
#[derive(Debug, Clone, Serialize, ToSchema, FromRow)]
pub struct PendingMail {
    pub id: Uuid,
    pub connection_id: Uuid,
    /// The account it is sent from.
    pub account: String,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub subject: String,
    pub body: String,
    /// It answers a message.
    pub is_reply: bool,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

const SELECT: &str = "SELECT o.id, o.connection_id, c.account, o.to_addrs AS to, o.cc_addrs AS cc,
    o.subject, o.body, o.in_reply_to IS NOT NULL AS is_reply, o.created_at, o.expires_at
    FROM mail_outbox o JOIN connections c ON c.id = o.connection_id";

pub(crate) async fn create(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
    acc: &Account,
    o: &Outgoing,
) -> Result<PendingMail> {
    o.check()?;
    let id = new_id();
    sqlx::query(
        "INSERT INTO mail_outbox (id, household_id, user_id, connection_id, to_addrs, cc_addrs,
             subject, body, in_reply_to, references_ids, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
    )
    .bind(id)
    .bind(household_id)
    .bind(user_id)
    .bind(acc.id)
    .bind(&o.to)
    .bind(&o.cc)
    .bind(&o.subject)
    .bind(&o.body)
    .bind(&o.in_reply_to)
    .bind(&o.references)
    .bind(Utc::now() + EXPIRES_AFTER)
    .execute(db)
    .await?;
    get(db, household_id, user_id, id).await
}

async fn get(db: &PgPool, household_id: Uuid, user_id: Uuid, id: Uuid) -> Result<PendingMail> {
    sqlx::query_as(&format!(
        "{SELECT} WHERE o.id = $1 AND o.household_id = $2 AND o.user_id = $3"
    ))
    .bind(id)
    .bind(household_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("message"))
}

/// The member's messages waiting for confirmation, oldest first.
pub async fn list(db: &PgPool, ctx: &AuthContext) -> Result<Vec<PendingMail>> {
    pending(db, ctx.household_id, ctx.user_id).await
}

pub(crate) async fn pending(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<PendingMail>> {
    Ok(sqlx::query_as(&format!(
        "{SELECT} WHERE o.household_id = $1 AND o.user_id = $2 AND o.status = 'pending'
           AND o.expires_at > now()
         ORDER BY o.created_at, o.id"
    ))
    .bind(household_id)
    .bind(user_id)
    .fetch_all(db)
    .await?)
}

/// Why a message can't be sent or cancelled: 404 when it isn't the member's, 409 otherwise.
async fn refuse(db: &PgPool, household_id: Uuid, user_id: Uuid, id: Uuid) -> Error {
    let row: std::result::Result<Option<(String, DateTime<Utc>)>, _> = sqlx::query_as(
        "SELECT status, expires_at FROM mail_outbox
         WHERE id = $1 AND household_id = $2 AND user_id = $3",
    )
    .bind(id)
    .bind(household_id)
    .bind(user_id)
    .fetch_optional(db)
    .await;
    match row {
        Err(e) => e.into(),
        Ok(None) => Error::not_found("message"),
        Ok(Some((status, _))) if status == "pending" => Error::Conflict(
            "this message expired without being sent: ask the assistant to prepare it again".into(),
        ),
        Ok(Some((status, _))) => Error::Conflict(format!("this message was already {status}")),
    }
}

/// Send a waiting message through its account. On failure it waits again, with the error.
pub async fn send(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    household_id: Uuid,
    user_id: Uuid,
    id: Uuid,
) -> Result<PendingMail> {
    let claimed: Option<PendingMail> = sqlx::query_as(&format!(
        "WITH claimed AS (
             UPDATE mail_outbox SET status = 'sending'
             WHERE id = $1 AND household_id = $2 AND user_id = $3 AND status = 'pending'
               AND expires_at > now()
             RETURNING id)
         {SELECT} JOIN claimed ON claimed.id = o.id"
    ))
    .bind(id)
    .bind(household_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    let Some(m) = claimed else {
        return Err(refuse(db, household_id, user_id, id).await);
    };
    let result = deliver(db, p, key, household_id, user_id, &m).await;
    match &result {
        Ok(()) => {
            sqlx::query(
                "UPDATE mail_outbox SET status = 'sent', sent_at = now(), error = NULL
                 WHERE id = $1",
            )
            .bind(id)
            .execute(db)
            .await?;
        }
        Err(e) => {
            sqlx::query("UPDATE mail_outbox SET status = 'pending', error = $2 WHERE id = $1")
                .bind(id)
                .bind(e.to_string())
                .execute(db)
                .await?;
        }
    }
    result.map(|()| m)
}

async fn deliver(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    household_id: Uuid,
    user_id: Uuid,
    m: &PendingMail,
) -> Result<()> {
    // The member confirms, so their own policy doesn't cap it; the account's access still does.
    let acc = mail::accounts(db, household_id, user_id, true)
        .await?
        .into_iter()
        .find(|a| a.id == m.connection_id)
        .filter(|a| a.access >= MailAccess::Send)
        .ok_or_else(|| {
            Error::Forbidden("this account no longer lets the assistant send mail".into())
        })?;
    let (in_reply_to, references): (Option<String>, Option<String>) =
        sqlx::query_as("SELECT in_reply_to, references_ids FROM mail_outbox WHERE id = $1")
            .bind(m.id)
            .fetch_one(db)
            .await?;
    let msg = Outgoing {
        from: acc.address.clone(),
        to: m.to.clone(),
        cc: m.cc.clone(),
        subject: m.subject.clone(),
        body: m.body.clone(),
        in_reply_to,
        references,
    }
    .build()?;
    mail::deliver(db, p, key, &acc, msg).await
}

/// Cancel a waiting message.
pub async fn cancel(db: &PgPool, household_id: Uuid, user_id: Uuid, id: Uuid) -> Result<()> {
    let r = sqlx::query(
        "UPDATE mail_outbox SET status = 'cancelled'
         WHERE id = $1 AND household_id = $2 AND user_id = $3 AND status = 'pending'",
    )
    .bind(id)
    .bind(household_id)
    .bind(user_id)
    .execute(db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(refuse(db, household_id, user_id, id).await);
    }
    Ok(())
}
