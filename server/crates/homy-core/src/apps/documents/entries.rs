//! A document as the source of entries in other apps: a bill from an invoice, an expense from a
//! receipt, a subscription from a contract, an appointment from a letter.
//!
//! What a document could give is worked out from its reading each time it is asked for, for the
//! apps that are on and the entries it has no link to yet. A member creates an entry from a
//! suggestion (edited or not) or dismisses it. The household may let some be created on their
//! own: bills from Swiss QR-bills (exact), or everything the AI is sure of. Appointments are
//! only suggested, since a letter's time has no time zone.

use super::settings::{self, AutoEntries};
use crate::apps::{self, AppId, AppSet};
use crate::apps::{accounts, calendar, invoices, subscriptions};
use crate::money;
use crate::reader::{Appointment, Extraction, Recurring};
use crate::spaces::Viewer;
use crate::{Error, Result};
use chrono::{Duration, NaiveDate, NaiveTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use sqlx::types::Json;
use utoipa::ToSchema;
use uuid::Uuid;

/// How sure the AI must be for "confident" automatic entries.
const CONFIDENT: f32 = 0.9;
/// Days between a receipt and the bank transaction it matches.
const MATCH_DAYS: i64 = 3;

/// The kind of entry a document gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
#[schema(as = EntryTarget)]
pub enum Target {
    Bill,
    Expense,
    Subscription,
    Event,
}

impl Target {
    pub const ALL: [Target; 4] = [
        Target::Bill,
        Target::Expense,
        Target::Subscription,
        Target::Event,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Target::Bill => "bill",
            Target::Expense => "expense",
            Target::Subscription => "subscription",
            Target::Event => "event",
        }
    }

    pub fn parse(s: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|t| t.as_str() == s)
            .ok_or_else(|| Error::validation(format!("unknown entry {s}")))
    }

    /// The app that holds this kind of entry: the one place to change when apps merge.
    pub fn app(self) -> AppId {
        match self {
            Target::Bill | Target::Expense | Target::Subscription => AppId::Money,
            Target::Event => AppId::Calendar,
        }
    }

    fn table(self) -> &'static str {
        match self {
            Target::Bill => "invoices",
            Target::Expense => "transactions",
            Target::Subscription => "subscriptions",
            Target::Event => "events",
        }
    }

    fn wanted(self, s: &settings::Entries) -> bool {
        match self {
            Target::Bill => s.bills,
            Target::Expense => s.expenses,
            Target::Subscription => s.subscriptions,
            Target::Event => s.events,
        }
    }
}

/// A bill to pay.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BillEntry {
    pub payee: String,
    pub amount_minor: i64,
    pub currency: String,
    pub issue_date: Option<NaiveDate>,
    pub due_date: Option<NaiveDate>,
    #[serde(default)]
    pub reference: String,
    #[serde(default)]
    pub iban: String,
    /// From a Swiss QR-bill: exact, not read by the AI.
    #[serde(default)]
    pub exact: bool,
    /// Which of the document's suggestions this is (`event:1`): once added, that one isn't
    /// suggested again while the others stay.
    #[serde(default)]
    pub key: String,
}

/// A bank transaction a receipt matches.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MatchedTransaction {
    pub id: Uuid,
    pub booked_on: NaiveDate,
    pub amount_minor: i64,
    pub currency: String,
    pub payee: String,
    pub account: String,
}

/// An expense: the receipt attached to a transaction already there, or a new one.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ExpenseEntry {
    /// Attach the receipt to this transaction rather than create one.
    pub transaction_id: Option<Uuid>,
    /// The account of a new transaction.
    pub account_id: Option<Uuid>,
    /// What was paid, positive, in the account's currency.
    pub amount_minor: i64,
    pub currency: String,
    pub booked_on: NaiveDate,
    #[serde(default)]
    pub payee: String,
    pub category_id: Option<Uuid>,
    /// In a suggestion: the transaction that matches the receipt.
    #[serde(default)]
    pub matched: Option<MatchedTransaction>,
    /// Which of the document's suggestions this is (`event:1`): once added, that one isn't
    /// suggested again while the others stay.
    #[serde(default)]
    pub key: String,
}

/// A subscription a contract starts.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SubscriptionEntry {
    pub name: String,
    pub amount_minor: i64,
    pub currency: String,
    /// `week`, `month`, `quarter` or `year`.
    pub interval: String,
    pub anchor_date: Option<NaiveDate>,
    pub notice_days: Option<i32>,
    pub ends_on: Option<NaiveDate>,
    /// Which of the document's suggestions this is (`event:1`): once added, that one isn't
    /// suggested again while the others stay.
    #[serde(default)]
    pub key: String,
}

/// An appointment or deadline in the calendar.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct EventEntry {
    pub title: String,
    pub date: NaiveDate,
    /// `HH:MM`; none for the whole day.
    pub time: Option<String>,
    #[serde(default)]
    pub location: String,
    /// IANA time zone of `time` (the member's); UTC when absent.
    pub tz: Option<String>,
    /// Which of the document's suggestions this is (`event:1`): once added, that one isn't
    /// suggested again while the others stay.
    #[serde(default)]
    pub key: String,
}

/// An entry a document could give, or one to create.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(tag = "target", rename_all = "lowercase")]
#[schema(as = DocumentEntry)]
pub enum Entry {
    Bill(BillEntry),
    Expense(ExpenseEntry),
    Subscription(SubscriptionEntry),
    Event(EventEntry),
}

impl Entry {
    /// Which suggestion this is; empty for an entry that isn't one.
    pub fn key(&self) -> &str {
        match self {
            Entry::Bill(e) => &e.key,
            Entry::Expense(e) => &e.key,
            Entry::Subscription(e) => &e.key,
            Entry::Event(e) => &e.key,
        }
    }

    fn with_key(mut self, key: String) -> Self {
        match &mut self {
            Entry::Bill(e) => e.key = key,
            Entry::Expense(e) => e.key = key,
            Entry::Subscription(e) => e.key = key,
            Entry::Event(e) => e.key = key,
        }
        self
    }

    pub fn target(&self) -> Target {
        match self {
            Entry::Bill(_) => Target::Bill,
            Entry::Expense(_) => Target::Expense,
            Entry::Subscription(_) => Target::Subscription,
            Entry::Event(_) => Target::Event,
        }
    }
}

/// An entry the document is the source of.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(as = EntryLink)]
pub struct Link {
    pub target: Target,
    pub id: Uuid,
    pub title: String,
    pub amount_minor: Option<i64>,
    pub currency: Option<String>,
    pub date: Option<NaiveDate>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentEntries {
    /// What the document could still give, for the apps that are on.
    pub suggestions: Vec<Entry>,
    /// Entries made from it, in apps that are on.
    pub links: Vec<Link>,
}

/// Which entries the reader should look for: apps on and wanted by the household.
#[derive(Debug, Clone, Copy, Default)]
pub struct Wanted {
    pub bill: bool,
    pub expense: bool,
    pub subscription: bool,
    pub event: bool,
}

pub async fn wanted(db: &PgPool, household_id: Uuid) -> Result<Wanted> {
    let apps = apps::enabled(db, household_id).await?;
    let s = settings::get(db, household_id).await?.entries;
    let on = |t: Target| apps.contains(t.app()) && t.wanted(&s);
    Ok(Wanted {
        bill: on(Target::Bill),
        expense: on(Target::Expense),
        subscription: on(Target::Subscription),
        event: on(Target::Event),
    })
}

/// What a document gave and could still give.
pub async fn list(db: &PgPool, v: &Viewer, document_id: Uuid) -> Result<DocumentEntries> {
    super::get_document(db, v, document_id).await?;
    let apps = apps::enabled(db, v.household_id).await?;
    let links = links(db, v, document_id, apps).await?;
    let suggestions = suggest(db, v, document_id, apps, &links).await?;
    Ok(DocumentEntries { suggestions, links })
}

/// Entries made from a document, in apps that are on.
async fn links(db: &PgPool, v: &Viewer, document_id: Uuid, apps: AppSet) -> Result<Vec<Link>> {
    let household_id = v.household_id;
    let mut out = Vec::new();
    type Row = (Uuid, String, Option<i64>, Option<String>, Option<NaiveDate>);
    for t in Target::ALL {
        if !apps.contains(t.app()) {
            continue;
        }
        let sql = match t {
            Target::Bill => {
                format!(
                    "SELECT id, payee, amount_minor, currency, coalesce(due_date, issue_date)
                     FROM invoices WHERE household_id = $1 AND document_id = $2 AND {}
                     ORDER BY created_at",
                    Viewer::sql("space_id", 3)
                )
            }
            Target::Expense => {
                format!(
                    "SELECT id, coalesce(nullif(payee, ''), description), amount_minor, currency,
                            booked_on
                     FROM transactions WHERE household_id = $1 AND document_id = $2 AND {}
                     ORDER BY booked_on",
                    accounts::visible_accounts(3)
                )
            }
            Target::Subscription => {
                format!(
                    "SELECT id, name, amount_minor, currency, anchor_date
                     FROM subscriptions WHERE household_id = $1 AND document_id = $2 AND {}
                     ORDER BY created_at",
                    Viewer::sql("space_id", 3)
                )
            }
            Target::Event => {
                format!(
                    "SELECT id, title, NULL::BIGINT, NULL::TEXT, starts_at::date
                     FROM events WHERE household_id = $1 AND document_id = $2 AND {}
                     ORDER BY starts_at",
                    Viewer::sql("space_id", 3)
                )
            }
        };
        let rows: Vec<Row> = sqlx::query_as(&sql)
            .bind(household_id)
            .bind(document_id)
            .bind(v.bind())
            .fetch_all(db)
            .await?;
        out.extend(
            rows.into_iter()
                .map(|(id, title, amount, currency, date)| Link {
                    target: t,
                    id,
                    title,
                    amount_minor: amount,
                    currency,
                    date,
                }),
        );
    }
    Ok(out)
}

/// What the document's reading could still give, for the apps that are on and wanted by the
/// household: a bill and an expense (one each, until one is linked), and a subscription per
/// regular payment and an event per appointment read. Each has a key (`event:1`); one added or
/// dismissed is settled, the others stay. A whole kind dismissed before keys (`event`), or linked
/// before keys, is settled as a whole.
async fn suggest(
    db: &PgPool,
    v: &Viewer,
    document_id: Uuid,
    apps: AppSet,
    links: &[Link],
) -> Result<Vec<Entry>> {
    let (kind, created, reading, dismissed): (
        String,
        chrono::DateTime<Utc>,
        Option<Json<Extraction>>,
        Vec<String>,
    ) = {
        let household_id = v.household_id;
        sqlx::query_as(
            "SELECT kind, created_at, reading, dismissed_entries FROM documents
         WHERE id = $1 AND household_id = $2",
        )
        .bind(document_id)
        .bind(household_id)
        .fetch_one(db)
        .await?
    };
    let household_id = v.household_id;
    let Some(Json(x)) = reading else {
        return Ok(Vec::new());
    };
    let s = settings::get(db, household_id).await?.entries;
    let open = |t: Target| {
        let keyed = dismissed.iter().any(|d| key_target(d) == Some(t));
        let single = matches!(t, Target::Bill | Target::Expense);
        apps.contains(t.app())
            && t.wanted(&s)
            && !dismissed.iter().any(|d| d == t.as_str())
            && !(links.iter().any(|l| l.target == t) && (single || !keyed))
    };
    let settled = |key: &str| dismissed.iter().any(|d| d == key);
    let currency = household_currency(db, household_id).await?;
    let mut out = Vec::new();
    if open(Target::Bill)
        && let Some(e) = bill(&kind, &x, &currency)
    {
        out.push(Entry::Bill(e));
    }
    if open(Target::Expense)
        && let Some(e) = expense(db, v, &kind, &x, &currency, created).await?
    {
        out.push(Entry::Expense(e));
    }
    if open(Target::Subscription) {
        for (i, r) in x.payments().into_iter().enumerate() {
            if let Some(e) = subscription(&kind, r, &x, &currency) {
                out.push(Entry::Subscription(e).with_key(format!("subscription:{i}")));
            }
        }
    }
    if open(Target::Event) {
        for (i, a) in x.appointments().into_iter().enumerate() {
            if let Some(e) = event(a, &x) {
                out.push(Entry::Event(e).with_key(format!("event:{i}")));
            }
        }
    }
    let out = out
        .into_iter()
        .map(|e| match e.key() {
            "" => {
                let key = format!("{}:0", e.target().as_str());
                e.with_key(key)
            }
            _ => e,
        })
        .filter(|e| !settled(e.key()))
        .collect();
    Ok(out)
}

async fn household_currency(db: &PgPool, household_id: Uuid) -> Result<String> {
    Ok(
        sqlx::query_scalar("SELECT currency FROM households WHERE id = $1")
            .bind(household_id)
            .fetch_one(db)
            .await?,
    )
}

/// The kind of entry a suggestion's key names (`event:1`), when it is a key.
fn key_target(key: &str) -> Option<Target> {
    let (t, i) = key.split_once(':')?;
    i.parse::<u8>().ok()?;
    Target::parse(t).ok()
}

/// A key for this kind of entry, or none.
fn checked_key(key: &str, target: Target) -> Result<Option<&str>> {
    let key = key.trim();
    if key.is_empty() {
        return Ok(None);
    }
    if key_target(key) != Some(target) {
        return Err(Error::validation("unknown suggestion"));
    }
    Ok(Some(key))
}

/// Settle a suggestion (or a whole kind): it isn't suggested again.
async fn settle(db: &PgPool, document_id: Uuid, key: &str) -> Result<()> {
    sqlx::query(
        "UPDATE documents SET dismissed_entries = array_append(dismissed_entries, $2)
         WHERE id = $1 AND NOT ($2 = ANY(dismissed_entries))",
    )
    .bind(document_id)
    .bind(key)
    .execute(db)
    .await?;
    Ok(())
}

fn date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

fn currency_or(c: &str, fallback: &str) -> String {
    money::currency(c).unwrap_or_else(|_| fallback.to_string())
}

/// An invoice with an amount and a payee.
fn bill(kind: &str, x: &Extraction, currency: &str) -> Option<BillEntry> {
    if kind != "invoice" || x.money.amount <= 0.0 {
        return None;
    }
    let payee = [&x.money.payee, &x.issuer]
        .into_iter()
        .map(|p| p.trim())
        .find(|p| !p.is_empty())?
        .to_string();
    let currency = currency_or(&x.money.currency, currency);
    Some(BillEntry {
        key: String::new(),
        payee,
        amount_minor: money::from_major(x.money.amount, &currency),
        currency,
        issue_date: x.date(),
        due_date: date(&x.money.due_date),
        reference: x.money.reference.trim().to_string(),
        iban: x.money.iban.trim().to_string(),
        exact: x.qr_bill,
    })
}

/// A receipt with an amount: the matching transaction if there is one, else a new expense on the
/// first everyday account. Only accounts the member sees are considered.
async fn expense(
    db: &PgPool,
    v: &Viewer,
    kind: &str,
    x: &Extraction,
    currency: &str,
    created: chrono::DateTime<Utc>,
) -> Result<Option<ExpenseEntry>> {
    if kind != "receipt" || x.money.amount <= 0.0 {
        return Ok(None);
    }
    let currency = currency_or(&x.money.currency, currency);
    let amount = money::from_major(x.money.amount, &currency);
    let booked_on = x.date().unwrap_or_else(|| created.date_naive());
    let household_id = v.household_id;
    let matched: Option<(Uuid, NaiveDate, i64, String, String, String)> = sqlx::query_as(&format!(
        "SELECT t.id, t.booked_on, t.amount_minor, t.currency,
                coalesce(nullif(t.payee, ''), t.description), a.name
         FROM transactions t JOIN accounts a ON a.id = t.account_id
         WHERE t.household_id = $1 AND t.document_id IS NULL AND t.amount_minor = $2
           AND t.currency = $3 AND t.booked_on BETWEEN $4 - $5::int AND $4 + $5::int
           AND t.{}
         ORDER BY abs(t.booked_on - $4), t.booked_on
         LIMIT 1",
        accounts::visible_accounts(6)
    ))
    .bind(household_id)
    .bind(-amount)
    .bind(&currency)
    .bind(booked_on)
    .bind(MATCH_DAYS as i32)
    .bind(v.bind())
    .fetch_optional(db)
    .await?;
    let account_id: Option<Uuid> = sqlx::query_scalar(&format!(
        "SELECT id FROM accounts WHERE household_id = $1 AND currency = $2 AND {}
         ORDER BY (kind IN ('checking', 'credit_card', 'cash')) DESC, created_at LIMIT 1",
        Viewer::sql("space_id", 3)
    ))
    .bind(household_id)
    .bind(&currency)
    .bind(v.bind())
    .fetch_optional(db)
    .await?;
    let category_id: Option<Uuid> = if x.category.is_empty() {
        None
    } else {
        accounts::ensure_categories(db, household_id).await?;
        sqlx::query_scalar(
            "SELECT id FROM categories
             WHERE household_id = $1 AND kind = 'expense' AND lower(name) = lower($2)",
        )
        .bind(household_id)
        .bind(&x.category)
        .fetch_optional(db)
        .await?
    };
    let payee = [&x.money.payee, &x.issuer]
        .into_iter()
        .map(|p| p.trim())
        .find(|p| !p.is_empty())
        .unwrap_or_default()
        .to_string();
    Ok(Some(ExpenseEntry {
        key: String::new(),
        transaction_id: matched.as_ref().map(|m| m.0),
        account_id,
        amount_minor: amount,
        currency,
        booked_on,
        payee,
        category_id,
        matched: matched.map(|(id, booked_on, amount_minor, currency, payee, account)| {
            MatchedTransaction {
                id,
                booked_on,
                amount_minor,
                currency,
                payee,
                account,
            }
        }),
    }))
}

/// A contract or policy paid at a known interval.
fn subscription(
    kind: &str,
    r: &Recurring,
    x: &Extraction,
    currency: &str,
) -> Option<SubscriptionEntry> {
    let interval = r.interval.trim();
    if !["contract", "insurance", "other"].contains(&kind)
        || r.amount <= 0.0
        || !["week", "month", "quarter", "year"].contains(&interval)
    {
        return None;
    }
    let name = [&r.name, &x.issuer, &x.title]
        .into_iter()
        .map(|n| n.trim())
        .find(|n| !n.is_empty())?
        .chars()
        .take(120)
        .collect();
    let currency = currency_or(&r.currency, currency);
    Some(SubscriptionEntry {
        key: String::new(),
        name,
        amount_minor: money::from_major(r.amount, &currency),
        currency,
        interval: interval.to_string(),
        anchor_date: date(&r.start_date),
        notice_days: (r.notice_days > 0).then(|| r.notice_days.min(3650) as i32),
        ends_on: date(&r.end_date),
    })
}

/// An appointment with a date.
fn event(a: &Appointment, x: &Extraction) -> Option<EventEntry> {
    let date = date(&a.date)?;
    let title = [&a.title, &x.title]
        .into_iter()
        .map(|t| t.trim())
        .find(|t| !t.is_empty())?
        .chars()
        .take(200)
        .collect();
    Some(EventEntry {
        key: String::new(),
        title,
        date,
        time: parse_time(&a.time).map(|t| t.format("%H:%M").to_string()),
        location: a.location.trim().chars().take(200).collect(),
        tz: None,
    })
}

fn parse_time(s: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(s.trim(), "%H:%M").ok()
}

/// Create an entry from a document (a member's request, or the household's automatic entries).
/// The app must be on.
pub async fn create(db: &PgPool, v: &Viewer, document_id: Uuid, entry: Entry) -> Result<Link> {
    let household_id = v.household_id;
    let doc = super::get_document(db, v, document_id).await?;
    let target = entry.target();
    let key = checked_key(entry.key(), target)?.map(str::to_string);
    if !apps::enabled(db, household_id)
        .await?
        .contains(target.app())
    {
        return Err(Error::Conflict(format!(
            "the {} app is turned off",
            target.app().as_str()
        )));
    }
    // Entries are made in the name of the member who asked, else of who added the document.
    let creator: Option<Uuid> = match v.user_id {
        Some(u) => Some(u),
        None => {
            sqlx::query_scalar("SELECT created_by FROM documents WHERE id = $1")
                .bind(document_id)
                .fetch_one(db)
                .await?
        }
    };
    let today = Utc::now().date_naive();
    let id = match entry {
        Entry::Bill(b) => {
            let user = creator.ok_or_else(|| Error::validation("no member to create the bill"))?;
            // The bill goes where the document is, in the name of its member.
            let as_member = Viewer::member(db, household_id, Some(user)).await?;
            invoices::create(
                db,
                &as_member,
                invoices::NewInvoice {
                    payee: b.payee,
                    amount_minor: b.amount_minor,
                    currency: Some(b.currency),
                    issue_date: b.issue_date,
                    due_date: b.due_date,
                    reference: b.reference,
                    iban: b.iban,
                    notes: String::new(),
                    document_id: Some(document_id),
                    space: Some(crate::spaces::Space::Id(doc.space_id)),
                },
            )
            .await?
            .id
        }
        Entry::Expense(e) => match e.transaction_id {
            Some(t) => {
                let row: Option<(Option<Uuid>,)> = sqlx::query_as(&format!(
                    "SELECT document_id FROM transactions
                     WHERE id = $2 AND household_id = $1 AND {}",
                    accounts::visible_accounts(3)
                ))
                .bind(household_id)
                .bind(t)
                .bind(v.bind())
                .fetch_optional(db)
                .await?;
                match row {
                    None => return Err(Error::not_found("transaction")),
                    Some((Some(d),)) if d != document_id => {
                        return Err(Error::Conflict(
                            "that transaction already has a receipt".into(),
                        ));
                    }
                    Some(_) => link(db, Target::Expense, t, document_id).await?,
                }
                t
            }
            None => {
                if e.amount_minor <= 0 {
                    return Err(Error::validation("an expense is a positive amount"));
                }
                let account = e
                    .account_id
                    .ok_or_else(|| Error::validation("an expense needs an account"))?;
                let t = accounts::create_transaction(
                    db,
                    v,
                    accounts::NewTransaction {
                        account_id: account,
                        booked_on: e.booked_on,
                        amount_minor: -e.amount_minor,
                        description: e.payee.clone(),
                        payee: Some(e.payee).filter(|p| !p.trim().is_empty()),
                        category_id: e.category_id,
                        notes: String::new(),
                    },
                )
                .await?;
                link(db, Target::Expense, t.id, document_id).await?;
                t.id
            }
        },
        Entry::Subscription(s) => {
            let user =
                creator.ok_or_else(|| Error::validation("no member to create the subscription"))?;
            let as_member = Viewer::member(db, household_id, Some(user)).await?;
            let sub = subscriptions::create(
                db,
                &as_member,
                subscriptions::NewSubscription {
                    name: s.name,
                    amount_minor: s.amount_minor,
                    currency: Some(s.currency),
                    interval: Some(s.interval),
                    anchor_date: s.anchor_date,
                    notice_days: s.notice_days,
                    ends_on: s.ends_on,
                    space: Some(crate::spaces::Space::Id(doc.space_id)),
                    ..Default::default()
                },
                today,
            )
            .await?;
            link(db, Target::Subscription, sub.id, document_id).await?;
            sub.id
        }
        Entry::Event(e) => {
            let tz_name = e.tz.clone().unwrap_or_else(|| "UTC".into());
            let tz: chrono_tz::Tz = tz_name
                .parse()
                .map_err(|_| Error::validation(format!("unknown time zone {tz_name}")))?;
            let (all_day, start) = match e.time.as_deref().map(parse_time) {
                Some(None) => return Err(Error::validation("time is HH:MM")),
                Some(Some(t)) => (false, e.date.and_time(t)),
                None => (true, e.date.and_time(NaiveTime::MIN)),
            };
            let starts_at = tz
                .from_local_datetime(&start)
                .earliest()
                .ok_or_else(|| Error::validation("that time doesn't exist there"))?
                .with_timezone(&Utc);
            let ev = calendar::create(
                db,
                v,
                calendar::NewEvent {
                    title: e.title,
                    starts_at,
                    ends_at: (!all_day).then(|| starts_at + Duration::hours(1)),
                    all_day,
                    tz: Some(tz_name),
                    location: e.location,
                    notes: String::new(),
                    rrule: None,
                    // The event goes where the document is, like its bill.
                    space: Some(crate::spaces::Space::Id(doc.space_id)),
                    ..Default::default()
                },
            )
            .await?;
            link(db, Target::Event, ev.id, document_id).await?;
            ev.id
        }
    };
    if let Some(key) = &key {
        settle(db, document_id, key).await?;
    }
    answered(db, v, document_id).await?;
    let apps = apps::enabled(db, household_id).await?;
    links(db, v, document_id, apps)
        .await?
        .into_iter()
        .find(|l| l.target == target && l.id == id)
        .ok_or_else(|| Error::not_found("entry"))
}

async fn link(db: &PgPool, target: Target, id: Uuid, document_id: Uuid) -> Result<()> {
    sqlx::query(&format!(
        "UPDATE {} SET document_id = $2 WHERE id = $1",
        target.table()
    ))
    .bind(id)
    .bind(document_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Don't suggest this entry (`key`, e.g. `event:1`) again, or without a key, this whole kind of
/// entry.
pub async fn dismiss(
    db: &PgPool,
    v: &Viewer,
    document_id: Uuid,
    target: Target,
    key: Option<&str>,
) -> Result<()> {
    super::get_document(db, v, document_id).await?;
    let key = checked_key(key.unwrap_or_default(), target)?.unwrap_or(target.as_str());
    settle(db, document_id, key).await?;
    answered(db, v, document_id).await
}

/// How long after it was added a document's reading still brings its suggestions to the Inbox: an
/// old document read again (another model) doesn't.
const TOLD_DAYS: i32 = 7;
/// The most documents whose suggestions wait in the Inbox.
const MAX_WAITING: i64 = 30;

/// Once a document is read: what it could still give waits in the Inbox of who added it.
pub async fn tell(db: &PgPool, household_id: Uuid, document_id: Uuid) -> Result<()> {
    let found = list(db, &Viewer::system(household_id), document_id).await?;
    if found.suggestions.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "UPDATE documents SET suggested_at = now()
         WHERE id = $1 AND household_id = $2 AND suggested_at IS NULL
           AND created_at > now() - make_interval(days => $3)",
    )
    .bind(document_id)
    .bind(household_id)
    .bind(TOLD_DAYS)
    .execute(db)
    .await?;
    Ok(())
}

/// Nothing left to answer: the document leaves the Inbox.
async fn answered(db: &PgPool, v: &Viewer, document_id: Uuid) -> Result<()> {
    if list(db, v, document_id).await?.suggestions.is_empty() {
        sqlx::query("UPDATE documents SET suggested_at = NULL WHERE id = $1")
            .bind(document_id)
            .execute(db)
            .await?;
    }
    Ok(())
}

/// A suggestion of a document just read, waiting in the Inbox.
#[derive(Debug, Serialize, ToSchema)]
pub struct WaitingEntry {
    pub document_id: Uuid,
    pub document_title: String,
    pub entry: Entry,
    pub at: chrono::DateTime<Utc>,
}

/// What the documents this member added could still give, the latest first.
pub async fn waiting(db: &PgPool, v: &Viewer) -> Result<Vec<WaitingEntry>> {
    let rows: Vec<(Uuid, String, chrono::DateTime<Utc>)> = sqlx::query_as(&format!(
        "SELECT id, title, suggested_at FROM documents
         WHERE household_id = $1 AND created_by = $2 AND suggested_at IS NOT NULL AND {}
         ORDER BY suggested_at DESC LIMIT $4",
        Viewer::sql("space_id", 3)
    ))
    .bind(v.household_id)
    .bind(v.user_id)
    .bind(v.bind_list())
    .bind(MAX_WAITING)
    .fetch_all(db)
    .await?;
    let mut out = Vec::new();
    for (document_id, document_title, at) in rows {
        for entry in list(db, v, document_id).await?.suggestions {
            out.push(WaitingEntry {
                document_id,
                document_title: document_title.clone(),
                entry,
                at,
            });
        }
    }
    Ok(out)
}

/// The entry stays; it is no longer linked to the document.
pub async fn unlink(
    db: &PgPool,
    v: &Viewer,
    document_id: Uuid,
    target: Target,
    id: Uuid,
) -> Result<()> {
    super::get_document(db, v, document_id).await?;
    let done = sqlx::query(&format!(
        "UPDATE {} SET document_id = NULL
         WHERE id = $1 AND household_id = $2 AND document_id = $3",
        target.table()
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(document_id)
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Error::not_found("entry"));
    }
    Ok(())
}

/// The document an entry comes from, if the viewer sees it.
pub async fn source(db: &PgPool, v: &Viewer, target: Target, id: Uuid) -> Result<super::Document> {
    let doc: Option<Uuid> = sqlx::query_scalar(&format!(
        "SELECT document_id FROM {} WHERE id = $1 AND household_id = $2",
        target.table()
    ))
    .bind(id)
    .bind(v.household_id)
    .fetch_optional(db)
    .await?
    .flatten();
    super::get_document(db, v, doc.ok_or_else(|| Error::not_found("document"))?).await
}

/// Whether the household lets this suggestion be created on its own.
fn automatic(entry: &Entry, auto: AutoEntries, confidence: f32) -> bool {
    let sure = auto == AutoEntries::Confident && confidence >= CONFIDENT;
    match entry {
        Entry::Bill(b) => auto != AutoEntries::Off && (b.exact || sure),
        // Only a receipt that matches a bank transaction: never a guessed account.
        Entry::Expense(e) => sure && e.transaction_id.is_some(),
        Entry::Subscription(_) => sure,
        // A letter's time has no time zone.
        Entry::Event(_) => false,
    }
}

/// Create the entries the household lets documents create on their own, once it is read.
/// Returns what was created.
pub async fn auto(db: &PgPool, household_id: Uuid, document_id: Uuid) -> Result<Vec<Link>> {
    let s = settings::get(db, household_id).await?.entries;
    if s.auto == AutoEntries::Off {
        return Ok(Vec::new());
    }
    let confidence: Option<f32> = sqlx::query_scalar(
        "SELECT (reading->>'confidence')::real FROM documents WHERE id = $1 AND household_id = $2",
    )
    .bind(document_id)
    .bind(household_id)
    .fetch_one(db)
    .await?;
    let system = Viewer::system(household_id);
    let mut made = Vec::new();
    for entry in list(db, &system, document_id).await?.suggestions {
        if !automatic(&entry, s.auto, confidence.unwrap_or(0.0)) {
            continue;
        }
        let target = entry.target();
        match create(db, &system, document_id, entry).await {
            Ok(l) => made.push(l),
            // A suggestion the app refuses stays a suggestion.
            Err(e) => tracing::warn!(%document_id, "automatic {} entry: {e}", target.as_str()),
        }
    }
    Ok(made)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::{Appointment, Money, Recurring};

    fn x() -> Extraction {
        Extraction {
            title: "Swisscom – décembre".into(),
            issuer: "Swisscom".into(),
            date: "2026-12-01".into(),
            confidence: 0.95,
            ..Default::default()
        }
    }

    #[test]
    fn bills_need_an_amount_and_a_payee() {
        let mut e = x();
        assert!(bill("invoice", &e, "CHF").is_none());
        e.money = Money {
            amount: 84.5,
            due_date: "2026-12-31".into(),
            ..Default::default()
        };
        let b = bill("invoice", &e, "CHF").unwrap();
        assert_eq!((b.payee.as_str(), b.amount_minor), ("Swisscom", 8450));
        assert_eq!(b.currency, "CHF");
        assert_eq!(b.due_date, NaiveDate::from_ymd_opt(2026, 12, 31));
        assert!(bill("contract", &e, "CHF").is_none());
    }

    #[test]
    fn subscriptions_need_an_interval() {
        let mut e = x();
        e.recurring = Recurring {
            amount: 59.9,
            interval: "month".into(),
            notice_days: 60,
            ..Default::default()
        };
        let s = subscription("contract", &e.recurring, &e, "CHF").unwrap();
        assert_eq!((s.name.as_str(), s.amount_minor), ("Swisscom", 5990));
        assert_eq!(s.notice_days, Some(60));
        e.recurring.interval = String::new();
        assert!(subscription("contract", &e.recurring, &e, "CHF").is_none());
        e.recurring.interval = "month".into();
        assert!(subscription("receipt", &e.recurring, &e, "CHF").is_none());
    }

    #[test]
    fn events_need_a_date() {
        let mut e = x();
        assert!(event(&e.appointment, &e).is_none());
        e.appointment = Appointment {
            title: "Dentist".into(),
            date: "2027-01-12".into(),
            time: "14:30".into(),
            location: "Rue du Marché 4".into(),
        };
        let ev = event(&e.appointment, &e).unwrap();
        assert_eq!(ev.time.as_deref(), Some("14:30"));
        e.appointment.time = "afternoon".into();
        assert_eq!(event(&e.appointment, &e).unwrap().time, None);
    }

    #[test]
    fn what_is_created_on_its_own() {
        let b = |exact| {
            Entry::Bill(BillEntry {
                key: String::new(),
                payee: "x".into(),
                amount_minor: 1,
                currency: "CHF".into(),
                issue_date: None,
                due_date: None,
                reference: String::new(),
                iban: String::new(),
                exact,
            })
        };
        assert!(automatic(&b(true), AutoEntries::Exact, 0.0));
        assert!(!automatic(&b(false), AutoEntries::Exact, 1.0));
        assert!(automatic(&b(false), AutoEntries::Confident, 0.95));
        assert!(!automatic(&b(true), AutoEntries::Off, 1.0));
        let ev = Entry::Event(EventEntry {
            key: String::new(),
            title: "x".into(),
            date: NaiveDate::from_ymd_opt(2027, 1, 1).unwrap(),
            time: None,
            location: String::new(),
            tz: None,
        });
        assert!(!automatic(&ev, AutoEntries::Confident, 1.0));
    }

    #[test]
    fn readings_old_and_new_give_their_payments_and_appointments() {
        let mut e = x();
        // An older reading: one of each.
        e.recurring.name = "Ménage".into();
        assert_eq!(e.payments().len(), 1);
        assert_eq!(e.appointments().len(), 1);
        // A newer one: its lists.
        e.recurrings = vec![
            Recurring {
                name: "Ménage".into(),
                ..Default::default()
            },
            Recurring {
                name: "RC".into(),
                ..Default::default()
            },
        ];
        let names: Vec<&str> = e.payments().iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["Ménage", "RC"]);
    }

    #[test]
    fn keys_name_a_kind_of_entry() {
        assert_eq!(key_target("event:1"), Some(Target::Event));
        assert_eq!(key_target("subscription:0"), Some(Target::Subscription));
        assert_eq!(key_target("event"), None);
        assert_eq!(key_target("event:x"), None);
        assert_eq!(key_target("nope:1"), None);
        assert!(checked_key("event:1", Target::Bill).is_err());
        assert_eq!(checked_key(" ", Target::Bill).unwrap(), None);
    }
}
