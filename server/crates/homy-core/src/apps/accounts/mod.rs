//! Bank accounts, categories, rules and transactions: import, dedupe, transfers, categorisation.

pub mod statements;
pub mod tools;

use crate::ai::{self, AiDefaults};
use crate::error::{Error, Result};
use crate::files_find::fold_sql;
use crate::invoices::double_option;
use crate::spaces::{self, Space, Viewer};
use crate::{money, new_id};
use chrono::{DateTime, NaiveDate, Utc};
use homy_ai::ExtractRequest;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgExecutor, PgPool, Postgres, Transaction as PgTx};
use statements::StatementLine;
use std::collections::{HashMap, HashSet};
use utoipa::ToSchema;
use uuid::Uuid;

pub const CATEGORIZE_JOB: &str = "transactions.categorize";
pub const ACCOUNT_KINDS: [&str; 6] = [
    "checking",
    "savings",
    "credit_card",
    "cash",
    "investment",
    "loan",
];
const CATEGORY_KINDS: [&str; 3] = ["expense", "income", "transfer"];
const AI_BATCH: i64 = 100;
const AI_MAX_BATCHES: usize = 10;

/// Default categories: (key, English name, kind).
pub const DEFAULT_CATEGORIES: &[(&str, &str, &str)] = &[
    ("groceries", "Groceries", "expense"),
    ("dining", "Eating out", "expense"),
    ("housing", "Housing", "expense"),
    ("utilities", "Utilities", "expense"),
    ("telecom", "Phone & internet", "expense"),
    ("insurance", "Insurance", "expense"),
    ("health", "Health", "expense"),
    ("transport", "Transport", "expense"),
    ("car", "Car", "expense"),
    ("shopping", "Shopping", "expense"),
    ("leisure", "Leisure", "expense"),
    ("travel", "Travel", "expense"),
    ("subscriptions", "Subscriptions", "expense"),
    ("education", "Education", "expense"),
    ("children", "Children", "expense"),
    ("taxes", "Taxes", "expense"),
    ("gifts", "Gifts & donations", "expense"),
    ("fees", "Bank fees", "expense"),
    ("other_expense", "Other", "expense"),
    ("salary", "Salary", "income"),
    ("other_income", "Other income", "income"),
    ("transfer", "Transfer", "transfer"),
];

// ================================================================ types

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct Account {
    pub id: Uuid,
    pub name: String,
    /// `checking`, `savings`, `credit_card`, `cash`, `investment` or `loan`.
    pub kind: String,
    pub institution: String,
    pub iban: String,
    pub currency: String,
    pub archived: bool,
    /// The member whose own account it is; `None` for a Family account.
    pub space_id: Uuid,
    /// Warn when the balance is, or is forecast to go, below this.
    pub low_balance_minor: Option<i64>,
    /// The latest balance the bank stated (or a member entered), as of `balance_as_of`; `None`
    /// until there is one. Never computed from transactions.
    pub balance_minor: Option<i64>,
    pub balance_as_of: Option<NaiveDate>,
    /// `statement`, `manual` or `opening`.
    pub balance_source: Option<String>,
    /// Sum and count of the transactions booked after `balance_as_of` (all of them without a
    /// balance). Shown next to the balance, never added to it.
    pub since_balance_minor: i64,
    pub since_balance_count: i64,
    pub transaction_count: i64,
    pub last_booked_on: Option<NaiveDate>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct NewAccount {
    pub name: String,
    pub kind: Option<String>,
    #[serde(default)]
    pub institution: String,
    #[serde(default)]
    pub iban: String,
    /// Defaults to the household currency.
    pub currency: Option<String>,
    /// The current balance, recorded as a manual balance as of `balance_as_of` (today).
    pub balance_minor: Option<i64>,
    pub balance_as_of: Option<NaiveDate>,
    /// Defaults to the member's default space.
    pub space: Option<Space>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateAccount {
    pub name: Option<String>,
    pub kind: Option<String>,
    pub institution: Option<String>,
    pub iban: Option<String>,
    pub archived: Option<bool>,
    /// Move it to the member's own space or to the Family's.
    pub space: Option<Space>,
    /// Warn below this balance; `null` turns the warning off.
    #[serde(default, deserialize_with = "crate::invoices::double_option")]
    #[schema(value_type = Option<i64>)]
    pub low_balance_minor: Option<Option<i64>>,
}

/// A balance of an account on a day.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct AccountBalance {
    pub id: Uuid,
    pub account_id: Uuid,
    pub as_of: NaiveDate,
    pub balance_minor: i64,
    /// `statement`, `manual` or `opening`.
    pub source: String,
    /// The statement document it was read from.
    pub source_document_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewBalance {
    pub balance_minor: i64,
    /// Defaults to today.
    pub as_of: Option<NaiveDate>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct Category {
    pub id: Uuid,
    pub name: String,
    /// `expense`, `income` or `transfer`.
    pub kind: String,
    /// Stable key of a default category, for translation; `null` once renamed.
    pub key: Option<String>,
    pub color: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewCategory {
    pub name: String,
    /// `expense` (default), `income` or `transfer`.
    pub kind: Option<String>,
    #[serde(default)]
    pub color: String,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateCategory {
    pub name: Option<String>,
    pub kind: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct CategoryRule {
    pub id: Uuid,
    /// Lower-case text matched anywhere in the payee or description.
    pub pattern: String,
    pub category_id: Uuid,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewRule {
    pub pattern: String,
    pub category_id: Uuid,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct Transaction {
    pub id: Uuid,
    pub account_id: Uuid,
    pub booked_on: NaiveDate,
    /// Negative for money going out.
    pub amount_minor: i64,
    pub currency: String,
    pub description: String,
    pub payee: String,
    pub category_id: Option<Uuid>,
    /// `rule`, `ai`, `user` or `merchant`.
    pub categorized_by: Option<String>,
    pub notes: String,
    /// Shared by both sides of a transfer between own accounts.
    pub transfer_id: Option<Uuid>,
    /// The company paid or paying, from the payee.
    pub merchant_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TransactionQuery {
    pub account_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    /// Only transactions without a category (transfers excluded).
    pub uncategorized: Option<bool>,
    /// Search payee, description and notes.
    pub q: Option<String>,
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TransactionPage {
    pub items: Vec<Transaction>,
    pub total: i64,
    /// Transactions without a category in the whole household (transfers excluded).
    pub uncategorized: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewTransaction {
    pub account_id: Uuid,
    pub booked_on: NaiveDate,
    pub amount_minor: i64,
    #[serde(default)]
    pub description: String,
    pub payee: Option<String>,
    pub category_id: Option<Uuid>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateTransaction {
    pub booked_on: Option<NaiveDate>,
    pub amount_minor: Option<i64>,
    pub payee: Option<String>,
    pub notes: Option<String>,
    /// `null` clears the category.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<Uuid>)]
    pub category_id: Option<Option<Uuid>>,
    /// With a category: also create a rule from the payee and apply it to uncategorised
    /// transactions.
    #[serde(default)]
    pub remember: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ImportResult {
    /// `camt053`, `ofx` or `csv`.
    pub format: String,
    pub imported: i64,
    pub duplicates: i64,
    /// Categorised by rules during the import.
    pub categorized: i64,
    /// Transactions paired as transfers.
    pub transfers: i64,
    /// The closing balance the statement states, recorded as the account's balance.
    pub balance: Option<AccountBalance>,
    /// Whether AI categorisation was queued for the rest.
    pub ai_queued: bool,
}

// ================================================================ helpers

fn clean_name(n: &str, what: &str) -> Result<String> {
    let n = n.trim();
    if n.is_empty() || n.chars().count() > 120 {
        return Err(Error::validation(format!(
            "{what} must be 1–120 characters"
        )));
    }
    Ok(n.to_string())
}

fn check_account_kind(k: &str) -> Result<()> {
    if !ACCOUNT_KINDS.contains(&k) {
        return Err(Error::validation(
            "kind must be checking, savings, credit_card, cash, investment or loan",
        ));
    }
    Ok(())
}

fn check_category_kind(k: &str) -> Result<()> {
    if !CATEGORY_KINDS.contains(&k) {
        return Err(Error::validation(
            "kind must be expense, income or transfer",
        ));
    }
    Ok(())
}

fn rule_pattern(p: &str) -> Result<String> {
    let p = p
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    if p.chars().count() < 2 || p.chars().count() > 80 {
        return Err(Error::validation("pattern must be 2–80 characters"));
    }
    Ok(p)
}

async fn household_currency(db: &PgPool, household_id: Uuid) -> Result<String> {
    let (c,): (String,) = sqlx::query_as("SELECT currency FROM households WHERE id = $1")
        .bind(household_id)
        .fetch_one(db)
        .await?;
    Ok(c)
}

pub(crate) async fn check_category<'e, E: PgExecutor<'e>>(
    e: E,
    household_id: Uuid,
    id: Uuid,
) -> Result<String> {
    let kind: Option<(String,)> =
        sqlx::query_as("SELECT kind FROM categories WHERE id = $1 AND household_id = $2")
            .bind(id)
            .bind(household_id)
            .fetch_optional(e)
            .await?;
    kind.map(|k| k.0)
        .ok_or_else(|| Error::validation("category does not exist"))
}

// ================================================================ accounts

const ACCOUNT_SELECT: &str = "SELECT a.id, a.name, a.kind, a.institution, a.iban, a.currency,
        a.archived, a.space_id, a.low_balance_minor,
        b.balance_minor, b.as_of AS balance_as_of, b.source AS balance_source,
        coalesce(sum(t.amount_minor) FILTER (WHERE b.as_of IS NULL OR t.booked_on > b.as_of), 0)::bigint
          AS since_balance_minor,
        count(t.id) FILTER (WHERE b.as_of IS NULL OR t.booked_on > b.as_of) AS since_balance_count,
        count(t.id) AS transaction_count, max(t.booked_on) AS last_booked_on,
        a.created_at, a.updated_at
     FROM accounts a
     LEFT JOIN LATERAL (SELECT balance_minor, as_of, source FROM account_balances
                         WHERE account_id = a.id ORDER BY as_of DESC, created_at DESC LIMIT 1) b ON true
     LEFT JOIN transactions t ON t.account_id = a.id";
const ACCOUNT_GROUP: &str = "GROUP BY a.id, b.balance_minor, b.as_of, b.source";

/// SQL true for rows whose `account_id` is an account the viewer sees; `$1` is the household
/// and `$n` the viewer ([`Viewer::bind`]).
pub fn visible_accounts(n: usize) -> String {
    format!(
        "account_id IN (SELECT id FROM accounts WHERE household_id = $1 AND {})",
        Viewer::sql("space_id", n)
    )
}

/// The accounts the viewer sees: the Family's and their own (and their supervised children's).
pub async fn list_accounts(db: &PgPool, v: &Viewer) -> Result<Vec<Account>> {
    Ok(sqlx::query_as::<_, Account>(&format!(
        "{ACCOUNT_SELECT} WHERE a.household_id = $1 AND {} {ACCOUNT_GROUP}
         ORDER BY a.archived, space_kind(a.space_id) <> 'family', a.created_at",
        Viewer::sql("a.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind_list())
    .fetch_all(db)
    .await?)
}

pub async fn get_account(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Account> {
    sqlx::query_as::<_, Account>(&format!(
        "{ACCOUNT_SELECT} WHERE a.id = $1 AND a.household_id = $2 AND {} {ACCOUNT_GROUP}",
        Viewer::sql("a.space_id", 3)
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("account"))
}

/// An account the member sees and may change (403 in a space they only read).
pub async fn edit_account(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Account> {
    let a = get_account(db, v, id).await?;
    v.require_edit(a.space_id)?;
    Ok(a)
}

pub async fn create_account(db: &PgPool, v: &Viewer, input: NewAccount) -> Result<Account> {
    let name = clean_name(&input.name, "name")?;
    let kind = input.kind.unwrap_or_else(|| "checking".into());
    check_account_kind(&kind)?;
    let currency = match &input.currency {
        Some(c) => money::currency(c)?,
        None => household_currency(db, v.household_id).await?,
    };
    let space = match input.space {
        Some(s) => s,
        None => v.new_item_space(db).await?,
    };
    let id = new_id();
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO accounts (id, household_id, name, kind, institution, iban, currency,
            space_id, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(name)
    .bind(kind)
    .bind(input.institution.trim())
    .bind(crate::invoices::clean_iban(&input.iban))
    .bind(currency)
    .bind(v.resolve(db, space).await?)
    .bind(v.user_id)
    .execute(&mut *tx)
    .await?;
    if let Some(balance) = input.balance_minor {
        record_balance(
            &mut *tx,
            v.household_id,
            id,
            Stated {
                as_of: input
                    .balance_as_of
                    .unwrap_or_else(|| Utc::now().date_naive()),
                balance_minor: balance,
                source: "manual",
                document_id: None,
                by: v.user_id,
            },
        )
        .await?;
    }
    tx.commit().await?;
    get_account(db, v, id).await
}

pub async fn update_account(
    db: &PgPool,
    v: &Viewer,
    id: Uuid,
    input: UpdateAccount,
) -> Result<Account> {
    edit_account(db, v, id).await?;
    let name = input
        .name
        .as_deref()
        .map(|n| clean_name(n, "name"))
        .transpose()?;
    if let Some(k) = &input.kind {
        check_account_kind(k)?;
    }
    sqlx::query(
        "UPDATE accounts SET
            name = coalesce($3, name),
            kind = coalesce($4, kind),
            institution = coalesce($5, institution),
            iban = coalesce($6, iban),
            archived = coalesce($7, archived)
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(name)
    .bind(input.kind)
    .bind(input.institution.map(|s| s.trim().to_string()))
    .bind(input.iban.as_deref().map(crate::invoices::clean_iban))
    .bind(input.archived)
    .execute(db)
    .await?;
    if let Some(low) = input.low_balance_minor {
        sqlx::query(
            "UPDATE accounts SET low_balance_minor = $3 WHERE id = $1 AND household_id = $2",
        )
        .bind(id)
        .bind(v.household_id)
        .bind(low)
        .execute(db)
        .await?;
    }
    if let Some(space) = input.space {
        spaces::move_item(db, v, "accounts", id, space).await?;
    }
    get_account(db, v, id).await
}

pub async fn delete_account(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    edit_account(db, v, id).await?;
    let mut tx = db.begin().await?;
    // Unpair transfers whose other side lives in this account.
    sqlx::query(
        "UPDATE transactions SET transfer_id = NULL WHERE household_id = $1 AND transfer_id IN
           (SELECT transfer_id FROM transactions WHERE account_id = $2 AND transfer_id IS NOT NULL)",
    )
    .bind(v.household_id)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM accounts WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(v.household_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

// ================================================================ balances

/// A balance to record.
pub struct Stated {
    pub as_of: NaiveDate,
    pub balance_minor: i64,
    /// `statement`, `manual` or `opening`.
    pub source: &'static str,
    pub document_id: Option<Uuid>,
    pub by: Option<Uuid>,
}

const BALANCE_COLUMNS: &str =
    "id, account_id, as_of, balance_minor, source, source_document_id, created_at";

/// Record the balance of an account on a day; a later record for the same day replaces it.
pub async fn record_balance<'e, E: PgExecutor<'e>>(
    e: E,
    household_id: Uuid,
    account_id: Uuid,
    b: Stated,
) -> Result<AccountBalance> {
    Ok(sqlx::query_as::<_, AccountBalance>(&format!(
        "INSERT INTO account_balances (id, household_id, account_id, as_of, balance_minor, source,
            source_document_id, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (account_id, as_of) DO UPDATE SET balance_minor = EXCLUDED.balance_minor,
            source = EXCLUDED.source,
            source_document_id = coalesce(EXCLUDED.source_document_id, account_balances.source_document_id),
            created_by = EXCLUDED.created_by, created_at = now()
         RETURNING {BALANCE_COLUMNS}"
    ))
    .bind(new_id())
    .bind(household_id)
    .bind(account_id)
    .bind(b.as_of)
    .bind(b.balance_minor)
    .bind(b.source)
    .bind(b.document_id)
    .bind(b.by)
    .fetch_one(e)
    .await?)
}

/// The balances of an account, latest first.
pub async fn list_balances(
    db: &PgPool,
    v: &Viewer,
    account_id: Uuid,
) -> Result<Vec<AccountBalance>> {
    get_account(db, v, account_id).await?;
    Ok(sqlx::query_as::<_, AccountBalance>(&format!(
        "SELECT {BALANCE_COLUMNS} FROM account_balances WHERE account_id = $1
         ORDER BY as_of DESC, created_at DESC LIMIT 500"
    ))
    .bind(account_id)
    .fetch_all(db)
    .await?)
}

/// A balance a member enters by hand, for an account without statements.
pub async fn add_balance(
    db: &PgPool,
    v: &Viewer,
    account_id: Uuid,
    input: NewBalance,
) -> Result<AccountBalance> {
    edit_account(db, v, account_id).await?;
    let as_of = input.as_of.unwrap_or_else(|| Utc::now().date_naive());
    if as_of > Utc::now().date_naive() + chrono::Duration::days(1) {
        return Err(Error::validation("a balance cannot be in the future"));
    }
    record_balance(
        db,
        v.household_id,
        account_id,
        Stated {
            as_of,
            balance_minor: input.balance_minor,
            source: "manual",
            document_id: None,
            by: v.user_id,
        },
    )
    .await
}

pub async fn delete_balance(db: &PgPool, v: &Viewer, account_id: Uuid, id: Uuid) -> Result<()> {
    edit_account(db, v, account_id).await?;
    let r = sqlx::query("DELETE FROM account_balances WHERE id = $1 AND account_id = $2")
        .bind(id)
        .bind(account_id)
        .execute(db)
        .await?;
    if r.rows_affected() == 0 {
        return Err(Error::not_found("balance"));
    }
    Ok(())
}

// ================================================================ categories & rules

/// Create the default categories the first time a household needs them.
pub async fn ensure_categories(db: &PgPool, household_id: Uuid) -> Result<()> {
    let (n,): (i64,) = sqlx::query_as("SELECT count(*) FROM categories WHERE household_id = $1")
        .bind(household_id)
        .fetch_one(db)
        .await?;
    if n > 0 {
        return Ok(());
    }
    for (key, name, kind) in DEFAULT_CATEGORIES {
        sqlx::query(
            "INSERT INTO categories (id, household_id, name, kind, key) VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT DO NOTHING",
        )
        .bind(new_id())
        .bind(household_id)
        .bind(name)
        .bind(kind)
        .bind(key)
        .execute(db)
        .await?;
    }
    Ok(())
}

pub async fn list_categories(db: &PgPool, household_id: Uuid) -> Result<Vec<Category>> {
    ensure_categories(db, household_id).await?;
    Ok(sqlx::query_as::<_, Category>(
        "SELECT id, name, kind, key, color FROM categories WHERE household_id = $1
         ORDER BY array_position(ARRAY['expense','income','transfer'], kind), lower(name)",
    )
    .bind(household_id)
    .fetch_all(db)
    .await?)
}

async fn get_category(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<Category> {
    sqlx::query_as::<_, Category>(
        "SELECT id, name, kind, key, color FROM categories WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(household_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("category"))
}

fn name_conflict(e: sqlx::Error) -> Error {
    match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => {
            Error::Conflict("a category with this name already exists".into())
        }
        _ => e.into(),
    }
}

pub async fn create_category(
    db: &PgPool,
    household_id: Uuid,
    input: NewCategory,
) -> Result<Category> {
    ensure_categories(db, household_id).await?;
    let name = clean_name(&input.name, "name")?;
    let kind = input.kind.unwrap_or_else(|| "expense".into());
    check_category_kind(&kind)?;
    let id = new_id();
    sqlx::query(
        "INSERT INTO categories (id, household_id, name, kind, color) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(household_id)
    .bind(name)
    .bind(kind)
    .bind(input.color.trim())
    .execute(db)
    .await
    .map_err(name_conflict)?;
    get_category(db, household_id, id).await
}

pub async fn update_category(
    db: &PgPool,
    household_id: Uuid,
    id: Uuid,
    input: UpdateCategory,
) -> Result<Category> {
    let current = get_category(db, household_id, id).await?;
    let name = input
        .name
        .as_deref()
        .map(|n| clean_name(n, "name"))
        .transpose()?;
    if let Some(k) = &input.kind {
        check_category_kind(k)?;
    }
    let renamed = name.as_ref().is_some_and(|n| *n != current.name);
    sqlx::query(
        "UPDATE categories SET name = coalesce($3, name), kind = coalesce($4, kind),
            color = coalesce($5, color), key = CASE WHEN $6 THEN NULL ELSE key END
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(household_id)
    .bind(name)
    .bind(input.kind)
    .bind(input.color.map(|c| c.trim().to_string()))
    .bind(renamed)
    .execute(db)
    .await
    .map_err(name_conflict)?;
    get_category(db, household_id, id).await
}

pub async fn delete_category(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<()> {
    let r = sqlx::query("DELETE FROM categories WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(household_id)
        .execute(db)
        .await?;
    if r.rows_affected() == 0 {
        return Err(Error::not_found("category"));
    }
    sqlx::query(
        "UPDATE transactions SET categorized_by = NULL WHERE household_id = $1 AND category_id IS NULL",
    )
    .bind(household_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn list_rules(db: &PgPool, household_id: Uuid) -> Result<Vec<CategoryRule>> {
    Ok(sqlx::query_as::<_, CategoryRule>(
        "SELECT id, pattern, category_id, created_at FROM category_rules WHERE household_id = $1
         ORDER BY pattern",
    )
    .bind(household_id)
    .fetch_all(db)
    .await?)
}

/// Create (or retarget) a rule and apply it to uncategorised transactions.
/// Returns the rule and how many transactions it categorised.
pub async fn upsert_rule(
    db: &PgPool,
    household_id: Uuid,
    input: NewRule,
) -> Result<(CategoryRule, u64)> {
    let pattern = rule_pattern(&input.pattern)?;
    check_category(db, household_id, input.category_id).await?;
    let rule = sqlx::query_as::<_, CategoryRule>(
        "INSERT INTO category_rules (id, household_id, pattern, category_id) VALUES ($1, $2, $3, $4)
         ON CONFLICT (household_id, pattern) DO UPDATE SET category_id = EXCLUDED.category_id
         RETURNING id, pattern, category_id, created_at",
    )
    .bind(new_id())
    .bind(household_id)
    .bind(pattern)
    .bind(input.category_id)
    .fetch_one(db)
    .await?;
    let applied = apply_rules(db, household_id, None).await?;
    Ok((rule, applied))
}

pub async fn delete_rule(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<()> {
    let r = sqlx::query("DELETE FROM category_rules WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(household_id)
        .execute(db)
        .await?;
    if r.rows_affected() == 0 {
        return Err(Error::not_found("rule"));
    }
    Ok(())
}

/// Categorise uncategorised transactions (optionally only `ids`) with the longest matching rule.
async fn apply_rules<'e, E: PgExecutor<'e>>(
    e: E,
    household_id: Uuid,
    ids: Option<&[Uuid]>,
) -> Result<u64> {
    let r = sqlx::query(
        "UPDATE transactions t SET category_id = m.category_id, categorized_by = 'rule'
         FROM (
           SELECT DISTINCT ON (t2.id) t2.id AS tid, cr.category_id
           FROM transactions t2
           JOIN category_rules cr ON cr.household_id = t2.household_id
            AND position(cr.pattern IN lower(t2.payee || ' ' || t2.description)) > 0
           -- A member's rule beats a company's default category.
           WHERE t2.household_id = $1 AND t2.transfer_id IS NULL
             AND (t2.category_id IS NULL OR t2.categorized_by = 'merchant')
             AND ($2::uuid[] IS NULL OR t2.id = ANY($2))
           ORDER BY t2.id, length(cr.pattern) DESC
         ) m
         WHERE t.id = m.tid",
    )
    .bind(household_id)
    .bind(ids)
    .execute(e)
    .await?;
    Ok(r.rows_affected())
}

// ================================================================ transactions

const TX_COLUMNS: &str = "id, account_id, booked_on, amount_minor, currency, description, payee, \
     category_id, categorized_by, notes, transfer_id, merchant_id, created_at, updated_at";

pub async fn get_transaction(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Transaction> {
    sqlx::query_as::<_, Transaction>(&format!(
        "SELECT {TX_COLUMNS} FROM transactions WHERE household_id = $1 AND id = $2 AND {}",
        visible_accounts(3)
    ))
    .bind(v.household_id)
    .bind(id)
    .bind(v.bind())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("transaction"))
}

pub async fn list_transactions(
    db: &PgPool,
    v: &Viewer,
    q: TransactionQuery,
) -> Result<TransactionPage> {
    let household_id = v.household_id;
    let search = q.q.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    // The viewer is the last parameter: $10 for the page, $8 for the count.
    let filters = |n: usize| {
        format!(
            "household_id = $1 AND {}
        AND ($2::uuid IS NULL OR account_id = $2)
        AND ($3::uuid IS NULL OR category_id = $3)
        AND (NOT $4 OR (category_id IS NULL AND transfer_id IS NULL))
        AND ($5::text IS NULL OR {} LIKE '%' || {} || '%')
        AND ($6::date IS NULL OR booked_on >= $6)
        AND ($7::date IS NULL OR booked_on <= $7)",
            visible_accounts(n),
            fold_sql("concat_ws(E'\\n', payee, description, notes)"),
            fold_sql("$5"),
        )
    };
    let items = sqlx::query_as::<_, Transaction>(&format!(
        "SELECT {TX_COLUMNS} FROM transactions WHERE {}
         ORDER BY booked_on DESC, created_at DESC, id LIMIT $8 OFFSET $9",
        filters(10)
    ))
    .bind(household_id)
    .bind(q.account_id)
    .bind(q.category_id)
    .bind(q.uncategorized.unwrap_or(false))
    .bind(&search)
    .bind(q.from)
    .bind(q.to)
    .bind(q.limit.unwrap_or(100).clamp(1, 500))
    .bind(q.offset.unwrap_or(0).max(0))
    .bind(v.bind_list())
    .fetch_all(db)
    .await?;
    let (total,): (i64,) = sqlx::query_as(&format!(
        "SELECT count(*) FROM transactions WHERE {}",
        filters(8)
    ))
    .bind(household_id)
    .bind(q.account_id)
    .bind(q.category_id)
    .bind(q.uncategorized.unwrap_or(false))
    .bind(&search)
    .bind(q.from)
    .bind(q.to)
    .bind(v.bind_list())
    .fetch_one(db)
    .await?;
    let (uncategorized,): (i64,) = sqlx::query_as(&format!(
        "SELECT count(*) FROM transactions
         WHERE household_id = $1 AND category_id IS NULL AND transfer_id IS NULL AND {}",
        visible_accounts(2)
    ))
    .bind(household_id)
    .bind(v.bind_list())
    .fetch_one(db)
    .await?;
    Ok(TransactionPage {
        items,
        total,
        uncategorized,
    })
}

pub async fn create_transaction(
    db: &PgPool,
    v: &Viewer,
    input: NewTransaction,
) -> Result<Transaction> {
    let household_id = v.household_id;
    let account = edit_account(db, v, input.account_id).await?;
    if let Some(c) = input.category_id {
        check_category(db, household_id, c).await?;
    }
    let description = input.description.trim().to_string();
    let payee = match input
        .payee
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
    {
        Some(p) => p.chars().take(120).collect(),
        None => statements::clean_payee(&description),
    };
    if payee.is_empty() && description.is_empty() {
        return Err(Error::validation("a payee or description is required"));
    }
    let id = new_id();
    sqlx::query(
        "INSERT INTO transactions (id, household_id, account_id, booked_on, amount_minor, currency,
            description, payee, category_id, categorized_by, notes)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
    )
    .bind(id)
    .bind(household_id)
    .bind(account.id)
    .bind(input.booked_on)
    .bind(input.amount_minor)
    .bind(&account.currency)
    .bind(description)
    .bind(payee)
    .bind(input.category_id)
    .bind(input.category_id.map(|_| "user"))
    .bind(input.notes.trim())
    .execute(db)
    .await?;
    if input.category_id.is_none() {
        apply_rules(db, household_id, Some(&[id])).await?;
    }
    crate::apps::money::merchants::after_change(db, household_id).await;
    get_transaction(db, v, id).await
}

pub async fn update_transaction(
    db: &PgPool,
    v: &Viewer,
    id: Uuid,
    input: UpdateTransaction,
) -> Result<Transaction> {
    let household_id = v.household_id;
    let current = get_transaction(db, v, id).await?;
    edit_account(db, v, current.account_id).await?;
    let mut tx = db.begin().await?;
    let mut leaves_transfer = false;
    if let Some(Some(c)) = input.category_id {
        let kind = check_category(&mut *tx, household_id, c).await?;
        leaves_transfer = kind != "transfer";
    } else if let Some(None) = input.category_id {
        leaves_transfer = true;
    }
    if leaves_transfer && let Some(t) = current.transfer_id {
        sqlx::query("UPDATE transactions SET transfer_id = NULL WHERE household_id = $1 AND transfer_id = $2")
            .bind(household_id)
            .bind(t)
            .execute(&mut *tx)
            .await?;
    }
    let payee = input
        .payee
        .as_deref()
        .map(|p| p.trim().chars().take(120).collect::<String>());
    sqlx::query(
        "UPDATE transactions SET
            booked_on = coalesce($3, booked_on),
            amount_minor = coalesce($4, amount_minor),
            payee = coalesce($5, payee),
            merchant_id = CASE WHEN $5 IS DISTINCT FROM payee AND $5 IS NOT NULL THEN NULL
                               ELSE merchant_id END,
            notes = coalesce($6, notes),
            category_id = CASE WHEN $7 THEN $8 ELSE category_id END,
            categorized_by = CASE WHEN $7 THEN (CASE WHEN $8::uuid IS NULL THEN NULL ELSE 'user' END)
                                  ELSE categorized_by END
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(household_id)
    .bind(input.booked_on)
    .bind(input.amount_minor)
    .bind(&payee)
    .bind(input.notes.map(|n| n.trim().to_string()))
    .bind(input.category_id.is_some())
    .bind(input.category_id.flatten())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    if input.remember
        && let Some(Some(category_id)) = input.category_id
    {
        let source = payee.unwrap_or(current.payee);
        let source = if source.trim().is_empty() {
            current.description
        } else {
            source
        };
        if let Ok(pattern) = rule_pattern(&source) {
            upsert_rule(
                db,
                household_id,
                NewRule {
                    pattern,
                    category_id,
                },
            )
            .await?;
        }
    }
    crate::apps::money::merchants::after_change(db, household_id).await;
    get_transaction(db, v, id).await
}

pub async fn delete_transaction(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    let household_id = v.household_id;
    let current = get_transaction(db, v, id).await?;
    edit_account(db, v, current.account_id).await?;
    let mut tx = db.begin().await?;
    if let Some(t) = current.transfer_id {
        sqlx::query("UPDATE transactions SET transfer_id = NULL WHERE household_id = $1 AND transfer_id = $2")
            .bind(household_id)
            .bind(t)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("DELETE FROM transactions WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(household_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

// ================================================================ import

fn line_hash(line: &StatementLine, occurrence: usize) -> String {
    let desc = line
        .description
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let key = format!(
        "{}|{}|{}|{}|{}",
        line.booked_on, line.amount_minor, desc, line.reference, occurrence
    );
    format!("{:x}", Sha256::digest(key.as_bytes()))
}

/// Where an imported statement came from.
#[derive(Debug, Clone, Copy, Default)]
pub struct ImportSource {
    /// The statement saved as a document.
    pub document_id: Option<Uuid>,
}

/// Import a bank statement into an account: its lines become transactions (duplicates skipped)
/// and its closing balance, when stated, becomes the account's balance.
pub async fn import(
    db: &PgPool,
    v: &Viewer,
    account_id: Uuid,
    bytes: &[u8],
    source: ImportSource,
) -> Result<ImportResult> {
    let account = get_account(db, v, account_id).await?;
    let text = statements::decode(bytes);
    let format = match statements::detect(text.trim_start_matches('\u{feff}')) {
        statements::Format::Camt => "camt",
        statements::Format::Ofx => "ofx",
        statements::Format::Csv => "csv",
    };
    let statement = statements::parse(&text, money::currency_digits(&account.currency))
        .map_err(Error::validation)?;
    import_statement(db, v, &account, format, statement, source).await
}

/// Import a parsed statement into `account` (one the viewer sees).
pub async fn import_statement(
    db: &PgPool,
    v: &Viewer,
    account: &Account,
    format: &str,
    statement: statements::Statement,
    source: ImportSource,
) -> Result<ImportResult> {
    v.require_edit(account.space_id)?;
    let household_id = v.household_id;
    let account_id = account.id;
    let lines = statement.lines;
    ensure_categories(db, household_id).await?;

    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut tx = db.begin().await?;
    let mut new_ids = Vec::new();
    let mut duplicates = 0;
    for line in &lines {
        let base = line_hash(line, 0);
        let n = seen.entry(base).or_insert(0);
        let hash = line_hash(line, *n);
        *n += 1;
        let currency = line
            .currency
            .as_deref()
            .and_then(|c| money::currency(c).ok())
            .unwrap_or_else(|| account.currency.clone());
        let id: Option<(Uuid,)> = sqlx::query_as(
            "INSERT INTO transactions (id, household_id, account_id, booked_on, amount_minor,
                currency, description, payee, import_hash)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
             ON CONFLICT (account_id, import_hash) DO NOTHING RETURNING id",
        )
        .bind(new_id())
        .bind(household_id)
        .bind(account_id)
        .bind(line.booked_on)
        .bind(line.amount_minor)
        .bind(currency)
        .bind(line.description.chars().take(500).collect::<String>())
        .bind(statements::clean_payee(&line.description))
        .bind(hash)
        .fetch_optional(&mut *tx)
        .await?;
        match id {
            Some((id,)) => new_ids.push(id),
            None => duplicates += 1,
        }
    }
    let balance = match statement.balance {
        Some(b) => Some(
            record_balance(
                &mut *tx,
                household_id,
                account_id,
                Stated {
                    as_of: b.as_of,
                    balance_minor: b.amount_minor,
                    source: "statement",
                    document_id: source.document_id,
                    by: v.user_id,
                },
            )
            .await?,
        ),
        None => None,
    };
    let transfers = pair_transfers(&mut tx, household_id).await?;
    let categorized = apply_rules(&mut *tx, household_id, Some(&new_ids)).await?;
    let (left,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM transactions WHERE id = ANY($1) AND category_id IS NULL",
    )
    .bind(&new_ids)
    .fetch_one(&mut *tx)
    .await?;
    let ai_queued = left > 0;
    if ai_queued {
        homy_jobs::enqueue(
            &mut *tx,
            homy_jobs::NewJob::new(CATEGORIZE_JOB, json!({}))
                .household(household_id)
                .max_attempts(3),
        )
        .await?;
    }
    tx.commit().await?;
    crate::apps::money::merchants::after_change(db, household_id).await;
    Ok(ImportResult {
        format: format.into(),
        imported: new_ids.len() as i64,
        duplicates,
        categorized: categorized as i64,
        transfers: transfers as i64,
        balance,
        ai_queued,
    })
}

/// Pair opposite amounts between two own accounts within 3 days. Returns transactions paired.
async fn pair_transfers(tx: &mut PgTx<'_, Postgres>, household_id: Uuid) -> Result<u64> {
    let candidates: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT a.id, b.id FROM transactions a
         JOIN transactions b ON b.household_id = a.household_id AND b.account_id <> a.account_id
          AND b.amount_minor = -a.amount_minor AND b.currency = a.currency
          AND abs(b.booked_on - a.booked_on) <= 3
         WHERE a.household_id = $1 AND a.amount_minor < 0
           AND a.transfer_id IS NULL AND b.transfer_id IS NULL
           AND coalesce(a.categorized_by, '') <> 'user' AND coalesce(b.categorized_by, '') <> 'user'
         ORDER BY abs(b.booked_on - a.booked_on), a.booked_on, a.id, b.id",
    )
    .bind(household_id)
    .fetch_all(&mut **tx)
    .await?;
    if candidates.is_empty() {
        return Ok(0);
    }
    let transfer_cat: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM categories WHERE household_id = $1 AND kind = 'transfer'
         ORDER BY (key = 'transfer') DESC NULLS LAST, created_at LIMIT 1",
    )
    .bind(household_id)
    .fetch_optional(&mut **tx)
    .await?;
    let mut used = HashSet::new();
    let mut paired = 0;
    for (a, b) in candidates {
        if used.contains(&a) || used.contains(&b) {
            continue;
        }
        used.insert(a);
        used.insert(b);
        sqlx::query(
            "UPDATE transactions SET transfer_id = $2, category_id = coalesce($3, category_id),
                categorized_by = CASE WHEN $3::uuid IS NULL THEN categorized_by ELSE 'rule' END
             WHERE id = ANY($1)",
        )
        .bind([a, b])
        .bind(new_id())
        .bind(transfer_cat.map(|c| c.0))
        .execute(&mut **tx)
        .await?;
        paired += 2;
    }
    Ok(paired)
}

// ================================================================ AI categorisation

#[derive(FromRow)]
struct PendingRow {
    id: Uuid,
    booked_on: NaiveDate,
    amount_minor: i64,
    currency: String,
    payee: String,
    description: String,
}

#[derive(Deserialize)]
struct AiItem {
    id: String,
    category: String,
    #[serde(default)]
    payee: String,
}

#[derive(Deserialize)]
struct AiAnswer {
    items: Vec<AiItem>,
}

fn categorize_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "items": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "id": {"type": "string"},
                        "category": {"type": "string", "description": "Exactly one of the category names, or \"\" if unsure"},
                        "payee": {"type": "string", "description": "Short merchant or counterparty name"}
                    },
                    "required": ["id", "category", "payee"],
                    "additionalProperties": false
                }
            }
        },
        "required": ["items"],
        "additionalProperties": false
    })
}

const CATEGORIZE_SYSTEM: &str = "You sort a household's bank transactions into budget categories. \
Negative amounts are money going out; positive amounts are money coming in. Use only the category \
names given, matching expense categories to outgoing money and income categories to incoming \
money. Leave the category empty when the transaction is genuinely unclear. Also give a short, \
clean merchant or counterparty name without card numbers, dates or city codes.";

/// Categorise uncategorised transactions with the household's AI provider.
/// Returns how many were categorised; 0 when AI is not set up.
pub async fn categorize(
    db: &PgPool,
    defaults: &AiDefaults,
    models: &crate::models::Models,
    household_id: Uuid,
) -> Result<u64> {
    let Some(provider) = ai::provider_if_ready(
        db,
        household_id,
        defaults,
        Some(models),
        ai::Capability::Sorting,
    )
    .await?
    else {
        return Ok(0);
    };
    let categories: Vec<Category> = list_categories(db, household_id)
        .await?
        .into_iter()
        .filter(|c| c.kind != "transfer")
        .collect();
    let by_name: HashMap<String, Uuid> = categories
        .iter()
        .map(|c| (c.name.to_lowercase(), c.id))
        .collect();
    let names = |kind: &str| {
        categories
            .iter()
            .filter(|c| c.kind == kind)
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let header = format!(
        "Expense categories: {}\nIncome categories: {}\n\nTransactions (id | date | amount | payee | description):\n",
        names("expense"),
        names("income")
    );

    let job = homy_jobs::current();
    let left: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM transactions
         WHERE household_id = $1 AND category_id IS NULL AND transfer_id IS NULL",
    )
    .bind(household_id)
    .fetch_one(db)
    .await?;
    let left = left.min(AI_MAX_BATCHES as i64 * AI_BATCH);
    let mut attempted: Vec<Uuid> = Vec::new();
    let mut done = 0;
    for _ in 0..AI_MAX_BATCHES {
        let rows = sqlx::query_as::<_, PendingRow>(
            "SELECT id, booked_on, amount_minor, currency, payee, description FROM transactions
             WHERE household_id = $1 AND category_id IS NULL AND transfer_id IS NULL
               AND NOT (id = ANY($2))
             ORDER BY booked_on DESC LIMIT $3",
        )
        .bind(household_id)
        .bind(&attempted)
        .bind(AI_BATCH)
        .fetch_all(db)
        .await?;
        job.set(attempted.len() as i64, left);
        if rows.is_empty() {
            break;
        }
        let mut prompt = header.clone();
        for (i, r) in rows.iter().enumerate() {
            let digits = money::currency_digits(&r.currency);
            let major = r.amount_minor as f64 / 10f64.powi(digits as i32);
            prompt.push_str(&format!(
                "{} | {} | {:.*} {} | {} | {}\n",
                i + 1,
                r.booked_on,
                digits as usize,
                major,
                r.currency,
                r.payee,
                r.description.chars().take(160).collect::<String>()
            ));
        }
        attempted.extend(rows.iter().map(|r| r.id));
        let request = ExtractRequest {
            system: CATEGORIZE_SYSTEM.into(),
            instructions: prompt,
            schema: categorize_schema(),
            attachments: vec![],
        };
        let out = provider.extract(&request).await.map_err(ai::ai_error)?;
        ai::record(
            db,
            household_id,
            None,
            ai::UsageKind::Categorize,
            1,
            out.usage,
        )
        .await?;
        let answer: AiAnswer = serde_json::from_value(out.value)
            .map_err(|e| Error::internal(format!("unexpected AI output: {e}")))?;
        for item in answer.items {
            let Some(row) = item
                .id
                .trim()
                .parse::<usize>()
                .ok()
                .and_then(|i| rows.get(i.wrapping_sub(1)))
            else {
                continue;
            };
            let Some(cat) = by_name.get(&item.category.trim().to_lowercase()) else {
                continue;
            };
            let payee = item.payee.trim();
            let payee = (!payee.is_empty() && payee.chars().count() <= 60).then_some(payee);
            let r = sqlx::query(
                "UPDATE transactions SET category_id = $2, categorized_by = 'ai',
                    payee = coalesce($3, payee)
                 WHERE id = $1 AND category_id IS NULL",
            )
            .bind(row.id)
            .bind(cat)
            .bind(payee)
            .execute(db)
            .await?;
            done += r.rows_affected();
        }
    }
    Ok(done)
}

/// Queue AI categorisation for whatever is still uncategorised.
pub async fn queue_categorize(db: &PgPool, household_id: Uuid) -> Result<()> {
    homy_jobs::enqueue(
        db,
        homy_jobs::NewJob::new(CATEGORIZE_JOB, json!({}))
            .household(household_id)
            .max_attempts(3),
    )
    .await?;
    Ok(())
}
