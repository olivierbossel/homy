//! The Homy assistant: a tool registry over household data, the chat loop and conversations.
//!
//! The same tools serve the in-app chat and the MCP endpoint.

use crate::ai::{self, AiDefaults};
use crate::error::{Error, Result};
use crate::ics::local_to_utc;
use crate::{
    accounts, budget, calendar, contacts, documents, inbox, invoices, money, new_id, shopping,
    subscriptions,
};
use chrono::{DateTime, Datelike, Days, NaiveDate, NaiveTime, Utc};
use chrono_tz::Tz;
pub use homy_ai::ToolCall;
use homy_ai::{ChatMessage, ChatRequest, ToolResult, ToolSpec};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, PgPool};
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

/// Model turns per user message.
const MAX_TURNS: usize = 8;
/// Characters of a tool result sent to the model.
const MAX_RESULT_CHARS: usize = 12_000;

pub const SYSTEM_PROMPT: &str = "You are Homy, the assistant of a family's self-hosted household \
platform. You help the members with their bills, subscriptions, budget, bank transactions, \
documents, calendar, contacts and shopping lists, using the tools provided.

How to work:
- Use the tools to look things up instead of guessing. Never invent amounts, dates or names.
- Each user message starts with the member's current date and time zone in brackets; use it for \
\"today\", \"this month\" and relative dates. Pass dates to tools as YYYY-MM-DD.
- When the member asks you to add or change something (a bill, an event, shopping items), do it \
with the matching tool, then confirm in one short sentence what you did.
- If a request is ambiguous in a way that matters (which bill, which list), ask one short question.
- You cannot delete anything; say so and point to the app when asked.

How to answer:
- Reply in the language of the member's last message (usually French or English).
- Be calm, warm and brief: a sentence or two, or a short list. No headings, no tables.
- Write amounts with their currency (CHF 84.50) and dates in a natural way (Friday 25 December).
- Mention what needs action first (overdue bills, deadlines).";

// ---------------------------------------------------------------- context

/// Who is asking, and when.
pub struct ToolCtx<'a> {
    pub db: &'a PgPool,
    pub ai: &'a AiDefaults,
    pub household_id: Uuid,
    pub user_id: Uuid,
    pub tz: Tz,
}

impl ToolCtx<'_> {
    pub fn today(&self) -> NaiveDate {
        Utc::now().with_timezone(&self.tz).date_naive()
    }
}

// ---------------------------------------------------------------- registry

fn spec(name: &str, description: &str, input_schema: Value) -> ToolSpec {
    ToolSpec {
        name: name.into(),
        description: description.into(),
        input_schema,
    }
}

fn obj(props: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": props, "required": required })
}

/// Every tool the assistant (and MCP clients) can call.
pub fn tools() -> Vec<ToolSpec> {
    let date = json!({"type": "string", "description": "YYYY-MM-DD"});
    vec![
        spec(
            "overview",
            "What needs the household's attention now: open, overdue and soon-due bills, \
             subscription renewals and cancellation deadlines, the next 7 days of the calendar, \
             inbox items to review, items on the shopping lists, and this month's budget.",
            obj(json!({}), &[]),
        ),
        spec(
            "list_bills",
            "List bills (invoices). Open bills come by due date; paid ones most recent first.",
            obj(
                json!({
                    "status": {"type": "string", "enum": ["open", "paid", "all"], "description": "Default open"},
                    "query": {"type": "string", "description": "Search payee, reference and notes"},
                    "limit": {"type": "integer", "minimum": 1, "maximum": 50}
                }),
                &[],
            ),
        ),
        spec(
            "add_bill",
            "Record a bill to pay.",
            obj(
                json!({
                    "payee": {"type": "string"},
                    "amount": {"type": "number", "description": "In major units, e.g. 84.50"},
                    "currency": {"type": "string", "description": "ISO code; defaults to the household currency"},
                    "due_date": date,
                    "reference": {"type": "string"},
                    "notes": {"type": "string"}
                }),
                &["payee", "amount"],
            ),
        ),
        spec(
            "mark_bill_paid",
            "Mark a bill as paid. Get its id from list_bills first.",
            obj(json!({"id": {"type": "string"}, "paid_on": date}), &["id"]),
        ),
        spec(
            "list_subscriptions",
            "Recurring charges (active and paused) with their next renewal, cancellation \
             deadline and monthly cost, plus the monthly and yearly totals.",
            obj(json!({}), &[]),
        ),
        spec(
            "budget",
            "Monthly budget: planned and spent per category, income, and days elapsed.",
            obj(
                json!({"month": {"type": "string", "description": "YYYY-MM; default this month"}}),
                &[],
            ),
        ),
        spec(
            "search_transactions",
            "Search bank transactions by payee or description and date range. Negative amounts \
             are spending.",
            obj(
                json!({
                    "query": {"type": "string"},
                    "from": date,
                    "to": date,
                    "limit": {"type": "integer", "minimum": 1, "maximum": 100}
                }),
                &[],
            ),
        ),
        spec(
            "search_documents",
            "Search the household's documents (contracts, letters, receipts, manuals) by words or meaning.",
            obj(
                json!({"query": {"type": "string"}, "limit": {"type": "integer", "minimum": 1, "maximum": 20}}),
                &["query"],
            ),
        ),
        spec(
            "calendar",
            "Events, bills due, subscription renewals and birthdays between two days (at most 62 days).",
            obj(json!({"from": date, "to": date}), &["from", "to"]),
        ),
        spec(
            "add_event",
            "Add an event to the household calendar. Without start_time it is an all-day event.",
            obj(
                json!({
                    "title": {"type": "string"},
                    "date": date,
                    "start_time": {"type": "string", "description": "HH:MM, local time"},
                    "end_time": {"type": "string", "description": "HH:MM; default one hour after the start"},
                    "end_date": {"type": "string", "description": "YYYY-MM-DD, for events over several days"},
                    "location": {"type": "string"},
                    "notes": {"type": "string"},
                    "repeat": {"type": "string", "enum": ["none", "daily", "weekly", "monthly", "yearly"]}
                }),
                &["title", "date"],
            ),
        ),
        spec(
            "search_contacts",
            "Find people and organisations in the address book (name, email, phone, tag).",
            obj(json!({"query": {"type": "string"}}), &["query"]),
        ),
        spec(
            "contact_details",
            "A contact's details with the bills, subscriptions, documents and upcoming events that mention it.",
            obj(json!({"id": {"type": "string"}}), &["id"]),
        ),
        spec(
            "shopping_list",
            "The items still to buy on a shopping list, by aisle, and the names of the other lists.",
            obj(
                json!({"list": {"type": "string", "description": "List name; default the first list"}}),
                &[],
            ),
        ),
        spec(
            "add_shopping_items",
            "Add items to a shopping list from free text, e.g. \"milk, 2 kg apples, eggs x6\". \
             Items already on the list are skipped.",
            obj(
                json!({"text": {"type": "string"}, "list": {"type": "string", "description": "List name; default the first list"}}),
                &["text"],
            ),
        ),
    ]
}

// ---------------------------------------------------------------- tool implementations

fn amount(minor: i64, currency: &str) -> String {
    money::format_plain(minor, currency)
}

fn parse<T: for<'de> Deserialize<'de>>(input: Value) -> Result<T> {
    serde_json::from_value(if input.is_null() { json!({}) } else { input })
        .map_err(|e| Error::validation(format!("invalid input: {e}")))
}

fn parse_id(s: &str) -> Result<Uuid> {
    Uuid::parse_str(s.trim()).map_err(|_| Error::validation("invalid id"))
}

async fn household_currency(db: &PgPool, household_id: Uuid) -> Result<String> {
    let (c,): (String,) = sqlx::query_as("SELECT currency FROM households WHERE id = $1")
        .bind(household_id)
        .fetch_one(db)
        .await?;
    Ok(c)
}

fn bill_json(i: &invoices::Invoice) -> Value {
    json!({
        "id": i.id,
        "payee": i.payee,
        "amount": amount(i.amount_minor, &i.currency),
        "due_date": i.due_date,
        "status": i.status,
        "paid_on": i.paid_on,
        "reference": i.reference,
    })
}

fn sub_json(s: &subscriptions::Subscription) -> Value {
    json!({
        "id": s.id,
        "name": s.name,
        "amount": amount(s.amount_minor, &s.currency),
        "every": format!("{} {}", s.interval_count, s.interval),
        "status": s.status,
        "next_renewal": s.next_renewal,
        "cancel_by": s.cancel_by,
        "monthly": amount(s.monthly_minor, &s.currency),
    })
}

fn occurrence_json(o: &calendar::Occurrence, tz: Tz) -> Value {
    let time = (!o.all_day).then(|| {
        format!(
            "{}–{}",
            o.starts_at.with_timezone(&tz).format("%H:%M"),
            o.ends_at.with_timezone(&tz).format("%H:%M")
        )
    });
    let mut v = json!({
        "kind": o.kind,
        "title": o.title,
        "date": o.date,
        "time": time.unwrap_or_else(|| "all day".into()),
    });
    if o.end_date != o.date {
        v["end_date"] = json!(o.end_date);
    }
    if !o.location.is_empty() {
        v["location"] = json!(o.location);
    }
    if let (Some(a), Some(c)) = (o.amount_minor, &o.currency) {
        v["amount"] = json!(amount(a, c));
    }
    if let Some(age) = o.age {
        v["age"] = json!(age);
    }
    if o.recurring && o.kind == "event" {
        v["recurring"] = json!(true);
    }
    v
}

async fn pick_list(
    ctx: &ToolCtx<'_>,
    name: Option<&str>,
) -> Result<(shopping::ShoppingList, Vec<shopping::ShoppingList>)> {
    let lists = shopping::lists(ctx.db, ctx.household_id, "Groceries").await?;
    let wanted = name
        .map(|n| n.trim().to_lowercase())
        .filter(|n| !n.is_empty());
    let chosen = match &wanted {
        Some(w) => lists
            .iter()
            .find(|l| l.name.to_lowercase() == *w)
            .or_else(|| {
                lists
                    .iter()
                    .find(|l| l.name.to_lowercase().contains(w.as_str()))
            })
            .ok_or_else(|| {
                Error::validation(format!(
                    "no list named \"{w}\"; lists: {}",
                    lists
                        .iter()
                        .map(|l| l.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            })?,
        None => lists
            .first()
            .ok_or_else(|| Error::not_found("shopping list"))?,
    };
    Ok((chosen.clone(), lists))
}

async fn overview(ctx: &ToolCtx<'_>) -> Result<Value> {
    let today = ctx.today();
    let bills = invoices::summary(ctx.db, ctx.household_id, today).await?;
    let subs = subscriptions::summary(ctx.db, ctx.household_id, today).await?;
    let week = calendar::range(
        ctx.db,
        ctx.household_id,
        calendar::RangeQuery {
            from: today,
            to: today + Days::new(6),
            tz: Some(ctx.tz.name().into()),
        },
    )
    .await?;
    let inbox = inbox::list(
        ctx.db,
        ctx.household_id,
        inbox::InboxQuery {
            status: Some("open".into()),
            limit: Some(1),
        },
    )
    .await?;
    let shopping = shopping::open_count(ctx.db, ctx.household_id).await?;
    let month = budget::month(ctx.db, ctx.household_id, budget::month_start(today), today).await?;
    Ok(json!({
        "today": today,
        "bills": {
            "open_count": bills.open_count,
            "overdue_count": bills.overdue,
            "due_within_7_days": bills.due_soon,
            "open_total": bills.open_total.iter().map(|(c, v)| amount(*v, c)).collect::<Vec<_>>(),
            "next": bills.next.iter().take(5).map(bill_json).collect::<Vec<_>>(),
        },
        "subscriptions": {
            "monthly_total": subs.monthly_total.iter().map(|(c, v)| amount(*v, c)).collect::<Vec<_>>(),
            "renewals_next_30_days": subs.renewals.iter().map(|s| json!({"name": s.name, "on": s.next_renewal, "amount": amount(s.amount_minor, &s.currency)})).collect::<Vec<_>>(),
            "cancellation_deadlines": subs.deadlines.iter().map(|s| json!({"name": s.name, "cancel_by": s.cancel_by})).collect::<Vec<_>>(),
        },
        "next_7_days": week.iter().map(|o| occurrence_json(o, ctx.tz)).collect::<Vec<_>>(),
        "inbox_to_review": inbox.counts.review + inbox.counts.failed,
        "shopping_items_to_buy": shopping,
        "budget_this_month": {
            "planned": amount(month.planned_minor, &month.currency),
            "spent": amount(month.spent_minor, &month.currency),
            "income": amount(month.income_minor, &month.currency),
            "days_elapsed": month.days_elapsed,
            "days_in_month": month.days_in_month,
        },
    }))
}

#[derive(Deserialize)]
struct ListBills {
    status: Option<String>,
    query: Option<String>,
    limit: Option<i64>,
}

#[derive(Deserialize)]
struct AddBill {
    payee: String,
    amount: f64,
    currency: Option<String>,
    due_date: Option<NaiveDate>,
    #[serde(default)]
    reference: String,
    #[serde(default)]
    notes: String,
}

#[derive(Deserialize)]
struct IdInput {
    id: String,
    paid_on: Option<NaiveDate>,
}

#[derive(Deserialize)]
struct BudgetInput {
    month: Option<String>,
}

#[derive(Deserialize)]
struct TxInput {
    query: Option<String>,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    limit: Option<i64>,
}

#[derive(Deserialize)]
struct QueryInput {
    query: String,
    limit: Option<i64>,
}

#[derive(Deserialize)]
struct RangeInput {
    from: NaiveDate,
    to: NaiveDate,
}

#[derive(Deserialize)]
struct EventInput {
    title: String,
    date: NaiveDate,
    start_time: Option<String>,
    end_time: Option<String>,
    end_date: Option<NaiveDate>,
    #[serde(default)]
    location: String,
    #[serde(default)]
    notes: String,
    repeat: Option<String>,
}

#[derive(Deserialize)]
struct ListInput {
    list: Option<String>,
    #[serde(default)]
    text: String,
}

fn parse_time(t: &str) -> Result<NaiveTime> {
    NaiveTime::parse_from_str(t.trim(), "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(t.trim(), "%H:%M:%S"))
        .map_err(|_| Error::validation("times must be HH:MM"))
}

/// Run one tool for the member in `ctx`. Returns the JSON result.
pub async fn call(ctx: &ToolCtx<'_>, name: &str, input: Value) -> Result<Value> {
    let today = ctx.today();
    match name {
        "overview" => overview(ctx).await,
        "list_bills" => {
            let i: ListBills = parse(input)?;
            let page = invoices::list(
                ctx.db,
                ctx.household_id,
                invoices::InvoiceQuery {
                    status: i.status,
                    q: i.query,
                    limit: Some(i.limit.unwrap_or(20).clamp(1, 50)),
                    offset: None,
                },
            )
            .await?;
            Ok(
                json!({"total": page.total, "bills": page.items.iter().map(bill_json).collect::<Vec<_>>()}),
            )
        }
        "add_bill" => {
            let i: AddBill = parse(input)?;
            let currency = match i.currency.filter(|c| !c.trim().is_empty()) {
                Some(c) => money::currency(&c)?,
                None => household_currency(ctx.db, ctx.household_id).await?,
            };
            let inv = invoices::create(
                ctx.db,
                ctx.household_id,
                ctx.user_id,
                invoices::NewInvoice {
                    payee: i.payee,
                    amount_minor: money::from_major(i.amount, &currency),
                    currency: Some(currency),
                    due_date: i.due_date,
                    reference: i.reference,
                    notes: i.notes,
                    ..Default::default()
                },
            )
            .await?;
            Ok(json!({"created": bill_json(&inv)}))
        }
        "mark_bill_paid" => {
            let i: IdInput = parse(input)?;
            let inv = invoices::pay(
                ctx.db,
                ctx.household_id,
                parse_id(&i.id)?,
                Some(i.paid_on.unwrap_or(today)),
            )
            .await?;
            Ok(json!({"paid": bill_json(&inv)}))
        }
        "list_subscriptions" => {
            let list = subscriptions::list(
                ctx.db,
                ctx.household_id,
                subscriptions::SubscriptionQuery {
                    status: Some("current".into()),
                    today: Some(today),
                },
            )
            .await?;
            let summary = subscriptions::summary(ctx.db, ctx.household_id, today).await?;
            Ok(json!({
                "monthly_total": summary.monthly_total.iter().map(|(c, v)| amount(*v, c)).collect::<Vec<_>>(),
                "yearly_total": summary.yearly_total.iter().map(|(c, v)| amount(*v, c)).collect::<Vec<_>>(),
                "subscriptions": list.iter().map(sub_json).collect::<Vec<_>>(),
            }))
        }
        "budget" => {
            let i: BudgetInput = parse(input)?;
            let month = match i.month.as_deref().map(str::trim).filter(|m| !m.is_empty()) {
                Some(m) => NaiveDate::parse_from_str(&format!("{m}-01"), "%Y-%m-%d")
                    .map_err(|_| Error::validation("month must be YYYY-MM"))?,
                None => budget::month_start(today),
            };
            let b = budget::month(ctx.db, ctx.household_id, month, today).await?;
            let names: HashMap<Uuid, String> = accounts::list_categories(ctx.db, ctx.household_id)
                .await?
                .into_iter()
                .map(|c| (c.id, c.name))
                .collect();
            let c = &b.currency;
            Ok(json!({
                "month": b.month.format("%Y-%m").to_string(),
                "planned": amount(b.planned_minor, c),
                "spent_in_budgeted_categories": amount(b.spent_planned_minor, c),
                "spent_total": amount(b.spent_minor, c),
                "uncategorized": amount(b.uncategorized_minor, c),
                "income": amount(b.income_minor, c),
                "days_elapsed": b.days_elapsed,
                "days_in_month": b.days_in_month,
                "categories": b.lines.iter().map(|l| json!({
                    "category": names.get(&l.category_id).cloned().unwrap_or_default(),
                    "planned": l.planned_minor.map(|p| amount(p, c)),
                    "spent": amount(l.spent_minor, c),
                })).collect::<Vec<_>>(),
            }))
        }
        "search_transactions" => {
            let i: TxInput = parse(input)?;
            let names: HashMap<Uuid, String> = accounts::list_categories(ctx.db, ctx.household_id)
                .await?
                .into_iter()
                .map(|c| (c.id, c.name))
                .collect();
            let page = accounts::list_transactions(
                ctx.db,
                ctx.household_id,
                accounts::TransactionQuery {
                    q: i.query,
                    from: i.from,
                    to: i.to,
                    limit: Some(i.limit.unwrap_or(30).clamp(1, 100)),
                    ..Default::default()
                },
            )
            .await?;
            let sum: HashMap<String, i64> = page.items.iter().fold(HashMap::new(), |mut m, t| {
                *m.entry(t.currency.clone()).or_default() += t.amount_minor;
                m
            });
            Ok(json!({
                "total_matching": page.total,
                "sum_of_listed": sum.iter().map(|(c, v)| amount(*v, c)).collect::<Vec<_>>(),
                "transactions": page.items.iter().map(|t| json!({
                    "date": t.booked_on,
                    "amount": amount(t.amount_minor, &t.currency),
                    "payee": t.payee,
                    "description": t.description,
                    "category": t.category_id.and_then(|c| names.get(&c).cloned()),
                })).collect::<Vec<_>>(),
            }))
        }
        "search_documents" => {
            let i: QueryInput = parse(input)?;
            let page = documents::list(
                ctx.db,
                ctx.household_id,
                documents::DocumentQuery {
                    q: Some(i.query),
                    limit: Some(i.limit.unwrap_or(8).clamp(1, 20)),
                    ..Default::default()
                },
                ctx.ai,
            )
            .await?;
            Ok(json!({"documents": page.items.iter().map(|d| json!({
                "id": d.id, "title": d.title, "kind": d.kind, "date": d.doc_date, "tags": d.tags,
            })).collect::<Vec<_>>()}))
        }
        "calendar" => {
            let i: RangeInput = parse(input)?;
            if i.to < i.from || (i.to - i.from).num_days() > 62 {
                return Err(Error::validation("the range must be 0 to 62 days"));
            }
            let items = calendar::range(
                ctx.db,
                ctx.household_id,
                calendar::RangeQuery {
                    from: i.from,
                    to: i.to,
                    tz: Some(ctx.tz.name().into()),
                },
            )
            .await?;
            Ok(
                json!({"items": items.iter().map(|o| occurrence_json(o, ctx.tz)).collect::<Vec<_>>()}),
            )
        }
        "add_event" => {
            let i: EventInput = parse(input)?;
            let start_time = i
                .start_time
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty());
            let (all_day, starts_at, ends_at) = match start_time {
                None => {
                    let last = i.end_date.unwrap_or(i.date).max(i.date);
                    let s = local_to_utc(i.date.and_time(NaiveTime::MIN), ctx.tz);
                    let e = local_to_utc((last + Days::new(1)).and_time(NaiveTime::MIN), ctx.tz);
                    (true, s, e)
                }
                Some(st) => {
                    let s = local_to_utc(i.date.and_time(parse_time(st)?), ctx.tz);
                    let e = match i
                        .end_time
                        .as_deref()
                        .map(str::trim)
                        .filter(|t| !t.is_empty())
                    {
                        Some(et) => local_to_utc(
                            i.end_date.unwrap_or(i.date).and_time(parse_time(et)?),
                            ctx.tz,
                        ),
                        None => s + chrono::Duration::hours(1),
                    };
                    (false, s, e)
                }
            };
            let rrule = match i.repeat.as_deref().unwrap_or("none") {
                "none" | "" => None,
                r @ ("daily" | "weekly" | "monthly" | "yearly") => {
                    Some(format!("FREQ={}", r.to_uppercase()))
                }
                _ => {
                    return Err(Error::validation(
                        "repeat must be none, daily, weekly, monthly or yearly",
                    ));
                }
            };
            let ev = calendar::create(
                ctx.db,
                ctx.household_id,
                Some(ctx.user_id),
                calendar::NewEvent {
                    title: i.title,
                    starts_at,
                    ends_at: Some(ends_at),
                    all_day,
                    tz: Some(ctx.tz.name().into()),
                    location: i.location,
                    notes: i.notes,
                    rrule,
                },
            )
            .await?;
            Ok(json!({"created": {
                "id": ev.id,
                "title": ev.title,
                "date": ev.starts_at.with_timezone(&ctx.tz).date_naive(),
                "time": (!ev.all_day).then(|| ev.starts_at.with_timezone(&ctx.tz).format("%H:%M").to_string()),
                "repeats": ev.rrule,
            }}))
        }
        "search_contacts" => {
            let i: QueryInput = parse(input)?;
            let list = contacts::list(
                ctx.db,
                ctx.household_id,
                contacts::ContactQuery {
                    q: Some(i.query),
                    favorite: None,
                },
            )
            .await?;
            Ok(json!({"contacts": list.iter().take(10).map(|c| json!({
                "id": c.id, "name": c.name, "kind": c.kind, "organization": c.organization,
                "emails": c.emails, "phones": c.phones,
                "birthday": c.birthday.map(|b| if b.year() == crate::vcard::NO_YEAR { b.format("--%m-%d").to_string() } else { b.to_string() }),
            })).collect::<Vec<_>>()}))
        }
        "contact_details" => {
            let i: IdInput = parse(input)?;
            let id = parse_id(&i.id)?;
            let c = contacts::get(ctx.db, ctx.household_id, id).await?;
            let a = contacts::activity(ctx.db, ctx.household_id, id, today).await?;
            Ok(json!({
                "contact": {
                    "name": c.name, "kind": c.kind, "organization": c.organization,
                    "emails": c.emails, "phones": c.phones, "address": c.address,
                    "birthday": c.birthday, "notes": c.notes, "tags": c.tags,
                },
                "paid_last_12_months": a.paid_last_year.iter().map(|(cur, v)| amount(*v, cur)).collect::<Vec<_>>(),
                "bills": a.invoices.iter().take(10).map(|b| json!({"payee": b.payee, "amount": amount(b.amount_minor, &b.currency), "due_date": b.due_date, "status": b.status})).collect::<Vec<_>>(),
                "subscriptions": a.subscriptions.iter().map(|s| json!({"name": s.name, "amount": amount(s.amount_minor, &s.currency), "status": s.status})).collect::<Vec<_>>(),
                "documents": a.documents.iter().take(10).map(|d| json!({"title": d.title, "date": d.doc_date})).collect::<Vec<_>>(),
                "upcoming_events": a.events.iter().take(10).map(|e| json!({"title": e.title, "starts_at": e.starts_at.with_timezone(&ctx.tz).format("%Y-%m-%d %H:%M").to_string()})).collect::<Vec<_>>(),
            }))
        }
        "shopping_list" => {
            let i: ListInput = parse(input)?;
            let (list, all) = pick_list(ctx, i.list.as_deref()).await?;
            let items = shopping::items(ctx.db, ctx.household_id, list.id).await?;
            Ok(json!({
                "list": list.name,
                "to_buy": items.iter().filter(|i| !i.checked).map(|i| json!({"name": i.name, "quantity": i.quantity, "aisle": i.aisle})).collect::<Vec<_>>(),
                "in_basket": items.iter().filter(|i| i.checked).count(),
                "other_lists": all.iter().filter(|l| l.id != list.id).map(|l| json!({"name": l.name, "to_buy": l.open_count})).collect::<Vec<_>>(),
            }))
        }
        "add_shopping_items" => {
            let i: ListInput = parse(input)?;
            let (list, _) = pick_list(ctx, i.list.as_deref()).await?;
            let r = shopping::add(
                ctx.db,
                ctx.household_id,
                Some(ctx.user_id),
                list.id,
                shopping::AddItems { text: i.text },
            )
            .await?;
            Ok(json!({
                "list": list.name,
                "added": r.added.iter().map(|i| if i.quantity.is_empty() { i.name.clone() } else { format!("{} ({})", i.name, i.quantity) }).collect::<Vec<_>>(),
                "already_on_list": r.skipped,
            }))
        }
        other => Err(Error::validation(format!("unknown tool: {other}"))),
    }
}

/// Run a tool call and turn the outcome into a result for the model.
pub async fn run(ctx: &ToolCtx<'_>, c: &ToolCall) -> ToolResult {
    let (content, is_error) = match call(ctx, &c.name, c.input.clone()).await {
        Ok(v) => {
            let mut s = v.to_string();
            if s.len() > MAX_RESULT_CHARS {
                let cut = s
                    .char_indices()
                    .take_while(|(i, _)| *i < MAX_RESULT_CHARS)
                    .count();
                s = s.chars().take(cut).collect::<String>() + "… (truncated)";
            }
            (s, false)
        }
        Err(Error::Internal(e)) => {
            tracing::error!(error = %e, tool = %c.name, "assistant tool failed");
            ("Error: internal error".into(), true)
        }
        Err(e) => (format!("Error: {e}"), true),
    };
    ToolResult {
        id: c.id.clone(),
        name: c.name.clone(),
        content,
        is_error,
    }
}

// ---------------------------------------------------------------- conversations

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct Conversation {
    pub id: Uuid,
    pub title: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ToolCallView {
    pub id: String,
    pub name: String,
    #[schema(value_type = Object)]
    pub input: Value,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ToolResultView {
    pub id: String,
    pub name: String,
    pub content: String,
    pub is_error: bool,
}

/// A message as shown in the app.
#[derive(Debug, Serialize, ToSchema)]
pub struct AssistantMessage {
    pub id: Uuid,
    /// `user`, `assistant` or `tool`.
    pub role: String,
    pub text: String,
    pub tool_calls: Vec<ToolCallView>,
    pub results: Vec<ToolResultView>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ConversationDetail {
    pub conversation: Conversation,
    pub messages: Vec<AssistantMessage>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SendMessage {
    /// Continue this conversation; omit to start a new one.
    pub conversation_id: Option<Uuid>,
    pub text: String,
    /// The member's IANA time zone (default UTC).
    pub tz: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SendResult {
    pub conversation_id: Uuid,
    /// The messages added by this exchange, starting with the member's.
    pub messages: Vec<AssistantMessage>,
}

/// `[2026-12-22 Tuesday, Europe/Zurich] ` — the date prefix of user messages.
fn date_prefix(now: DateTime<Tz>) -> String {
    format!(
        "[{} {}, {}] ",
        now.format("%Y-%m-%d"),
        now.format("%A"),
        now.timezone().name()
    )
}

fn strip_prefix(text: &str) -> &str {
    if text.starts_with('[')
        && let Some(i) = text.find("] ")
        && i < 60
    {
        return &text[i + 2..];
    }
    text
}

fn view(id: Uuid, created_at: DateTime<Utc>, m: &ChatMessage) -> AssistantMessage {
    let (role, text, calls, results) = match m {
        ChatMessage::User { text } => ("user", strip_prefix(text).to_string(), vec![], vec![]),
        ChatMessage::Assistant {
            text, tool_calls, ..
        } => (
            "assistant",
            text.clone(),
            tool_calls
                .iter()
                .map(|c| ToolCallView {
                    id: c.id.clone(),
                    name: c.name.clone(),
                    input: c.input.clone(),
                })
                .collect(),
            vec![],
        ),
        ChatMessage::Tool { results } => (
            "tool",
            String::new(),
            vec![],
            results
                .iter()
                .map(|r| ToolResultView {
                    id: r.id.clone(),
                    name: r.name.clone(),
                    content: r.content.clone(),
                    is_error: r.is_error,
                })
                .collect(),
        ),
    };
    AssistantMessage {
        id,
        role: role.into(),
        text,
        tool_calls: calls,
        results,
        created_at,
    }
}

async fn own_conversation(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
    id: Uuid,
) -> Result<Conversation> {
    sqlx::query_as::<_, Conversation>(
        "SELECT id, title, created_at, updated_at FROM assistant_conversations
         WHERE id = $1 AND household_id = $2 AND user_id = $3",
    )
    .bind(id)
    .bind(household_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("conversation"))
}

async fn load(
    db: &PgPool,
    conversation_id: Uuid,
) -> Result<Vec<(Uuid, DateTime<Utc>, ChatMessage)>> {
    let rows: Vec<(Uuid, DateTime<Utc>, Value)> = sqlx::query_as(
        "SELECT id, created_at, content FROM assistant_messages
         WHERE conversation_id = $1 ORDER BY seq",
    )
    .bind(conversation_id)
    .fetch_all(db)
    .await?;
    rows.into_iter()
        .map(|(id, at, v)| {
            serde_json::from_value(v)
                .map(|m| (id, at, m))
                .map_err(|e| Error::internal(format!("bad stored message: {e}")))
        })
        .collect()
}

async fn append(
    db: &PgPool,
    conversation_id: Uuid,
    seq: &mut i32,
    m: &ChatMessage,
) -> Result<AssistantMessage> {
    let id = new_id();
    let content = serde_json::to_value(m).map_err(|e| Error::internal(e.to_string()))?;
    let (at,): (DateTime<Utc>,) = sqlx::query_as(
        "INSERT INTO assistant_messages (id, conversation_id, seq, content) VALUES ($1, $2, $3, $4)
         RETURNING created_at",
    )
    .bind(id)
    .bind(conversation_id)
    .bind(*seq)
    .bind(content)
    .fetch_one(db)
    .await?;
    *seq += 1;
    Ok(view(id, at, m))
}

pub async fn conversations(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<Conversation>> {
    sqlx::query_as::<_, Conversation>(
        "SELECT id, title, created_at, updated_at FROM assistant_conversations
         WHERE household_id = $1 AND user_id = $2 ORDER BY updated_at DESC LIMIT 100",
    )
    .bind(household_id)
    .bind(user_id)
    .fetch_all(db)
    .await
    .map_err(Into::into)
}

pub async fn conversation(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
    id: Uuid,
) -> Result<ConversationDetail> {
    let conversation = own_conversation(db, household_id, user_id, id).await?;
    let messages = load(db, id)
        .await?
        .iter()
        .map(|(mid, at, m)| view(*mid, *at, m))
        .collect();
    Ok(ConversationDetail {
        conversation,
        messages,
    })
}

pub async fn delete_conversation(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
    id: Uuid,
) -> Result<()> {
    let r = sqlx::query(
        "DELETE FROM assistant_conversations WHERE id = $1 AND household_id = $2 AND user_id = $3",
    )
    .bind(id)
    .bind(household_id)
    .bind(user_id)
    .execute(db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(Error::not_found("conversation"));
    }
    Ok(())
}

/// Send a member's message and run the tool loop until the model answers.
pub async fn send(
    db: &PgPool,
    defaults: &AiDefaults,
    household_id: Uuid,
    user_id: Uuid,
    input: SendMessage,
) -> Result<SendResult> {
    let text = input.text.trim();
    if text.is_empty() {
        return Err(Error::validation("message is empty"));
    }
    if text.chars().count() > 8000 {
        return Err(Error::validation("message is too long"));
    }
    let tz = calendar::parse_tz(input.tz.as_deref().unwrap_or("UTC"))?;
    let provider = ai::provider_if_ready(db, household_id, defaults)
        .await?
        .ok_or_else(|| {
            Error::Conflict(
                "AI is not set up yet. Add an Anthropic API key or an Ollama server in Settings → AI."
                    .into(),
            )
        })?;

    let conversation_id = match input.conversation_id {
        Some(id) => own_conversation(db, household_id, user_id, id).await?.id,
        None => {
            let id = new_id();
            let title: String = text.chars().take(80).collect();
            sqlx::query(
                "INSERT INTO assistant_conversations (id, household_id, user_id, title)
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(id)
            .bind(household_id)
            .bind(user_id)
            .bind(title)
            .execute(db)
            .await?;
            id
        }
    };
    let mut history: Vec<ChatMessage> = load(db, conversation_id)
        .await?
        .into_iter()
        .map(|r| r.2)
        .collect();
    let mut seq = history.len() as i32;
    let mut added = Vec::new();

    let user = ChatMessage::User {
        text: format!("{}{text}", date_prefix(Utc::now().with_timezone(&tz))),
    };
    added.push(append(db, conversation_id, &mut seq, &user).await?);
    history.push(user);

    let ctx = ToolCtx {
        db,
        ai: defaults,
        household_id,
        user_id,
        tz,
    };
    let specs = tools();
    let mut finished = false;
    for _ in 0..MAX_TURNS {
        let reply = provider
            .chat(&ChatRequest {
                system: SYSTEM_PROMPT,
                messages: &history,
                tools: &specs,
            })
            .await;
        let reply = match reply {
            Ok(r) => r,
            Err(homy_ai::AiError::Refused(_)) => ChatMessage::Assistant {
                text: "I can't help with that request.".into(),
                tool_calls: vec![],
                raw: None,
            },
            Err(homy_ai::AiError::Truncated) => ChatMessage::Assistant {
                text:
                    "My answer got too long and was cut off. Could you ask for something narrower?"
                        .into(),
                tool_calls: vec![],
                raw: None,
            },
            Err(e) => {
                touch(db, conversation_id).await?;
                return Err(ai::ai_error(e));
            }
        };
        added.push(append(db, conversation_id, &mut seq, &reply).await?);
        let calls = match &reply {
            ChatMessage::Assistant { tool_calls, .. } => tool_calls.clone(),
            _ => vec![],
        };
        history.push(reply);
        if calls.is_empty() {
            finished = true;
            break;
        }
        let mut results = Vec::with_capacity(calls.len());
        for c in &calls {
            results.push(run(&ctx, c).await);
        }
        let tool = ChatMessage::Tool { results };
        added.push(append(db, conversation_id, &mut seq, &tool).await?);
        history.push(tool);
    }
    if !finished {
        let note = ChatMessage::Assistant {
            text: "I stopped after several steps. Tell me if you want me to continue.".into(),
            tool_calls: vec![],
            raw: None,
        };
        added.push(append(db, conversation_id, &mut seq, &note).await?);
    }
    touch(db, conversation_id).await?;
    Ok(SendResult {
        conversation_id,
        messages: added,
    })
}

async fn touch(db: &PgPool, conversation_id: Uuid) -> Result<()> {
    sqlx::query("UPDATE assistant_conversations SET updated_at = now() WHERE id = $1")
        .bind(conversation_id)
        .execute(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_names_are_unique_and_schemas_are_objects() {
        let t = tools();
        let mut names: Vec<_> = t.iter().map(|t| t.name.as_str()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), t.len());
        assert!(t.iter().all(|t| t.input_schema["type"] == "object"));
    }

    #[test]
    fn prefix_round_trip() {
        let now = Utc::now().with_timezone(&chrono_tz::Europe::Zurich);
        let p = format!("{}hello", date_prefix(now));
        assert!(p.contains("Europe/Zurich"));
        assert_eq!(strip_prefix(&p), "hello");
        assert_eq!(
            strip_prefix("[not a prefix but long text without the closing bracket"),
            "[not a prefix but long text without the closing bracket"
        );
    }
}
