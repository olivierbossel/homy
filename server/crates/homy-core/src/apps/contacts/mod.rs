//! Household address book: contacts, linked activity, birthdays and vCard.

pub mod tools;
pub mod vcard;

use crate::apps::{AppId, AppSet};
use crate::calendar::Occurrence;
use crate::error::{Error, Result};
use crate::ics::local_to_utc;
use crate::invoices::double_option;
use crate::new_id;
use crate::spaces::Viewer;
use chrono::{DateTime, Datelike, Days, NaiveDate, NaiveTime, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use std::collections::BTreeMap;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use vcard::{Card, NO_YEAR};

const ACTIVITY_LIMIT: i64 = 20;

// ---------------------------------------------------------------- types

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct Contact {
    pub id: Uuid,
    pub uid: String,
    /// `person` or `organization`.
    pub kind: String,
    pub name: String,
    /// For people: where they work or which practice they belong to.
    pub organization: String,
    pub emails: Vec<String>,
    pub phones: Vec<String>,
    pub address: String,
    /// Year 1604 means the year is unknown.
    pub birthday: Option<NaiveDate>,
    pub notes: String,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct NewContact {
    pub name: String,
    /// `person` (default) or `organization`.
    pub kind: Option<String>,
    #[serde(default)]
    pub organization: String,
    #[serde(default)]
    pub emails: Vec<String>,
    #[serde(default)]
    pub phones: Vec<String>,
    #[serde(default)]
    pub address: String,
    pub birthday: Option<NaiveDate>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub favorite: bool,
}

/// Partial update; `birthday: null` clears it.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateContact {
    pub name: Option<String>,
    pub kind: Option<String>,
    pub organization: Option<String>,
    pub emails: Option<Vec<String>>,
    pub phones: Option<Vec<String>>,
    pub address: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<NaiveDate>)]
    pub birthday: Option<Option<NaiveDate>>,
    pub notes: Option<String>,
    pub tags: Option<Vec<String>>,
    pub favorite: Option<bool>,
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ContactQuery {
    /// Matches name, organisation, emails, phones and tags.
    pub q: Option<String>,
    /// Only favourites.
    pub favorite: Option<bool>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct LinkedInvoice {
    pub id: Uuid,
    pub payee: String,
    pub amount_minor: i64,
    pub currency: String,
    pub due_date: Option<NaiveDate>,
    pub status: String,
    pub paid_on: Option<NaiveDate>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct LinkedSubscription {
    pub id: Uuid,
    pub name: String,
    pub amount_minor: i64,
    pub currency: String,
    pub interval: String,
    pub interval_count: i32,
    pub status: String,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct LinkedDocument {
    pub id: Uuid,
    pub title: String,
    pub doc_date: Option<NaiveDate>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct LinkedEvent {
    pub id: Uuid,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    pub all_day: bool,
    pub recurring: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ContactActivity {
    pub invoices: Vec<LinkedInvoice>,
    /// Paid over the last 12 months, per currency.
    pub paid_last_year: BTreeMap<String, i64>,
    pub subscriptions: Vec<LinkedSubscription>,
    pub documents: Vec<LinkedDocument>,
    pub events: Vec<LinkedEvent>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct VcardImportResult {
    pub created: u32,
    pub updated: u32,
}

// ---------------------------------------------------------------- validation

fn clean_name(n: &str) -> Result<String> {
    let n = n.trim();
    if n.is_empty() {
        return Err(Error::validation("name is required"));
    }
    Ok(n.chars().take(200).collect())
}

fn check_kind(k: &str) -> Result<&str> {
    match k {
        "person" | "organization" => Ok(k),
        _ => Err(Error::validation("kind must be person or organization")),
    }
}

/// Trim, drop empties and duplicates (case-insensitive), keep order.
fn clean_list(v: Vec<String>, max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in v {
        let s = s.trim().to_string();
        if !s.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(&s)) {
            out.push(s.chars().take(200).collect());
        }
    }
    out.truncate(max);
    out
}

fn check_emails(v: Vec<String>) -> Result<Vec<String>> {
    let v = clean_list(v, 10);
    if let Some(bad) = v.iter().find(|e| !e.contains('@') || e.contains(' ')) {
        return Err(Error::validation(format!("not an email address: {bad}")));
    }
    Ok(v)
}

/// `%term%` for ILIKE, with wildcards escaped.
fn like(term: &str) -> String {
    let t = term
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{t}%")
}

// ---------------------------------------------------------------- CRUD

const COLUMNS: &str = "id, uid, kind, name, organization, emails, phones, address, birthday, notes, \
                       tags, favorite, created_at, updated_at";

pub async fn get(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<Contact> {
    sqlx::query_as::<_, Contact>(&format!(
        "SELECT {COLUMNS} FROM contacts WHERE id = $1 AND household_id = $2"
    ))
    .bind(id)
    .bind(household_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("contact"))
}

pub async fn list(db: &PgPool, household_id: Uuid, q: ContactQuery) -> Result<Vec<Contact>> {
    let term = q.q.as_deref().map(str::trim).filter(|t| !t.is_empty());
    sqlx::query_as::<_, Contact>(&format!(
        "SELECT {COLUMNS} FROM contacts
         WHERE household_id = $1
           AND ($2::bool IS NOT TRUE OR favorite)
           AND ($3::text IS NULL
                OR name ILIKE $3 OR organization ILIKE $3
                OR array_to_string(emails, ' ') ILIKE $3
                OR regexp_replace(array_to_string(phones, ' '), '\\s', '', 'g')
                   ILIKE regexp_replace($3, '\\s', '', 'g')
                OR array_to_string(tags, ' ') ILIKE $3
                OR similarity(name, $4) > 0.4)
         ORDER BY lower(name)
         LIMIT 1000"
    ))
    .bind(household_id)
    .bind(q.favorite)
    .bind(term.map(like))
    .bind(term.unwrap_or_default())
    .fetch_all(db)
    .await
    .map_err(Into::into)
}

pub async fn create(db: &PgPool, household_id: Uuid, input: NewContact) -> Result<Contact> {
    let id = new_id();
    sqlx::query_as::<_, Contact>(&format!(
        "INSERT INTO contacts (id, household_id, uid, kind, name, organization, emails, phones,
                               address, birthday, notes, tags, favorite)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
         RETURNING {COLUMNS}"
    ))
    .bind(id)
    .bind(household_id)
    .bind(format!("{id}@homy"))
    .bind(check_kind(input.kind.as_deref().unwrap_or("person"))?)
    .bind(clean_name(&input.name)?)
    .bind(input.organization.trim())
    .bind(check_emails(input.emails)?)
    .bind(clean_list(input.phones, 10))
    .bind(input.address.trim())
    .bind(input.birthday)
    .bind(input.notes.trim())
    .bind(clean_list(input.tags, 20))
    .bind(input.favorite)
    .fetch_one(db)
    .await
    .map_err(Into::into)
}

pub async fn update(
    db: &PgPool,
    household_id: Uuid,
    id: Uuid,
    input: UpdateContact,
) -> Result<Contact> {
    let cur = get(db, household_id, id).await?;
    let kind = match input.kind {
        Some(k) => check_kind(&k)?.to_string(),
        None => cur.kind,
    };
    sqlx::query_as::<_, Contact>(&format!(
        "UPDATE contacts SET kind = $3, name = $4, organization = $5, emails = $6, phones = $7,
                address = $8, birthday = $9, notes = $10, tags = $11, favorite = $12
         WHERE id = $1 AND household_id = $2
         RETURNING {COLUMNS}"
    ))
    .bind(id)
    .bind(household_id)
    .bind(kind)
    .bind(clean_name(input.name.as_deref().unwrap_or(&cur.name))?)
    .bind(
        input
            .organization
            .as_deref()
            .unwrap_or(&cur.organization)
            .trim(),
    )
    .bind(check_emails(input.emails.unwrap_or(cur.emails))?)
    .bind(clean_list(input.phones.unwrap_or(cur.phones), 10))
    .bind(input.address.as_deref().unwrap_or(&cur.address).trim())
    .bind(input.birthday.unwrap_or(cur.birthday))
    .bind(input.notes.as_deref().unwrap_or(&cur.notes).trim())
    .bind(clean_list(input.tags.unwrap_or(cur.tags), 20))
    .bind(input.favorite.unwrap_or(cur.favorite))
    .fetch_one(db)
    .await
    .map_err(Into::into)
}

pub async fn delete(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<()> {
    let r = sqlx::query("DELETE FROM contacts WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(household_id)
        .execute(db)
        .await?;
    if r.rows_affected() == 0 {
        return Err(Error::not_found("contact"));
    }
    Ok(())
}

// ---------------------------------------------------------------- activity

/// Records that mention the contact's name or organisation.
/// What mentions a contact, in the apps that are on (bills, subscriptions, documents, events).
pub async fn activity(
    db: &PgPool,
    v: &Viewer,
    apps: AppSet,
    id: Uuid,
    today: NaiveDate,
) -> Result<ContactActivity> {
    let mut a = all_activity(db, v, id, today).await?;
    if !apps.contains(AppId::Money) {
        a.invoices.clear();
        a.paid_last_year.clear();
        a.subscriptions.clear();
    }
    if !apps.contains(AppId::Documents) {
        a.documents.clear();
    }
    if !apps.contains(AppId::Calendar) {
        a.events.clear();
    }
    Ok(a)
}

async fn all_activity(
    db: &PgPool,
    v: &Viewer,
    id: Uuid,
    today: NaiveDate,
) -> Result<ContactActivity> {
    let household_id = v.household_id;
    let c = get(db, household_id, id).await?;
    let terms: Vec<String> = [c.name.as_str(), c.organization.as_str()]
        .into_iter()
        .map(str::trim)
        .filter(|t| t.chars().count() >= 3)
        .map(like)
        .collect();
    if terms.is_empty() {
        return Ok(ContactActivity {
            invoices: vec![],
            paid_last_year: BTreeMap::new(),
            subscriptions: vec![],
            documents: vec![],
            events: vec![],
        });
    }
    let invoices = sqlx::query_as::<_, LinkedInvoice>(
        "SELECT id, payee, amount_minor, currency, due_date, status, paid_on FROM invoices
         WHERE household_id = $1 AND payee ILIKE ANY($2)
         ORDER BY coalesce(due_date, issue_date, created_at::date) DESC
         LIMIT $3",
    )
    .bind(household_id)
    .bind(&terms)
    .bind(ACTIVITY_LIMIT)
    .fetch_all(db)
    .await?;
    let paid: Vec<(String, i64)> = sqlx::query_as(
        "SELECT currency, sum(amount_minor)::bigint FROM invoices
         WHERE household_id = $1 AND payee ILIKE ANY($2) AND status = 'paid'
           AND coalesce(paid_on, due_date, created_at::date) > $3
         GROUP BY currency",
    )
    .bind(household_id)
    .bind(&terms)
    .bind(today - Days::new(365))
    .fetch_all(db)
    .await?;
    let subscriptions = sqlx::query_as::<_, LinkedSubscription>(
        "SELECT id, name, amount_minor, currency, interval, interval_count, status
         FROM subscriptions WHERE household_id = $1 AND name ILIKE ANY($2)
         ORDER BY status = 'cancelled', lower(name) LIMIT $3",
    )
    .bind(household_id)
    .bind(&terms)
    .bind(ACTIVITY_LIMIT)
    .fetch_all(db)
    .await?;
    let documents = sqlx::query_as::<_, LinkedDocument>(&format!(
        "SELECT id, title, doc_date, created_at FROM documents
         WHERE household_id = $1 AND {}
           AND (title ILIKE ANY($2) OR left(content_text, 2000) ILIKE ANY($2))
         ORDER BY coalesce(doc_date, created_at::date) DESC LIMIT $3",
        Viewer::sql("owner_id", 4)
    ))
    .bind(household_id)
    .bind(&terms)
    .bind(ACTIVITY_LIMIT)
    .bind(v.bind())
    .fetch_all(db)
    .await?;
    let events = sqlx::query_as::<_, LinkedEvent>(&format!(
        "SELECT id, title, starts_at, all_day, rrule IS NOT NULL AS recurring FROM events
         WHERE household_id = $1 AND {} AND (title ILIKE ANY($2) OR location ILIKE ANY($2))
           AND (ends_at >= $3 OR rrule IS NOT NULL)
         ORDER BY starts_at LIMIT $4",
        Viewer::sql("owner_id", 5)
    ))
    .bind(household_id)
    .bind(&terms)
    .bind(local_to_utc(today.and_time(NaiveTime::MIN), chrono_tz::UTC))
    .bind(ACTIVITY_LIMIT)
    .bind(v.bind())
    .fetch_all(db)
    .await?;
    Ok(ContactActivity {
        invoices,
        paid_last_year: paid.into_iter().collect(),
        subscriptions,
        documents,
        events,
    })
}

// ---------------------------------------------------------------- birthdays

/// The birthday's date in `year` (29 Feb falls on 28 Feb in other years).
pub fn birthday_in(b: NaiveDate, year: i32) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(year, b.month(), b.day())
        .or_else(|| NaiveDate::from_ymd_opt(year, b.month(), b.day() - 1))
}

/// Birthdays within `[from, to]` as all-day calendar items.
pub async fn birthday_items(
    db: &PgPool,
    household_id: Uuid,
    from: NaiveDate,
    to: NaiveDate,
    tz: Tz,
) -> Result<Vec<Occurrence>> {
    let rows: Vec<(Uuid, String, NaiveDate)> = sqlx::query_as(
        "SELECT id, name, birthday FROM contacts
         WHERE household_id = $1 AND birthday IS NOT NULL",
    )
    .bind(household_id)
    .fetch_all(db)
    .await?;
    let mut out = Vec::new();
    for (id, name, b) in rows {
        for year in from.year()..=to.year() {
            let Some(d) = birthday_in(b, year) else {
                continue;
            };
            if d < from || d > to || (b.year() != NO_YEAR && year < b.year()) {
                continue;
            }
            let midnight = |d: NaiveDate| local_to_utc(d.and_time(NaiveTime::MIN), tz);
            out.push(Occurrence {
                id: format!("birthday:{id}:{year}"),
                kind: "birthday".into(),
                ref_id: id,
                title: name.clone(),
                starts_at: midnight(d),
                ends_at: midnight(d + Days::new(1)),
                all_day: true,
                date: d,
                end_date: d,
                location: String::new(),
                recurring: true,
                amount_minor: None,
                currency: None,
                age: (b.year() != NO_YEAR).then(|| year - b.year()),
                owner_id: None,
                calendar_id: None,
                color: None,
                invited: false,
            });
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- vCard

/// Import contacts from a vCard file, updating those whose UID already exists.
pub async fn import_vcard(
    db: &PgPool,
    household_id: Uuid,
    bytes: &[u8],
) -> Result<VcardImportResult> {
    let text = String::from_utf8_lossy(bytes);
    let cards = vcard::parse(&text).map_err(Error::validation)?;
    let mut res = VcardImportResult {
        created: 0,
        updated: 0,
    };
    let mut tx = db.begin().await?;
    for c in cards {
        let id = new_id();
        let uid = if c.uid.trim().is_empty() {
            format!("{id}@homy")
        } else {
            c.uid.clone()
        };
        let kind = if c.organization_kind {
            "organization"
        } else {
            "person"
        };
        let emails: Vec<String> = clean_list(c.emails, 10)
            .into_iter()
            .filter(|e| e.contains('@'))
            .collect();
        let (inserted,): (bool,) = sqlx::query_as(
            "INSERT INTO contacts (id, household_id, uid, kind, name, organization, emails, phones,
                                   address, birthday, notes, tags)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
             ON CONFLICT (household_id, uid) DO UPDATE SET
                kind = EXCLUDED.kind, name = EXCLUDED.name, organization = EXCLUDED.organization,
                emails = EXCLUDED.emails, phones = EXCLUDED.phones, address = EXCLUDED.address,
                birthday = EXCLUDED.birthday, notes = EXCLUDED.notes, tags = EXCLUDED.tags
             RETURNING (xmax = 0)",
        )
        .bind(id)
        .bind(household_id)
        .bind(uid.chars().take(500).collect::<String>())
        .bind(kind)
        .bind(c.name.trim().chars().take(200).collect::<String>())
        .bind(if c.organization_kind {
            ""
        } else {
            c.organization.trim()
        })
        .bind(emails)
        .bind(clean_list(c.phones, 10))
        .bind(c.address.trim())
        .bind(c.birthday)
        .bind(c.notes.trim())
        .bind(clean_list(c.tags, 20))
        .fetch_one(&mut *tx)
        .await?;
        if inserted {
            res.created += 1;
        } else {
            res.updated += 1;
        }
    }
    tx.commit().await?;
    Ok(res)
}

pub async fn export_vcard(db: &PgPool, household_id: Uuid) -> Result<String> {
    let all = list(db, household_id, ContactQuery::default()).await?;
    let cards: Vec<Card> = all
        .into_iter()
        .map(|c| Card {
            uid: c.uid,
            organization_kind: c.kind == "organization",
            name: c.name,
            organization: c.organization,
            emails: c.emails,
            phones: c.phones,
            address: c.address,
            birthday: c.birthday,
            notes: c.notes,
            tags: c.tags,
        })
        .collect();
    Ok(vcard::write(&cards))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leap_birthdays() {
        let b = NaiveDate::from_ymd_opt(2000, 2, 29).unwrap();
        assert_eq!(birthday_in(b, 2027), NaiveDate::from_ymd_opt(2027, 2, 28));
        assert_eq!(birthday_in(b, 2028), NaiveDate::from_ymd_opt(2028, 2, 29));
    }

    #[test]
    fn like_escapes() {
        assert_eq!(like("50%_off"), "%50\\%\\_off%");
    }
}
