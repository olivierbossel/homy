//! Bills to pay.

pub mod qrbill;
pub mod tools;

use crate::error::{Error, Result};
use crate::files_find::fold_sql;
use crate::spaces::{self, Space, Viewer};
use crate::{money, new_id};
use chrono::{DateTime, Days, NaiveDate, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use sqlx::{FromRow, PgExecutor, PgPool};
use std::collections::BTreeMap;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct Invoice {
    pub id: Uuid,
    pub payee: String,
    pub amount_minor: i64,
    pub currency: String,
    pub issue_date: Option<NaiveDate>,
    pub due_date: Option<NaiveDate>,
    /// `open`, `paid` or `cancelled`.
    pub status: String,
    pub paid_on: Option<NaiveDate>,
    pub reference: String,
    pub iban: String,
    pub notes: String,
    pub document_id: Option<Uuid>,
    /// The company it is paid to.
    pub merchant_id: Option<Uuid>,
    /// The payment that settled it, when known.
    pub paid_transaction_id: Option<Uuid>,
    /// Who marked it paid: `member`, or `auto` when Homy matched a payment.
    pub paid_by: Option<String>,
    /// The space it is in.
    pub space_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct NewInvoice {
    pub payee: String,
    pub amount_minor: i64,
    /// Defaults to the household currency.
    pub currency: Option<String>,
    pub issue_date: Option<NaiveDate>,
    pub due_date: Option<NaiveDate>,
    #[serde(default)]
    pub reference: String,
    #[serde(default)]
    pub iban: String,
    #[serde(default)]
    pub notes: String,
    pub document_id: Option<Uuid>,
    /// Defaults to where the member's new items go: their own space unless they chose Family.
    #[serde(default)]
    pub space: Option<Space>,
}

pub(crate) fn double_option<'de, T, D>(d: D) -> std::result::Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// Partial update; `null` clears dates and the document link.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateInvoice {
    pub payee: Option<String>,
    pub amount_minor: Option<i64>,
    pub currency: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<NaiveDate>)]
    pub issue_date: Option<Option<NaiveDate>>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<NaiveDate>)]
    pub due_date: Option<Option<NaiveDate>>,
    pub reference: Option<String>,
    pub iban: Option<String>,
    pub notes: Option<String>,
    /// `open` or `cancelled` (use pay/reopen for payments).
    pub status: Option<String>,
    /// Move it to another space.
    pub space: Option<Space>,
}

#[derive(Debug, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct InvoiceQuery {
    /// `open` (default), `paid`, `cancelled` or `all`.
    pub status: Option<String>,
    /// Search payee, reference and notes.
    pub q: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InvoicePage {
    pub items: Vec<Invoice>,
    pub total: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InvoiceSummary {
    /// Open amount per currency, in minor units.
    pub open_total: BTreeMap<String, i64>,
    pub open_count: i64,
    pub overdue: i64,
    pub due_soon: i64,
    /// Next open invoices by due date (overdue first, undated last).
    pub next: Vec<Invoice>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct PayInvoice {
    /// Defaults to today.
    pub paid_on: Option<NaiveDate>,
}

const COLUMNS: &str = "id, payee, amount_minor, currency, issue_date, due_date, status, paid_on, \
     reference, iban, notes, document_id, merchant_id, paid_transaction_id, paid_by, space_id, \
     created_at, updated_at";

fn clean_payee(p: &str) -> Result<String> {
    let p = p.trim();
    if p.is_empty() || p.chars().count() > 200 {
        return Err(Error::validation("payee must be 1–200 characters"));
    }
    Ok(p.to_string())
}

fn check_amount(a: i64) -> Result<()> {
    if a < 0 {
        return Err(Error::validation("amount cannot be negative"));
    }
    Ok(())
}

pub(crate) fn clean_iban(i: &str) -> String {
    let compact: String = i
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_uppercase();
    if compact.is_empty() {
        String::new()
    } else {
        crate::qrbill::format_iban(&compact)
    }
}

async fn household_currency(db: &PgPool, household_id: Uuid) -> Result<String> {
    let (c,): (String,) = sqlx::query_as("SELECT currency FROM households WHERE id = $1")
        .bind(household_id)
        .fetch_one(db)
        .await?;
    Ok(c)
}

/// Insert an invoice in `space` (usable inside a transaction; callers check the space).
pub async fn insert<'e, E: PgExecutor<'e>>(
    e: E,
    household_id: Uuid,
    user_id: Option<Uuid>,
    space: Uuid,
    currency: &str,
    input: &NewInvoice,
) -> Result<Uuid> {
    let id = new_id();
    sqlx::query(
        "INSERT INTO invoices (id, household_id, payee, amount_minor, currency, issue_date, due_date,
                               reference, iban, notes, document_id, created_by, space_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
    )
    .bind(id)
    .bind(household_id)
    .bind(clean_payee(&input.payee)?)
    .bind(input.amount_minor)
    .bind(currency)
    .bind(input.issue_date)
    .bind(input.due_date)
    .bind(input.reference.trim())
    .bind(clean_iban(&input.iban))
    .bind(input.notes.trim())
    .bind(input.document_id)
    .bind(user_id)
    .bind(space)
    .execute(e)
    .await?;
    Ok(id)
}

pub async fn create(db: &PgPool, v: &Viewer, input: NewInvoice) -> Result<Invoice> {
    let household_id = v.household_id;
    check_amount(input.amount_minor)?;
    let space = v.resolve_new(db, input.space).await?;
    let currency = match &input.currency {
        Some(c) => money::currency(c)?,
        None => household_currency(db, household_id).await?,
    };
    if let Some(doc) = input.document_id {
        let ok: Option<(Uuid,)> =
            sqlx::query_as("SELECT id FROM documents WHERE id = $1 AND household_id = $2")
                .bind(doc)
                .bind(household_id)
                .fetch_optional(db)
                .await?;
        if ok.is_none() {
            return Err(Error::validation("document does not exist"));
        }
    }
    let id = insert(db, household_id, v.user_id, space, &currency, &input).await?;
    crate::apps::money::merchants::after_change(db, household_id).await;
    get(db, v, id).await
}

pub async fn get(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Invoice> {
    sqlx::query_as::<_, Invoice>(&format!(
        "SELECT {COLUMNS} FROM invoices WHERE id = $1 AND household_id = $2 AND {}",
        Viewer::sql("space_id", 3)
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("invoice"))
}

/// An invoice the member sees and may change.
async fn editable(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Invoice> {
    let inv = get(db, v, id).await?;
    v.require_edit(inv.space_id)?;
    Ok(inv)
}

pub async fn list(db: &PgPool, v: &Viewer, q: InvoiceQuery) -> Result<InvoicePage> {
    let status = q.status.unwrap_or_else(|| "open".into());
    let status = (status != "all").then_some(status);
    let search = q.q.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let filters = |n: usize| {
        format!(
            "household_id = $1 AND ($2::text IS NULL OR status = $2)
        AND ($3::text IS NULL OR {} LIKE '%' || {} || '%' OR reference ILIKE '%' || $3 || '%'
             OR notes ILIKE '%' || $3 || '%' OR payee % $3) AND {}",
            fold_sql("payee"),
            fold_sql("$3"),
            Viewer::sql("space_id", n)
        )
    };
    // Open bills by urgency; settled ones most recent first.
    let order = if status.as_deref() == Some("open") {
        "due_date ASC NULLS LAST, created_at DESC"
    } else {
        "coalesce(paid_on, due_date, created_at::date) DESC, created_at DESC"
    };
    let items = sqlx::query_as::<_, Invoice>(&format!(
        "SELECT {COLUMNS} FROM invoices WHERE {} ORDER BY {order} LIMIT $4 OFFSET $5",
        filters(6)
    ))
    .bind(v.household_id)
    .bind(&status)
    .bind(&search)
    .bind(q.limit.unwrap_or(100).clamp(1, 500))
    .bind(q.offset.unwrap_or(0).max(0))
    .bind(v.bind_list())
    .fetch_all(db)
    .await?;
    let (total,): (i64,) = sqlx::query_as(&format!(
        "SELECT count(*) FROM invoices WHERE {}",
        filters(4)
    ))
    .bind(v.household_id)
    .bind(&status)
    .bind(&search)
    .bind(v.bind_list())
    .fetch_one(db)
    .await?;
    Ok(InvoicePage { items, total })
}

pub async fn update(db: &PgPool, v: &Viewer, id: Uuid, input: UpdateInvoice) -> Result<Invoice> {
    let household_id = v.household_id;
    editable(db, v, id).await?;
    if let Some(space) = input.space {
        spaces::move_item(db, v, "invoices", id, space).await?;
    }
    let payee = input.payee.as_deref().map(clean_payee).transpose()?;
    if let Some(a) = input.amount_minor {
        check_amount(a)?;
    }
    let currency = input.currency.as_deref().map(money::currency).transpose()?;
    if let Some(s) = &input.status
        && s != "open"
        && s != "cancelled"
    {
        return Err(Error::validation(
            "status must be open or cancelled; use pay to mark paid",
        ));
    }
    sqlx::query(
        "UPDATE invoices SET
            payee = coalesce($3, payee),
            merchant_id = CASE WHEN $3 IS DISTINCT FROM payee AND $3 IS NOT NULL THEN NULL
                               ELSE merchant_id END,
            amount_minor = coalesce($4, amount_minor),
            currency = coalesce($5, currency),
            issue_date = CASE WHEN $6 THEN $7 ELSE issue_date END,
            due_date = CASE WHEN $8 THEN $9 ELSE due_date END,
            reference = coalesce($10, reference),
            iban = coalesce($11, iban),
            notes = coalesce($12, notes),
            status = coalesce($13, status),
            paid_on = CASE WHEN $13 IS NOT NULL THEN NULL ELSE paid_on END,
            paid_by = CASE WHEN $13 IS NOT NULL THEN NULL ELSE paid_by END,
            unmatched = CASE WHEN $13 IS NOT NULL AND paid_transaction_id IS NOT NULL
                             THEN array_append(unmatched, paid_transaction_id) ELSE unmatched END,
            paid_transaction_id = CASE WHEN $13 IS NOT NULL THEN NULL ELSE paid_transaction_id END
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(household_id)
    .bind(payee)
    .bind(input.amount_minor)
    .bind(currency)
    .bind(input.issue_date.is_some())
    .bind(input.issue_date.flatten())
    .bind(input.due_date.is_some())
    .bind(input.due_date.flatten())
    .bind(input.reference.map(|r| r.trim().to_string()))
    .bind(input.iban.as_deref().map(clean_iban))
    .bind(input.notes.map(|n| n.trim().to_string()))
    .bind(input.status)
    .execute(db)
    .await?;
    crate::apps::money::merchants::after_change(db, household_id).await;
    get(db, v, id).await
}

pub async fn pay(db: &PgPool, v: &Viewer, id: Uuid, paid_on: Option<NaiveDate>) -> Result<Invoice> {
    let household_id = v.household_id;
    editable(db, v, id).await?;
    sqlx::query(
        "UPDATE invoices SET status = 'paid', paid_on = coalesce($3, current_date),
                paid_by = 'member'
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(household_id)
    .bind(paid_on)
    .execute(db)
    .await?;
    get(db, v, id).await
}

pub async fn reopen(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Invoice> {
    let household_id = v.household_id;
    editable(db, v, id).await?;
    sqlx::query(
        "UPDATE invoices SET status = 'open', paid_on = NULL, paid_by = NULL,
                unmatched = CASE WHEN paid_transaction_id IS NULL THEN unmatched
                                 ELSE array_append(unmatched, paid_transaction_id) END,
                paid_transaction_id = NULL
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(household_id)
    .execute(db)
    .await?;
    get(db, v, id).await
}

pub async fn delete(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    editable(db, v, id).await?;
    let r = sqlx::query("DELETE FROM invoices WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(v.household_id)
        .execute(db)
        .await?;
    if r.rows_affected() == 0 {
        return Err(Error::not_found("invoice"));
    }
    Ok(())
}

/// What is due, over the bills the viewer sees.
pub async fn summary(db: &PgPool, v: &Viewer, today: NaiveDate) -> Result<InvoiceSummary> {
    let soon = today.checked_add_days(Days::new(7)).unwrap_or(today);
    let totals: Vec<(String, i64)> = sqlx::query_as(&format!(
        "SELECT currency, sum(amount_minor)::bigint FROM invoices
         WHERE household_id = $1 AND status = 'open' AND {} GROUP BY currency ORDER BY currency",
        Viewer::sql("space_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind_list())
    .fetch_all(db)
    .await?;
    let (open_count, overdue, due_soon): (i64, i64, i64) = sqlx::query_as(&format!(
        "SELECT count(*),
                count(*) FILTER (WHERE due_date < $2),
                count(*) FILTER (WHERE due_date >= $2 AND due_date <= $3)
         FROM invoices WHERE household_id = $1 AND status = 'open' AND {}",
        Viewer::sql("space_id", 4)
    ))
    .bind(v.household_id)
    .bind(today)
    .bind(soon)
    .bind(v.bind_list())
    .fetch_one(db)
    .await?;
    let next = sqlx::query_as::<_, Invoice>(&format!(
        "SELECT {COLUMNS} FROM invoices WHERE household_id = $1 AND status = 'open' AND {}
         ORDER BY due_date ASC NULLS LAST, created_at LIMIT 5",
        Viewer::sql("space_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind_list())
    .fetch_all(db)
    .await?;
    Ok(InvoiceSummary {
        open_total: totals.into_iter().collect(),
        open_count,
        overdue,
        due_soon,
        next,
    })
}
