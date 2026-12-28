//! Companies the household pays. A bank line, a bill, a subscription or a document names its
//! company in its own words ("ASSURA-BASIS SA", "Assura", "assura.ch"); each is linked to one
//! merchant, found by a normalised name. A merchant can carry a category, which its transactions
//! take and documents from it are tagged with. Paid bills are found among new payments.

use crate::apps::accounts::{self, visible_accounts};
use crate::apps::invoices::{self, Invoice};
use crate::apps::{AppId, AppSet, documents};
use crate::files_find::fold_sql;
use crate::reader::Extraction;
use crate::spaces::Viewer;
use crate::{Error, Result, new_id};
use chrono::{Datelike, Months, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

pub const LINK_JOB: &str = "merchants.link";

/// Rows linked per table and call; the rest waits for the next call.
const BATCH: i64 = 5000;
/// Days around a bill's dates that a payment of the same company and amount settles it.
const MATCH_DAYS: i32 = 10;

// ---------------------------------------------------------------- names

/// Words that don't tell companies apart: legal forms, web and country noise.
const NOISE: &[&str] = &[
    "ag",
    "sa",
    "gmbh",
    "sarl",
    "sàrl",
    "ltd",
    "limited",
    "inc",
    "llc",
    "co",
    "kg",
    "plc",
    "bv",
    "nv",
    "srl",
    "spa",
    "sas",
    "ab",
    "oy",
    "se",
    "the",
    "www",
    "com",
    "ch",
    "de",
    "fr",
    "net",
    "org",
    "schweiz",
    "suisse",
    "svizzera",
    "switzerland",
    "genossenschaft",
    "cooperative",
];

/// The name a company is found by: lower case, no punctuation, legal forms or numbers, at most
/// four words. Empty when nothing is left.
pub fn key(name: &str) -> String {
    let lower = name.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .filter(|w| !NOISE.contains(w))
        .filter(|w| !w.chars().all(|c| c.is_ascii_digit()))
        .take(4)
        .collect();
    words.join(" ")
}

/// Does `long` start with all the words of `short`?
fn word_prefix(short: &str, long: &str) -> bool {
    long.len() > short.len()
        && long.starts_with(short)
        && long.as_bytes().get(short.len()) == Some(&b' ')
}

/// The merchant a key belongs to: the same name or alias, else one whose name starts with the
/// other's words ("assura" and "assura basis"), the most specific first.
fn find(merchants: &[(Uuid, Vec<String>)], k: &str) -> Option<Uuid> {
    if let Some((id, _)) = merchants
        .iter()
        .find(|(_, keys)| keys.iter().any(|x| x == k))
    {
        return Some(*id);
    }
    merchants
        .iter()
        .flat_map(|(id, keys)| keys.iter().map(move |x| (*id, x)))
        .filter(|(_, x)| word_prefix(x, k) || word_prefix(k, x))
        .max_by_key(|(_, x)| if word_prefix(x, k) { x.len() } else { 0 })
        .map(|(id, _)| id)
}

/// Categories of companies most Swiss households pay, by the first words of their name.
const KNOWN: &[(&str, &str)] = &[
    ("assura", "insurance"),
    ("css", "insurance"),
    ("helsana", "insurance"),
    ("swica", "insurance"),
    ("sanitas", "insurance"),
    ("visana", "insurance"),
    ("groupe mutuel", "insurance"),
    ("concordia", "insurance"),
    ("kpt", "insurance"),
    ("sympany", "insurance"),
    ("atupri", "insurance"),
    ("oekk", "insurance"),
    ("egk", "insurance"),
    ("mobiliar", "insurance"),
    ("die mobiliar", "insurance"),
    ("mobiliere", "insurance"),
    ("la mobiliere", "insurance"),
    ("mobilière", "insurance"),
    ("la mobilière", "insurance"),
    ("axa", "insurance"),
    ("zurich", "insurance"),
    ("allianz", "insurance"),
    ("generali", "insurance"),
    ("baloise", "insurance"),
    ("helvetia", "insurance"),
    ("vaudoise", "insurance"),
    ("smile", "insurance"),
    ("swisscom", "telecom"),
    ("sunrise", "telecom"),
    ("salt", "telecom"),
    ("upc", "telecom"),
    ("yallo", "telecom"),
    ("wingo", "telecom"),
    ("init7", "telecom"),
    ("migros", "groceries"),
    ("coop", "groceries"),
    ("denner", "groceries"),
    ("aldi", "groceries"),
    ("lidl", "groceries"),
    ("volg", "groceries"),
    ("spar", "groceries"),
    ("sbb", "transport"),
    ("cff", "transport"),
    ("ffs", "transport"),
    ("postauto", "transport"),
    ("bls", "transport"),
    ("mobility", "transport"),
    ("romande energie", "utilities"),
    ("ewz", "utilities"),
    ("sig", "utilities"),
    ("bkw", "utilities"),
    ("groupe e", "utilities"),
    ("iwb", "utilities"),
    ("ekz", "utilities"),
    ("serafe", "utilities"),
    ("netflix", "subscriptions"),
    ("spotify", "subscriptions"),
    ("disney", "subscriptions"),
    ("galaxus", "shopping"),
    ("digitec", "shopping"),
    ("zalando", "shopping"),
    ("ikea", "shopping"),
    ("interdiscount", "shopping"),
    ("manor", "shopping"),
    ("mcdonalds", "dining"),
    ("mcdonald s", "dining"),
    ("starbucks", "dining"),
    ("migrol", "car"),
    ("avia", "car"),
    ("shell", "car"),
    ("agrola", "car"),
    ("tamoil", "car"),
];

/// The category key of a well-known company.
pub fn known_category(k: &str) -> Option<&'static str> {
    KNOWN
        .iter()
        .filter(|(name, _)| *name == k || word_prefix(name, k))
        .max_by_key(|(name, _)| name.len())
        .map(|(_, c)| *c)
}

// ---------------------------------------------------------------- linking

/// The household's merchants, loaded once for a batch of names.
struct Resolver {
    household_id: Uuid,
    merchants: Vec<(Uuid, Vec<String>)>,
}

impl Resolver {
    async fn load(db: &PgPool, household_id: Uuid) -> Result<Self> {
        let rows: Vec<(Uuid, String, Vec<String>)> =
            sqlx::query_as("SELECT id, key, aliases FROM merchants WHERE household_id = $1")
                .bind(household_id)
                .fetch_all(db)
                .await?;
        Ok(Resolver {
            household_id,
            merchants: rows
                .into_iter()
                .map(|(id, k, mut aliases)| {
                    aliases.insert(0, k);
                    (id, aliases)
                })
                .collect(),
        })
    }

    /// The merchant for `name`, added when there is none yet. `category` is its category when it
    /// is new (a well-known company's otherwise).
    async fn id_for(
        &mut self,
        db: &PgPool,
        name: &str,
        category: Option<Uuid>,
    ) -> Result<Option<Uuid>> {
        let k = key(name);
        if k.is_empty() {
            return Ok(None);
        }
        if let Some(id) = find(&self.merchants, &k) {
            return Ok(Some(id));
        }
        let category = match category {
            Some(c) => Some(c),
            None => match known_category(&k) {
                Some(cat) => {
                    accounts::ensure_categories(db, self.household_id).await?;
                    sqlx::query_scalar(
                        "SELECT id FROM categories WHERE household_id = $1 AND key = $2",
                    )
                    .bind(self.household_id)
                    .bind(cat)
                    .fetch_optional(db)
                    .await?
                }
                None => None,
            },
        };
        let display: String = name.trim().chars().take(120).collect();
        let (id,): (Uuid,) = sqlx::query_as(
            "INSERT INTO merchants (id, household_id, name, key, category_id)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (household_id, key) DO UPDATE SET key = EXCLUDED.key
             RETURNING id",
        )
        .bind(new_id())
        .bind(self.household_id)
        .bind(display)
        .bind(&k)
        .bind(category)
        .fetch_one(db)
        .await?;
        self.merchants.push((id, vec![k]));
        Ok(Some(id))
    }
}

/// Link transactions, bills, subscriptions and read documents that have no merchant yet, give
/// uncategorised transactions their merchant's category, then settle bills paid by new payments.
/// Returns the number of rows linked.
pub async fn link_pending(db: &PgPool, household_id: Uuid) -> Result<usize> {
    let mut r = Resolver::load(db, household_id).await?;
    let mut linked = 0;
    for (table, name) in [
        ("transactions", "coalesce(nullif(payee, ''), description)"),
        ("invoices", "payee"),
        ("subscriptions", "name"),
        ("documents", "coalesce(reading->>'issuer', '')"),
    ] {
        let rows: Vec<(Uuid, String)> = sqlx::query_as(&format!(
            "SELECT id, {name} FROM {table}
             WHERE household_id = $1 AND merchant_id IS NULL AND {name} <> ''
             ORDER BY created_at DESC LIMIT {BATCH}"
        ))
        .bind(household_id)
        .fetch_all(db)
        .await?;
        for (id, n) in rows {
            if let Some(m) = r.id_for(db, &n, None).await? {
                sqlx::query(&format!(
                    "UPDATE {table} SET merchant_id = $2 WHERE id = $1"
                ))
                .bind(id)
                .bind(m)
                .execute(db)
                .await?;
                linked += 1;
            }
        }
    }
    apply_categories(db, household_id, None).await?;
    match_bills(db, household_id).await?;
    Ok(linked)
}

/// [`link_pending`] after a change; a failure is logged, never the change's.
pub async fn after_change(db: &PgPool, household_id: Uuid) {
    if let Err(e) = link_pending(db, household_id).await {
        tracing::warn!(household = %household_id, "linking merchants: {e}");
    }
}

/// Uncategorised transactions (and those the AI sorted) take their merchant's category; `only`
/// limits it to one merchant's.
async fn apply_categories(db: &PgPool, household_id: Uuid, only: Option<Uuid>) -> Result<u64> {
    Ok(sqlx::query(
        "UPDATE transactions t SET category_id = m.category_id, categorized_by = 'merchant'
         FROM merchants m
         WHERE t.household_id = $1 AND m.id = t.merchant_id AND m.category_id IS NOT NULL
           AND t.transfer_id IS NULL AND ($2::uuid IS NULL OR m.id = $2)
           AND (t.category_id IS NULL OR t.categorized_by IN ('ai', 'merchant'))
           AND t.category_id IS DISTINCT FROM m.category_id",
    )
    .bind(household_id)
    .bind(only)
    .execute(db)
    .await?
    .rows_affected())
}

/// Mark open bills paid by a payment found among the transactions: the bill's QR reference is in
/// the bank line, or the same company and amount within [`MATCH_DAYS`] of the bill's dates.
/// A payment settles one bill; a match a member undid is not made again.
pub async fn match_bills(db: &PgPool, household_id: Uuid) -> Result<u64> {
    Ok(sqlx::query(&format!(
        "WITH cand AS (
             SELECT i.id AS invoice_id, t.id AS tx_id, t.booked_on,
                    (i.reference <> '' AND length(regexp_replace(i.reference, '\\D', '', 'g')) >= 6
                     AND strpos(regexp_replace(t.description, '\\D', '', 'g'),
                                regexp_replace(i.reference, '\\D', '', 'g')) > 0) AS by_reference,
                    abs(t.booked_on - coalesce(i.due_date, i.issue_date, i.created_at::date)) AS gap
             FROM invoices i
             JOIN transactions t ON t.household_id = i.household_id
             WHERE i.household_id = $1 AND i.status = 'open'
               AND t.amount_minor = -i.amount_minor AND t.currency = i.currency
               AND NOT (t.id = ANY(i.unmatched))
               AND NOT EXISTS (SELECT 1 FROM invoices x WHERE x.paid_transaction_id = t.id)
         ),
         ok AS (
             SELECT c.* FROM cand c JOIN invoices i ON i.id = c.invoice_id
             JOIN transactions t ON t.id = c.tx_id
             WHERE c.by_reference
                OR (i.merchant_id IS NOT NULL AND t.merchant_id = i.merchant_id
                    AND t.booked_on BETWEEN
                        coalesce(i.issue_date, i.due_date, i.created_at::date) - {MATCH_DAYS}
                        AND coalesce(i.due_date, i.issue_date, i.created_at::date) + {MATCH_DAYS})
         ),
         per_bill AS (
             SELECT DISTINCT ON (invoice_id) * FROM ok
             ORDER BY invoice_id, by_reference DESC, gap, booked_on
         ),
         chosen AS (
             SELECT DISTINCT ON (tx_id) * FROM per_bill
             ORDER BY tx_id, by_reference DESC, gap
         )
         UPDATE invoices i SET status = 'paid', paid_on = c.booked_on,
                paid_transaction_id = c.tx_id, paid_by = 'auto'
         FROM chosen c WHERE i.id = c.invoice_id"
    ))
    .bind(household_id)
    .execute(db)
    .await?
    .rows_affected())
}

/// A document was read: link it to the company that issued it, and tag it with that company's
/// category (a receipt's own category when the company has none yet).
pub async fn on_document_indexed(
    db: &PgPool,
    household_id: Uuid,
    document_id: Uuid,
    x: &Extraction,
) -> Result<()> {
    if x.issuer.trim().is_empty() {
        return Ok(());
    }
    let hint: Option<Uuid> = if x.category.trim().is_empty() {
        None
    } else {
        accounts::ensure_categories(db, household_id).await?;
        sqlx::query_scalar(
            "SELECT id FROM categories
             WHERE household_id = $1 AND kind = 'expense' AND lower(name) = lower($2)",
        )
        .bind(household_id)
        .bind(x.category.trim())
        .fetch_optional(db)
        .await?
    };
    let mut r = Resolver::load(db, household_id).await?;
    let Some(m) = r.id_for(db, &x.issuer, hint).await? else {
        return Ok(());
    };
    sqlx::query("UPDATE documents SET merchant_id = $2 WHERE id = $1 AND household_id = $3")
        .bind(document_id)
        .bind(m)
        .bind(household_id)
        .execute(db)
        .await?;
    // Its category, else the one its payments usually have.
    let category: Option<String> = sqlx::query_scalar(
        "SELECT c.name FROM merchants m JOIN categories c ON c.id = m.category_id WHERE m.id = $1
         UNION ALL
         (SELECT c.name FROM transactions t JOIN categories c ON c.id = t.category_id
          WHERE t.merchant_id = $1 AND c.kind = 'expense'
          GROUP BY c.name ORDER BY count(*) DESC LIMIT 1)
         LIMIT 1",
    )
    .bind(m)
    .fetch_optional(db)
    .await?;
    if let Some(c) = category {
        documents::add_auto_tags(db, document_id, &[c.to_lowercase().as_str()]).await?;
    }
    Ok(())
}

// ---------------------------------------------------------------- reading

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct Merchant {
    pub id: Uuid,
    pub name: String,
    pub category_id: Option<Uuid>,
    /// Other names it is known by.
    pub aliases: Vec<String>,
    /// Transactions the member sees.
    pub transactions: i64,
    /// Spent over the last 12 months, in the household currency.
    pub spent_minor: i64,
    pub currency: String,
    pub last_seen: Option<NaiveDate>,
    pub bills: i64,
    pub subscriptions: i64,
}

#[derive(Debug, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct MerchantQuery {
    /// Part of the name.
    pub q: Option<String>,
}

/// Merchants with something the member sees: a transaction on an account they see, a bill, a
/// subscription, or a document in their spaces (Documents on).
fn select(n: usize) -> String {
    let start = "(date_trunc('month', current_date) - interval '11 months')::date";
    format!(
        "SELECT m.id, m.name, m.category_id, m.aliases,
                count(t.id) AS transactions,
                coalesce(sum(-t.amount_minor) FILTER (
                    WHERE t.amount_minor < 0 AND t.currency = h.currency AND t.booked_on >= {start}
                ), 0)::BIGINT AS spent_minor,
                h.currency,
                max(t.booked_on) AS last_seen,
                (SELECT count(*) FROM invoices i WHERE i.merchant_id = m.id AND {inv}) AS bills,
                (SELECT count(*) FROM subscriptions s
                 WHERE s.merchant_id = m.id AND s.status <> 'cancelled' AND {sub}) AS subscriptions
         FROM merchants m
         JOIN households h ON h.id = m.household_id
         LEFT JOIN transactions t ON t.merchant_id = m.id AND t.{}
         WHERE m.household_id = $1",
        visible_accounts(n),
        inv = Viewer::sql("i.space_id", n),
        sub = Viewer::sql("s.space_id", n)
    )
}

fn visible_having(n: usize, docs: usize) -> String {
    format!(
        "HAVING count(t.id) > 0
            OR EXISTS (SELECT 1 FROM invoices i WHERE i.merchant_id = m.id AND {inv})
            OR EXISTS (SELECT 1 FROM subscriptions s WHERE s.merchant_id = m.id AND {sub})
            OR (${docs}::bool AND EXISTS (
                SELECT 1 FROM documents d WHERE d.merchant_id = m.id AND {}))",
        Viewer::sql("d.space_id", n),
        inv = Viewer::sql("i.space_id", n),
        sub = Viewer::sql("s.space_id", n)
    )
}

pub async fn list(
    db: &PgPool,
    v: &Viewer,
    apps: AppSet,
    q: MerchantQuery,
) -> Result<Vec<Merchant>> {
    let q = q.q.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    Ok(sqlx::query_as::<_, Merchant>(&format!(
        "{} AND ($3::text IS NULL OR {} LIKE '%' || {} || '%')
         GROUP BY m.id, h.currency {}
         ORDER BY spent_minor DESC, lower(m.name)",
        select(2),
        fold_sql("m.name || E'\\n' || array_to_string(m.aliases, E'\\n')"),
        fold_sql("$3"),
        visible_having(2, 4)
    ))
    .bind(v.household_id)
    .bind(v.bind_list())
    .bind(q)
    .bind(apps.contains(AppId::Documents))
    .fetch_all(db)
    .await?)
}

pub async fn get(db: &PgPool, v: &Viewer, apps: AppSet, id: Uuid) -> Result<Merchant> {
    sqlx::query_as::<_, Merchant>(&format!(
        "{} AND m.id = $3 GROUP BY m.id, h.currency {}",
        select(2),
        visible_having(2, 4)
    ))
    .bind(v.household_id)
    .bind(v.bind())
    .bind(id)
    .bind(apps.contains(AppId::Documents))
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("merchant"))
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct MonthSpent {
    /// First day of the month.
    pub month: NaiveDate,
    pub spent_minor: i64,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct MerchantTransaction {
    pub id: Uuid,
    pub account_id: Uuid,
    pub account_name: String,
    pub booked_on: NaiveDate,
    pub amount_minor: i64,
    pub currency: String,
    pub payee: String,
    pub category_id: Option<Uuid>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct MerchantSubscription {
    pub id: Uuid,
    pub name: String,
    pub amount_minor: i64,
    pub currency: String,
    pub interval: String,
    pub interval_count: i32,
    pub status: String,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct MerchantDocument {
    pub id: Uuid,
    pub title: String,
    pub kind: String,
    pub doc_date: Option<NaiveDate>,
}

/// Everything about one company the member sees.
#[derive(Debug, Serialize, ToSchema)]
pub struct MerchantDetail {
    pub merchant: Merchant,
    /// The last 12 months, oldest first, in the household currency.
    pub months: Vec<MonthSpent>,
    /// The latest 50.
    pub transactions: Vec<MerchantTransaction>,
    pub bills: Vec<Invoice>,
    pub subscriptions: Vec<MerchantSubscription>,
    /// Only while Documents is on.
    pub documents: Vec<MerchantDocument>,
}

pub async fn detail(db: &PgPool, v: &Viewer, apps: AppSet, id: Uuid) -> Result<MerchantDetail> {
    let merchant = get(db, v, apps, id).await?;
    let hid = v.household_id;
    let start = {
        let today = Utc::now().date_naive();
        let first = today.with_day(1).unwrap_or(today);
        first.checked_sub_months(Months::new(11)).unwrap_or(first)
    };
    let months = sqlx::query_as::<_, MonthSpent>(&format!(
        "SELECT g.month::date AS month,
                coalesce(sum(-t.amount_minor) FILTER (WHERE t.amount_minor < 0), 0)::BIGINT
                    AS spent_minor
         FROM generate_series($3::date, $3::date + interval '11 months', interval '1 month')
              AS g(month)
         LEFT JOIN transactions t ON t.merchant_id = $4 AND t.household_id = $1
              AND t.currency = $5 AND date_trunc('month', t.booked_on) = g.month AND t.{}
         GROUP BY g.month ORDER BY g.month",
        visible_accounts(2)
    ))
    .bind(hid)
    .bind(v.bind())
    .bind(start)
    .bind(id)
    .bind(&merchant.currency)
    .fetch_all(db)
    .await?;
    let transactions = sqlx::query_as::<_, MerchantTransaction>(&format!(
        "SELECT t.id, t.account_id, a.name AS account_name, t.booked_on, t.amount_minor,
                t.currency, coalesce(nullif(t.payee, ''), t.description) AS payee, t.category_id
         FROM transactions t JOIN accounts a ON a.id = t.account_id
         WHERE t.household_id = $1 AND t.merchant_id = $3 AND t.{}
         ORDER BY t.booked_on DESC, t.created_at DESC LIMIT 50",
        visible_accounts(2)
    ))
    .bind(hid)
    .bind(v.bind())
    .bind(id)
    .fetch_all(db)
    .await?;
    let bill_ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM invoices WHERE household_id = $1 AND merchant_id = $2
         ORDER BY coalesce(due_date, issue_date) DESC NULLS LAST LIMIT 50",
    )
    .bind(hid)
    .bind(id)
    .fetch_all(db)
    .await?;
    let mut bills = Vec::with_capacity(bill_ids.len());
    for b in bill_ids {
        if let Ok(bill) = invoices::get(db, v, b).await {
            bills.push(bill);
        }
    }
    let subscriptions = sqlx::query_as::<_, MerchantSubscription>(&format!(
        "SELECT id, name, amount_minor, currency, interval, interval_count, status
         FROM subscriptions WHERE household_id = $1 AND merchant_id = $2 AND {}
         ORDER BY name",
        Viewer::sql("space_id", 3)
    ))
    .bind(hid)
    .bind(id)
    .bind(v.bind())
    .fetch_all(db)
    .await?;
    let documents = if apps.contains(AppId::Documents) {
        sqlx::query_as::<_, MerchantDocument>(&format!(
            "SELECT id, title, kind, doc_date FROM documents
             WHERE household_id = $1 AND merchant_id = $3 AND {}
             ORDER BY doc_date DESC NULLS LAST, created_at DESC LIMIT 50",
            Viewer::sql("space_id", 2)
        ))
        .bind(hid)
        .bind(v.bind())
        .bind(id)
        .fetch_all(db)
        .await?
    } else {
        vec![]
    };
    Ok(MerchantDetail {
        merchant,
        months,
        transactions,
        bills,
        subscriptions,
        documents,
    })
}

// ---------------------------------------------------------------- changing

/// Rename a merchant or set its category; `null` clears the category.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateMerchant {
    pub name: Option<String>,
    #[serde(default, deserialize_with = "invoices::double_option")]
    #[schema(value_type = Option<String>, format = Uuid)]
    pub category_id: Option<Option<Uuid>>,
}

/// Set its category: the merchant's transactions without one (or sorted by the AI) take it.
pub async fn update(
    db: &PgPool,
    v: &Viewer,
    apps: AppSet,
    id: Uuid,
    input: UpdateMerchant,
) -> Result<Merchant> {
    get(db, v, apps, id).await?;
    let name = match input.name.as_deref().map(str::trim) {
        Some("") => return Err(Error::validation("a company needs a name")),
        Some(n) => Some(n.chars().take(120).collect::<String>()),
        None => None,
    };
    if let Some(Some(c)) = input.category_id {
        accounts::check_category(db, v.household_id, c).await?;
    }
    sqlx::query(
        "UPDATE merchants SET name = coalesce($3, name),
                category_id = CASE WHEN $4 THEN $5 ELSE category_id END
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(name)
    .bind(input.category_id.is_some())
    .bind(input.category_id.flatten())
    .execute(db)
    .await?;
    if input.category_id.is_some() {
        apply_categories(db, v.household_id, Some(id)).await?;
    }
    get(db, v, apps, id).await
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MergeMerchant {
    /// The merchant that stays.
    pub into: Uuid,
}

/// Merge a merchant into another: everything linked to it moves, and its names become the
/// other's aliases, so the same wording is found there from now on.
pub async fn merge(
    db: &PgPool,
    v: &Viewer,
    apps: AppSet,
    id: Uuid,
    input: MergeMerchant,
) -> Result<Merchant> {
    if id == input.into {
        return Err(Error::validation("pick another company"));
    }
    get(db, v, apps, id).await?;
    get(db, v, apps, input.into).await?;
    let mut tx = db.begin().await?;
    for table in ["transactions", "invoices", "subscriptions", "documents"] {
        sqlx::query(&format!(
            "UPDATE {table} SET merchant_id = $2 WHERE household_id = $3 AND merchant_id = $1"
        ))
        .bind(id)
        .bind(input.into)
        .bind(v.household_id)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "UPDATE merchants m SET
             aliases = ARRAY(SELECT DISTINCT unnest(m.aliases || o.aliases || ARRAY[o.key])),
             category_id = coalesce(m.category_id, o.category_id)
         FROM merchants o
         WHERE m.id = $2 AND o.id = $1 AND m.household_id = $3",
    )
    .bind(id)
    .bind(input.into)
    .bind(v.household_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM merchants WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(v.household_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    apply_categories(db, v.household_id, Some(input.into)).await?;
    match_bills(db, v.household_id).await?;
    get(db, v, apps, input.into).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        assert_eq!(key("ASSURA-BASIS SA"), "assura basis");
        assert_eq!(key("Swisscom (Schweiz) AG"), "swisscom");
        assert_eq!(key("www.galaxus.ch"), "galaxus");
        assert_eq!(key("Migros 1234 Lausanne"), "migros lausanne");
        assert_eq!(key("La Mobilière"), "la mobilière");
        assert_eq!(key("AG"), "");
    }

    #[test]
    fn finding() {
        let a = Uuid::from_u128(1);
        let b = Uuid::from_u128(2);
        let c = Uuid::from_u128(3);
        let list = vec![
            (a, vec!["assura".to_string()]),
            (b, vec!["migros".to_string(), "migros online".to_string()]),
            (c, vec!["migros bank".to_string()]),
        ];
        assert_eq!(find(&list, "assura"), Some(a));
        assert_eq!(find(&list, "assura basis"), Some(a));
        assert_eq!(find(&list, "migros online"), Some(b));
        // The most specific name wins.
        assert_eq!(find(&list, "migros bank zurich"), Some(c));
        assert_eq!(find(&list, "coop"), None);
        assert_eq!(find(&list, "assurance"), None);
    }

    #[test]
    fn known_companies() {
        assert_eq!(known_category("assura basis"), Some("insurance"));
        assert_eq!(known_category("swisscom"), Some("telecom"));
        assert_eq!(known_category("la mobilière"), Some("insurance"));
        assert_eq!(known_category("cssx"), None);
        assert_eq!(known_category("unknown shop"), None);
    }
}
