//! Assistant tools of the Contacts app. Agents only see books with read or write access, and
//! only write to books with write access.

use super::books::{self, AddressBook, AgentAccess};
use crate::assistant::{
    ToolCtx, amount, new_item_space, new_item_space_schema, obj, parse, parse_id, spec,
};
use crate::contacts::{self, Contact, Labeled, NewContact, PostalAddress, UpdateContact};
use crate::error::{Error, Result};
use crate::vcard::NO_YEAR;
use chrono::{Datelike, NaiveDate};
use homy_ai::ToolSpec;
use serde::Deserialize;
use serde_json::{Value, json};

/// Tools that create or change data (left out for read-only members).
pub const WRITES: &[&str] = &["add_contact", "update_contact"];

fn contact_fields() -> Value {
    json!({
        "name": {"type": "string", "description": "Full name, or the organisation's name."},
        "given_name": {"type": "string"},
        "family_name": {"type": "string"},
        "kind": {"type": "string", "enum": ["person", "organization"]},
        "organization": {"type": "string"},
        "job_title": {"type": "string"},
        "emails": {"type": "array", "items": {"type": "string"}},
        "phones": {"type": "array", "items": {"type": "string"}},
        "address": {"type": "string", "description": "Postal address on one or several lines."},
        "birthday": {"type": "string", "description": "YYYY-MM-DD, or --MM-DD without a year."},
        "notes": {"type": "string"},
        "groups": {"type": "array", "items": {"type": "string"}},
    })
}

pub fn tools() -> Vec<ToolSpec> {
    let mut add = contact_fields();
    add["address_book"] = json!({"type": "string",
        "description": "Name or id of the address book; without it, the default one of `space`."});
    add["space"] = new_item_space_schema();
    let mut update = contact_fields();
    update["id"] = json!({"type": "string"});
    vec![
        spec(
            "address_books",
            "The address books the assistant may use, with their access (read or write).",
            obj(json!({}), &[]),
        ),
        spec(
            "search_contacts",
            "Find people and organisations in the address books (name, email, phone, group).",
            obj(json!({"query": {"type": "string"}}), &["query"]),
        ),
        spec(
            "contact_details",
            "A contact's details with the bills, subscriptions, documents and upcoming events \
             that mention it (for the apps that are on).",
            obj(json!({"id": {"type": "string"}}), &["id"]),
        ),
        spec(
            "add_contact",
            "Add a contact to an address book with write access.",
            obj(add, &[]),
        ),
        spec(
            "update_contact",
            "Change a contact in an address book with write access. Lists given replace the \
             current ones.",
            obj(update, &["id"]),
        ),
    ]
}

#[derive(Deserialize)]
struct QueryInput {
    query: String,
}

#[derive(Deserialize)]
struct IdInput {
    id: String,
}

#[derive(Deserialize, Default)]
struct Fields {
    name: Option<String>,
    given_name: Option<String>,
    family_name: Option<String>,
    kind: Option<String>,
    organization: Option<String>,
    job_title: Option<String>,
    emails: Option<Vec<String>>,
    phones: Option<Vec<String>>,
    address: Option<String>,
    birthday: Option<String>,
    notes: Option<String>,
    groups: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct AddInput {
    #[serde(flatten)]
    fields: Fields,
    address_book: Option<String>,
    space: Option<String>,
    /// What agents sent before `space`: kept, so nothing meant to be private is shared.
    #[serde(default)]
    private: bool,
}

#[derive(Deserialize)]
struct UpdateInput {
    id: String,
    #[serde(flatten)]
    fields: Fields,
}

fn labeled(v: Vec<String>) -> Vec<Labeled> {
    v.into_iter()
        .map(|value| Labeled {
            label: String::new(),
            value,
        })
        .collect()
}

fn address(a: String) -> Vec<PostalAddress> {
    if a.trim().is_empty() {
        return vec![];
    }
    vec![PostalAddress {
        street: a,
        ..Default::default()
    }]
}

fn birthday(b: &str) -> Result<NaiveDate> {
    crate::vcard::parse_birthday(b)
        .ok_or_else(|| Error::validation("birthday must be YYYY-MM-DD or --MM-DD"))
}

/// The books agents may see (access read or write).
async fn agent_books(ctx: &ToolCtx<'_>) -> Result<Vec<AddressBook>> {
    Ok(books::list(ctx.db, &ctx.viewer)
        .await?
        .into_iter()
        .filter(|b| b.access() != AgentAccess::None)
        .collect())
}

/// A book agents may write to, by name or id; else the default of the space.
async fn writable(
    ctx: &ToolCtx<'_>,
    name: Option<&str>,
    space: Option<&str>,
) -> Result<AddressBook> {
    let name = name.map(str::trim).filter(|n| !n.is_empty());
    // Its default book exists before the list is read.
    let default = match name {
        Some(_) => None,
        None => {
            let space = new_item_space(ctx, space).await?;
            Some(books::ensure_default(ctx.db, ctx.household_id, space).await?)
        }
    };
    let all = agent_books(ctx).await?;
    let book = match name {
        Some(n) => all
            .iter()
            .find(|b| b.id.to_string() == n)
            .or_else(|| all.iter().find(|b| b.name.eq_ignore_ascii_case(n)))
            .ok_or_else(|| {
                Error::validation(format!(
                    "no address book named {n} is open to the assistant"
                ))
            })?,
        None => all.iter().find(|b| Some(b.id) == default).ok_or_else(|| {
            Error::Forbidden(
                "the default address book is closed to the assistant; name a book".into(),
            )
        })?,
    };
    if book.access() != AgentAccess::Write || book.read_only {
        return Err(Error::Forbidden(format!(
            "the assistant can only read the address book {}",
            book.name
        )));
    }
    Ok(book.clone())
}

/// A contact agents may see.
async fn visible(ctx: &ToolCtx<'_>, id: &str) -> Result<(Contact, AddressBook)> {
    let id = parse_id(id)?;
    let c = contacts::get(ctx.db, &ctx.viewer, id).await?;
    let book = agent_books(ctx)
        .await?
        .into_iter()
        .find(|b| b.id == c.address_book_id)
        .ok_or_else(|| Error::not_found("contact"))?;
    Ok((c, book))
}

fn birthday_text(b: Option<NaiveDate>) -> Option<String> {
    b.map(|b| {
        if b.year() == NO_YEAR {
            b.format("--%m-%d").to_string()
        } else {
            b.to_string()
        }
    })
}

fn summary(c: &Contact, all: &[AddressBook]) -> Value {
    let book = all.iter().find(|b| b.id == c.address_book_id);
    json!({
        "id": c.id, "name": c.name, "kind": c.kind, "organization": c.organization,
        "job_title": c.job_title,
        "emails": c.emails.iter().map(|e| &e.value).collect::<Vec<_>>(),
        "phones": c.phones.iter().map(|p| if p.label.is_empty() { p.value.clone() } else { format!("{} ({})", p.value, p.label) }).collect::<Vec<_>>(),
        "birthday": birthday_text(c.birthday),
        "address_book": book.map(|b| b.name.clone()),
        "read_only": book.is_some_and(|b| b.access() != AgentAccess::Write || b.read_only),
    })
}

pub async fn call(ctx: &ToolCtx<'_>, name: &str, input: Value) -> Result<Value> {
    match name {
        "address_books" => {
            let all = agent_books(ctx).await?;
            Ok(json!({"address_books": all.iter().map(|b| json!({
                "id": b.id, "name": b.name, "access": b.agent_access,
                "space": ctx.viewer.word(b.space_id),
                "default": b.is_default, "contacts": b.count,
            })).collect::<Vec<_>>()}))
        }
        "search_contacts" => {
            let i: QueryInput = parse(input)?;
            let all = agent_books(ctx).await?;
            let list = contacts::list(
                ctx.db,
                &ctx.viewer,
                contacts::ContactQuery {
                    q: Some(i.query),
                    ..Default::default()
                },
            )
            .await?;
            Ok(json!({"contacts": list.iter()
                .filter(|c| all.iter().any(|b| b.id == c.address_book_id))
                .take(10)
                .map(|c| summary(c, &all))
                .collect::<Vec<_>>()}))
        }
        "contact_details" => {
            let i: IdInput = parse(input)?;
            let (c, book) = visible(ctx, &i.id).await?;
            let a = contacts::activity(ctx.db, &ctx.viewer, ctx.apps, c.id, ctx.today()).await?;
            Ok(json!({
                "contact": {
                    "id": c.id, "name": c.name, "kind": c.kind, "nickname": c.nickname,
                    "organization": c.organization, "department": c.department,
                    "job_title": c.job_title,
                    "emails": c.emails.0, "phones": c.phones.0, "addresses": c.addresses.0,
                    "websites": c.urls.0, "profiles": c.profiles.0, "related": c.related.0,
                    "dates": c.dates.0, "birthday": birthday_text(c.birthday),
                    "notes": c.notes, "groups": c.tags,
                    "household_member": c.user_id.is_some(),
                    "address_book": book.name,
                },
                "paid_last_12_months": a.paid_last_year.iter().map(|(cur, v)| amount(*v, cur)).collect::<Vec<_>>(),
                "bills": a.invoices.iter().take(10).map(|b| json!({"payee": b.payee, "amount": amount(b.amount_minor, &b.currency), "due_date": b.due_date, "status": b.status})).collect::<Vec<_>>(),
                "subscriptions": a.subscriptions.iter().map(|s| json!({"name": s.name, "amount": amount(s.amount_minor, &s.currency), "status": s.status})).collect::<Vec<_>>(),
                "documents": a.documents.iter().take(10).map(|d| json!({"title": d.title, "date": d.doc_date})).collect::<Vec<_>>(),
                "upcoming_events": a.events.iter().take(10).map(|e| json!({"title": e.title, "starts_at": e.starts_at.with_timezone(&ctx.tz).format("%Y-%m-%d %H:%M").to_string()})).collect::<Vec<_>>(),
            }))
        }
        "add_contact" => {
            let i: AddInput = parse(input)?;
            let book = writable(
                ctx,
                i.address_book.as_deref(),
                i.space.as_deref().or(i.private.then_some("mine")),
            )
            .await?;
            let f = i.fields;
            let c = contacts::create(
                ctx.db,
                &ctx.viewer,
                NewContact {
                    address_book_id: Some(book.id),
                    name: f.name.unwrap_or_default(),
                    kind: f.kind,
                    given_name: f.given_name.unwrap_or_default(),
                    family_name: f.family_name.unwrap_or_default(),
                    organization: f.organization.unwrap_or_default(),
                    job_title: f.job_title.unwrap_or_default(),
                    emails: labeled(f.emails.unwrap_or_default()),
                    phones: labeled(f.phones.unwrap_or_default()),
                    addresses: address(f.address.unwrap_or_default()),
                    birthday: f.birthday.as_deref().map(birthday).transpose()?,
                    notes: f.notes.unwrap_or_default(),
                    tags: f.groups.unwrap_or_default(),
                    ..Default::default()
                },
            )
            .await?;
            Ok(json!({"created": summary(&c, &[book])}))
        }
        "update_contact" => {
            let i: UpdateInput = parse(input)?;
            let (c, book) = visible(ctx, &i.id).await?;
            if book.access() != AgentAccess::Write || book.read_only {
                return Err(Error::Forbidden(format!(
                    "the assistant can only read the address book {}",
                    book.name
                )));
            }
            let f = i.fields;
            let c = contacts::update(
                ctx.db,
                &ctx.viewer,
                c.id,
                UpdateContact {
                    name: f.name,
                    kind: f.kind,
                    given_name: f.given_name,
                    family_name: f.family_name,
                    organization: f.organization,
                    job_title: f.job_title,
                    emails: f.emails.map(labeled),
                    phones: f.phones.map(labeled),
                    addresses: f.address.map(address),
                    birthday: f
                        .birthday
                        .as_deref()
                        .map(|b| (!b.trim().is_empty()).then(|| birthday(b)).transpose())
                        .transpose()?,
                    notes: f.notes,
                    tags: f.groups,
                    ..Default::default()
                },
            )
            .await?;
            Ok(json!({"updated": summary(&c, &[book])}))
        }
        other => Err(Error::validation(format!("unknown tool: {other}"))),
    }
}
