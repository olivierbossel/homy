//! Address books and contacts: the standard vCard fields with photos, linked activity, birthdays,
//! vCard, duplicates, copy and move.
//!
//! Every contact belongs to an address book ([`books`]) and carries its book's `space_id`, so the
//! space rules of [`crate::spaces`] apply: Family books are everyone's, a member's own books only
//! theirs (and their supervisors').

pub mod books;
pub mod dav;
pub mod remote;
pub mod shares;
pub mod tools;
pub mod vcard;

use crate::apps::{AppId, AppSet};
use crate::calendar::Occurrence;
use crate::error::{Error, Result};
use crate::files_find::fold_sql;
use crate::ics::local_to_utc;
use crate::invoices::double_option;
use crate::new_id;
use crate::spaces::{Scope, Space, Viewer};
use books::AddressBook;
use chrono::{DateTime, Datelike, Days, NaiveDate, NaiveTime, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use sha2::Digest;
use sqlx::types::Json;
use sqlx::{FromRow, PgPool, Postgres, Transaction};
use std::collections::{BTreeMap, HashMap};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use vcard::{Card, NO_YEAR};
pub use vcard::{ContactDate, ContactProfile, Labeled, PostalAddress, Related};

const ACTIVITY_LIMIT: i64 = 20;
/// Longest side of a stored contact photo.
pub const PHOTO_SIZE: u32 = 512;
const MAX_ITEMS: usize = 20;

// ---------------------------------------------------------------- types

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct Contact {
    pub id: Uuid,
    pub address_book_id: Uuid,
    /// The book's owner: `None` for a Family book.
    pub space_id: Uuid,
    pub uid: String,
    /// `person` or `organization`.
    pub kind: String,
    /// Display name.
    pub name: String,
    pub prefix: String,
    pub given_name: String,
    pub middle_name: String,
    pub family_name: String,
    pub suffix: String,
    pub nickname: String,
    pub phonetic_given: String,
    pub phonetic_family: String,
    /// For people: where they work.
    pub organization: String,
    pub department: String,
    pub job_title: String,
    /// The first of each list is the preferred one.
    #[schema(value_type = Vec<Labeled>)]
    pub emails: Json<Vec<Labeled>>,
    #[schema(value_type = Vec<Labeled>)]
    pub phones: Json<Vec<Labeled>>,
    #[schema(value_type = Vec<Labeled>)]
    pub urls: Json<Vec<Labeled>>,
    #[schema(value_type = Vec<PostalAddress>)]
    pub addresses: Json<Vec<PostalAddress>>,
    /// Messaging accounts and social profiles.
    #[schema(value_type = Vec<ContactProfile>)]
    pub profiles: Json<Vec<ContactProfile>>,
    #[schema(value_type = Vec<Related>)]
    pub related: Json<Vec<Related>>,
    #[schema(value_type = Vec<ContactDate>)]
    pub dates: Json<Vec<ContactDate>>,
    /// Year 1604 means the year is unknown.
    pub birthday: Option<NaiveDate>,
    pub notes: String,
    /// Groups (vCard CATEGORIES).
    pub tags: Vec<String>,
    pub favorite: bool,
    /// The household member this contact is.
    pub user_id: Option<Uuid>,
    /// Changes when the photo does; `None` without a photo.
    pub photo_etag: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct NewContact {
    /// The book; defaults to the default book of `space`.
    pub address_book_id: Option<Uuid>,
    /// Defaults to where the member's new items go: their own space unless they chose Family.
    pub space: Option<Space>,
    /// Built from the other names when empty.
    #[serde(default)]
    pub name: String,
    /// `person` (default) or `organization`.
    pub kind: Option<String>,
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub given_name: String,
    #[serde(default)]
    pub middle_name: String,
    #[serde(default)]
    pub family_name: String,
    #[serde(default)]
    pub suffix: String,
    #[serde(default)]
    pub nickname: String,
    #[serde(default)]
    pub phonetic_given: String,
    #[serde(default)]
    pub phonetic_family: String,
    #[serde(default)]
    pub organization: String,
    #[serde(default)]
    pub department: String,
    #[serde(default)]
    pub job_title: String,
    #[serde(default)]
    pub emails: Vec<Labeled>,
    #[serde(default)]
    pub phones: Vec<Labeled>,
    #[serde(default)]
    pub urls: Vec<Labeled>,
    #[serde(default)]
    pub addresses: Vec<PostalAddress>,
    #[serde(default)]
    pub profiles: Vec<ContactProfile>,
    #[serde(default)]
    pub related: Vec<Related>,
    #[serde(default)]
    pub dates: Vec<ContactDate>,
    pub birthday: Option<NaiveDate>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub favorite: bool,
    pub user_id: Option<Uuid>,
}

/// Partial update; `birthday: null` and `user_id: null` clear them. Lists replace the whole list.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateContact {
    pub name: Option<String>,
    pub kind: Option<String>,
    pub prefix: Option<String>,
    pub given_name: Option<String>,
    pub middle_name: Option<String>,
    pub family_name: Option<String>,
    pub suffix: Option<String>,
    pub nickname: Option<String>,
    pub phonetic_given: Option<String>,
    pub phonetic_family: Option<String>,
    pub organization: Option<String>,
    pub department: Option<String>,
    pub job_title: Option<String>,
    pub emails: Option<Vec<Labeled>>,
    pub phones: Option<Vec<Labeled>>,
    pub urls: Option<Vec<Labeled>>,
    pub addresses: Option<Vec<PostalAddress>>,
    pub profiles: Option<Vec<ContactProfile>>,
    pub related: Option<Vec<Related>>,
    pub dates: Option<Vec<ContactDate>>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<NaiveDate>)]
    pub birthday: Option<Option<NaiveDate>>,
    pub notes: Option<String>,
    pub tags: Option<Vec<String>>,
    pub favorite: Option<bool>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<Uuid>)]
    pub user_id: Option<Option<Uuid>>,
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ContactQuery {
    /// Matches names, organisation, emails, phones and groups.
    pub q: Option<String>,
    /// Only favourites.
    pub favorite: Option<bool>,
    /// Only this book (even if hidden); otherwise every visible book the member doesn't hide.
    pub address_book_id: Option<Uuid>,
    /// Only contacts in this group.
    pub group: Option<String>,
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

/// Contacts that look like the same person.
#[derive(Debug, Serialize, ToSchema)]
pub struct ContactDuplicates {
    pub contacts: Vec<Contact>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MergeContacts {
    /// The contact that stays.
    pub keep: Uuid,
    /// Contacts merged into it, then deleted.
    pub merge: Vec<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ContactTarget {
    pub address_book_id: Uuid,
}

// ---------------------------------------------------------------- cleaning

/// A contact's fields, before they are checked and written.
#[derive(Debug, Clone, Default)]
struct Data {
    kind: String,
    name: String,
    prefix: String,
    given_name: String,
    middle_name: String,
    family_name: String,
    suffix: String,
    nickname: String,
    phonetic_given: String,
    phonetic_family: String,
    organization: String,
    department: String,
    job_title: String,
    emails: Vec<Labeled>,
    phones: Vec<Labeled>,
    urls: Vec<Labeled>,
    addresses: Vec<PostalAddress>,
    profiles: Vec<ContactProfile>,
    related: Vec<Related>,
    dates: Vec<ContactDate>,
    birthday: Option<NaiveDate>,
    notes: String,
    tags: Vec<String>,
    favorite: bool,
    user_id: Option<Uuid>,
}

fn short(s: &str, max: usize) -> String {
    s.trim().chars().take(max).collect()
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
        let s = short(&s, 200);
        if !s.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(&s)) {
            out.push(s);
        }
    }
    out.truncate(max);
    out
}

fn clean_labeled(v: Vec<Labeled>) -> Vec<Labeled> {
    let mut out: Vec<Labeled> = Vec::new();
    for l in v {
        let value = short(&l.value, 500);
        if !value.is_empty() && !out.iter().any(|o| o.value.eq_ignore_ascii_case(&value)) {
            out.push(Labeled {
                label: short(&l.label, 50),
                value,
            });
        }
    }
    out.truncate(MAX_ITEMS);
    out
}

fn same_phone(a: &str, b: &str) -> bool {
    let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
    let (a, b) = (digits(a), digits(b));
    !a.is_empty()
        && (a == b || (a.len() >= 9 && b.len() >= 9 && a[a.len() - 9..] == b[b.len() - 9..]))
}

impl Data {
    fn clean(mut self) -> Result<Self> {
        check_kind(&self.kind)?;
        for s in [
            &mut self.prefix,
            &mut self.given_name,
            &mut self.middle_name,
            &mut self.family_name,
            &mut self.suffix,
            &mut self.nickname,
            &mut self.phonetic_given,
            &mut self.phonetic_family,
            &mut self.organization,
            &mut self.department,
            &mut self.job_title,
        ] {
            *s = short(s, 200);
        }
        self.name = short(&self.name, 200);
        if self.name.is_empty() {
            self.name = [
                &self.prefix,
                &self.given_name,
                &self.middle_name,
                &self.family_name,
                &self.suffix,
            ]
            .iter()
            .filter(|s| !s.is_empty())
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        }
        if self.name.is_empty() {
            self.name = self.organization.clone();
        }
        if self.name.is_empty() {
            return Err(Error::validation("name is required"));
        }
        self.emails = clean_labeled(self.emails)
            .into_iter()
            .map(|mut e| {
                e.value = e.value.trim_start_matches("mailto:").to_string();
                e
            })
            .collect();
        if let Some(bad) = self
            .emails
            .iter()
            .find(|e| !e.value.contains('@') || e.value.contains(' '))
        {
            return Err(Error::validation(format!(
                "not an email address: {}",
                bad.value
            )));
        }
        let mut phones: Vec<Labeled> = Vec::new();
        for p in clean_labeled(self.phones) {
            if !phones.iter().any(|o| o.value == p.value) {
                phones.push(p);
            }
        }
        self.phones = phones;
        self.urls = clean_labeled(self.urls);
        self.addresses = self
            .addresses
            .into_iter()
            .map(|a| PostalAddress {
                label: short(&a.label, 50),
                street: short(&a.street, 500),
                locality: short(&a.locality, 200),
                region: short(&a.region, 200),
                postal_code: short(&a.postal_code, 50),
                country: short(&a.country, 200),
            })
            .filter(|a| !a.is_empty())
            .take(MAX_ITEMS)
            .collect();
        self.profiles = self
            .profiles
            .into_iter()
            .map(|p| ContactProfile {
                label: short(&p.label, 50),
                service: short(&p.service, 50).to_lowercase(),
                value: short(&p.value, 500),
            })
            .filter(|p| !p.value.is_empty())
            .take(MAX_ITEMS)
            .collect();
        for p in &mut self.profiles {
            if p.service.is_empty() {
                p.service = "other".into();
            }
        }
        self.related = self
            .related
            .into_iter()
            .map(|r| Related {
                label: short(&r.label, 50),
                name: short(&r.name, 200),
                contact_id: r.contact_id,
            })
            .filter(|r| !r.name.is_empty())
            .take(MAX_ITEMS)
            .collect();
        self.dates = self
            .dates
            .into_iter()
            .map(|d| ContactDate {
                label: short(&d.label, 50),
                date: d.date,
            })
            .take(MAX_ITEMS)
            .collect();
        self.notes = self.notes.trim().chars().take(10_000).collect();
        self.tags = clean_list(self.tags, 30);
        Ok(self)
    }

    fn from_new(i: NewContact) -> Self {
        Data {
            kind: i.kind.unwrap_or_else(|| "person".into()),
            name: i.name,
            prefix: i.prefix,
            given_name: i.given_name,
            middle_name: i.middle_name,
            family_name: i.family_name,
            suffix: i.suffix,
            nickname: i.nickname,
            phonetic_given: i.phonetic_given,
            phonetic_family: i.phonetic_family,
            organization: i.organization,
            department: i.department,
            job_title: i.job_title,
            emails: i.emails,
            phones: i.phones,
            urls: i.urls,
            addresses: i.addresses,
            profiles: i.profiles,
            related: i.related,
            dates: i.dates,
            birthday: i.birthday,
            notes: i.notes,
            tags: i.tags,
            favorite: i.favorite,
            user_id: i.user_id,
        }
    }

    fn of(c: &Contact) -> Self {
        Data {
            kind: c.kind.clone(),
            name: c.name.clone(),
            prefix: c.prefix.clone(),
            given_name: c.given_name.clone(),
            middle_name: c.middle_name.clone(),
            family_name: c.family_name.clone(),
            suffix: c.suffix.clone(),
            nickname: c.nickname.clone(),
            phonetic_given: c.phonetic_given.clone(),
            phonetic_family: c.phonetic_family.clone(),
            organization: c.organization.clone(),
            department: c.department.clone(),
            job_title: c.job_title.clone(),
            emails: c.emails.0.clone(),
            phones: c.phones.0.clone(),
            urls: c.urls.0.clone(),
            addresses: c.addresses.0.clone(),
            profiles: c.profiles.0.clone(),
            related: c.related.0.clone(),
            dates: c.dates.0.clone(),
            birthday: c.birthday,
            notes: c.notes.clone(),
            tags: c.tags.clone(),
            favorite: c.favorite,
            user_id: c.user_id,
        }
    }

    fn patch(mut self, u: UpdateContact) -> Self {
        // A changed structured name rebuilds the display name unless one is sent.
        let renamed = [
            &u.prefix,
            &u.given_name,
            &u.middle_name,
            &u.family_name,
            &u.suffix,
        ]
        .iter()
        .any(|f| f.is_some());
        macro_rules! set {
            ($($f:ident),*) => { $(if let Some(v) = u.$f { self.$f = v; })* };
        }
        set!(
            kind,
            prefix,
            given_name,
            middle_name,
            family_name,
            suffix,
            nickname,
            phonetic_given,
            phonetic_family,
            organization,
            department,
            job_title,
            emails,
            phones,
            urls,
            addresses,
            profiles,
            related,
            dates,
            notes,
            tags,
            favorite
        );
        match u.name {
            Some(n) => self.name = n,
            None if renamed => self.name = String::new(),
            None => {}
        }
        if let Some(b) = u.birthday {
            self.birthday = b;
        }
        if let Some(m) = u.user_id {
            self.user_id = m;
        }
        self
    }

    fn of_card(c: Card) -> Self {
        Data {
            kind: if c.organization_kind {
                "organization"
            } else {
                "person"
            }
            .into(),
            name: c.name,
            prefix: c.prefix,
            given_name: c.given_name,
            middle_name: c.middle_name,
            family_name: c.family_name,
            suffix: c.suffix,
            nickname: c.nickname,
            phonetic_given: c.phonetic_given,
            phonetic_family: c.phonetic_family,
            organization: if c.organization_kind {
                String::new()
            } else {
                c.organization
            },
            department: c.department,
            job_title: c.job_title,
            emails: c
                .emails
                .into_iter()
                .filter(|e| e.value.contains('@') && !e.value.contains(' '))
                .collect(),
            phones: c.phones,
            urls: c.urls,
            addresses: c.addresses,
            profiles: c.profiles,
            related: c.related,
            dates: c.dates,
            birthday: c.birthday,
            notes: c.notes,
            tags: c.tags,
            favorite: false,
            user_id: None,
        }
    }

    /// Take `other`'s values where this one has none, and combine the lists.
    fn absorb(&mut self, o: Data) {
        for (mine, theirs) in [
            (&mut self.prefix, o.prefix),
            (&mut self.given_name, o.given_name),
            (&mut self.middle_name, o.middle_name),
            (&mut self.family_name, o.family_name),
            (&mut self.suffix, o.suffix),
            (&mut self.nickname, o.nickname),
            (&mut self.phonetic_given, o.phonetic_given),
            (&mut self.phonetic_family, o.phonetic_family),
            (&mut self.organization, o.organization),
            (&mut self.department, o.department),
            (&mut self.job_title, o.job_title),
        ] {
            if mine.trim().is_empty() {
                *mine = theirs;
            }
        }
        for e in o.emails {
            if !self
                .emails
                .iter()
                .any(|x| x.value.eq_ignore_ascii_case(&e.value))
            {
                self.emails.push(e);
            }
        }
        for p in o.phones {
            if !self.phones.iter().any(|x| same_phone(&x.value, &p.value)) {
                self.phones.push(p);
            }
        }
        for u in o.urls {
            if !self.urls.iter().any(|x| x.value == u.value) {
                self.urls.push(u);
            }
        }
        for a in o.addresses {
            let key = |a: &PostalAddress| {
                (
                    a.street.to_lowercase(),
                    a.locality.to_lowercase(),
                    a.postal_code.clone(),
                )
            };
            if !self.addresses.iter().any(|x| key(x) == key(&a)) {
                self.addresses.push(a);
            }
        }
        for p in o.profiles {
            if !self
                .profiles
                .iter()
                .any(|x| x.service == p.service && x.value.eq_ignore_ascii_case(&p.value))
            {
                self.profiles.push(p);
            }
        }
        for r in o.related {
            if !self
                .related
                .iter()
                .any(|x| x.name.eq_ignore_ascii_case(&r.name))
            {
                self.related.push(r);
            }
        }
        for d in o.dates {
            if !self.dates.contains(&d) {
                self.dates.push(d);
            }
        }
        if self.birthday.is_none() {
            self.birthday = o.birthday;
        }
        let notes = o.notes.trim();
        if !notes.is_empty() && !self.notes.contains(notes) {
            self.notes = if self.notes.trim().is_empty() {
                notes.to_string()
            } else {
                format!("{}\n\n{notes}", self.notes.trim())
            };
        }
        self.tags.extend(o.tags);
        self.favorite |= o.favorite;
        if self.user_id.is_none() {
            self.user_id = o.user_id;
        }
    }

    fn card(&self, uid: &str, photo: Option<Vec<u8>>) -> Card {
        Card {
            uid: uid.to_string(),
            organization_kind: self.kind == "organization",
            name: self.name.clone(),
            prefix: self.prefix.clone(),
            given_name: self.given_name.clone(),
            middle_name: self.middle_name.clone(),
            family_name: self.family_name.clone(),
            suffix: self.suffix.clone(),
            nickname: self.nickname.clone(),
            phonetic_given: self.phonetic_given.clone(),
            phonetic_family: self.phonetic_family.clone(),
            organization: self.organization.clone(),
            department: self.department.clone(),
            job_title: self.job_title.clone(),
            emails: self.emails.clone(),
            phones: self.phones.clone(),
            urls: self.urls.clone(),
            addresses: self.addresses.clone(),
            profiles: self.profiles.clone(),
            related: self.related.clone(),
            dates: self.dates.clone(),
            birthday: self.birthday,
            notes: self.notes.clone(),
            tags: self.tags.clone(),
            photo,
            ..Default::default()
        }
    }
}

/// `%term%` for ILIKE, with wildcards escaped.
fn like(term: &str) -> String {
    let t = term
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{t}%")
}

// ---------------------------------------------------------------- reading

const COLUMNS: &str = "c.id, c.address_book_id, c.space_id, c.uid, c.kind, c.name, c.prefix, \
    c.given_name, c.middle_name, c.family_name, c.suffix, c.nickname, c.phonetic_given, \
    c.phonetic_family, c.organization, c.department, c.job_title, c.emails, c.phones, c.urls, \
    c.addresses, c.ims AS profiles, c.related, c.dates, c.birthday, c.notes, c.tags, c.favorite, \
    c.user_id, p.etag AS photo_etag, c.created_at, c.updated_at";

const FROM: &str = "contacts c LEFT JOIN contact_photos p ON p.contact_id = c.id";

pub async fn get(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Contact> {
    sqlx::query_as::<_, Contact>(&format!(
        "SELECT {COLUMNS} FROM {FROM} WHERE c.id = $1 AND c.household_id = $2 AND {}",
        Viewer::sql("c.space_id", 3)
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("contact"))
}

/// A contact and its book, which must be writable.
async fn get_writable(db: &PgPool, v: &Viewer, id: Uuid) -> Result<(Contact, AddressBook)> {
    let c = get(db, v, id).await?;
    let book = books::get(db, v, c.address_book_id).await?;
    books::writable(&book)?;
    Ok((c, book))
}

pub async fn list(db: &PgPool, v: &Viewer, q: ContactQuery) -> Result<Vec<Contact>> {
    let term = q.q.as_deref().map(str::trim).filter(|t| !t.is_empty());
    let group = q.group.as_deref().map(str::trim).filter(|t| !t.is_empty());
    sqlx::query_as::<_, Contact>(&format!(
        "SELECT {COLUMNS} FROM {FROM}
         WHERE c.household_id = $1 AND {}
           AND ($2::bool IS NOT TRUE OR c.favorite)
           AND ($3::text IS NULL
                OR {} LIKE {}
                OR jsonb_path_query_array(c.emails, '$[*].value')::text ILIKE $3
                OR regexp_replace(jsonb_path_query_array(c.phones, '$[*].value')::text, '\\s', '', 'g')
                   ILIKE regexp_replace($3, '\\s', '', 'g')
                OR array_to_string(c.tags, ' ') ILIKE $3
                OR similarity(c.name, $4) > 0.4)
           AND (($6::uuid IS NOT NULL AND c.address_book_id = $6)
                OR ($6::uuid IS NULL AND NOT EXISTS (
                    SELECT 1 FROM address_book_hidden h
                    WHERE h.address_book_id = c.address_book_id AND h.user_id = $7)))
           AND ($8::text IS NULL OR $8 = ANY(c.tags))
         ORDER BY lower(c.name)
         LIMIT 5000",
        Viewer::sql("c.space_id", 5),
        fold_sql("concat_ws(E'\\n', c.name, c.organization, c.nickname, c.family_name, c.job_title)"),
        fold_sql("$3"),
    ))
    .bind(v.household_id)
    .bind(q.favorite)
    .bind(term.map(like))
    .bind(term.unwrap_or_default())
    .bind(v.bind_list())
    .bind(q.address_book_id)
    .bind(v.user_id)
    .bind(group)
    .fetch_all(db)
    .await
    .map_err(Into::into)
}

/// Every contact of `books` that the viewer sees, whatever they hide or select in their own view.
async fn in_books(db: &PgPool, v: &Viewer, books: &[Uuid]) -> Result<Vec<Contact>> {
    Ok(sqlx::query_as::<_, Contact>(&format!(
        "SELECT {COLUMNS} FROM {FROM}
         WHERE c.household_id = $1 AND c.address_book_id = ANY($2) AND {}
         ORDER BY lower(c.name), c.id",
        Viewer::sql("c.space_id", 3)
    ))
    .bind(v.household_id)
    .bind(books)
    .bind(v.bind())
    .fetch_all(db)
    .await?)
}

/// Contacts in books agents may not read (access none), to leave out of agent results.
pub async fn closed_to_agents(db: &PgPool, v: &Viewer) -> Result<Vec<Uuid>> {
    Ok(sqlx::query_scalar(&format!(
        "SELECT c.id FROM contacts c JOIN address_books b ON b.id = c.address_book_id
         WHERE c.household_id = $1 AND b.agent_access = 'none' AND {}",
        Viewer::sql("c.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_all(db)
    .await?)
}

// ---------------------------------------------------------------- writing

async fn check_member(db: &PgPool, household_id: Uuid, user: Option<Uuid>) -> Result<()> {
    let Some(user) = user else { return Ok(()) };
    let ok: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM household_members WHERE household_id = $1 AND user_id = $2)",
    )
    .bind(household_id)
    .bind(user)
    .fetch_one(db)
    .await?;
    if ok {
        Ok(())
    } else {
        Err(Error::validation("not a member of this household"))
    }
}

/// A member is linked to at most one contact per book.
async fn check_member_free(
    db: &PgPool,
    book: Uuid,
    user: Option<Uuid>,
    except: Option<Uuid>,
) -> Result<()> {
    let Some(user) = user else { return Ok(()) };
    let taken: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM contacts
                        WHERE address_book_id = $1 AND user_id = $2 AND id IS DISTINCT FROM $3)",
    )
    .bind(book)
    .bind(user)
    .bind(except)
    .fetch_one(db)
    .await?;
    if taken {
        Err(Error::validation(
            "this member is already linked to another contact of this address book",
        ))
    } else {
        Ok(())
    }
}

const DATA_COLUMNS: &str = "kind, name, prefix, given_name, middle_name, family_name, suffix, \
    nickname, phonetic_given, phonetic_family, organization, department, job_title, emails, \
    phones, urls, addresses, ims, related, dates, birthday, notes, tags, favorite, user_id";

/// `$from, $from+1, …` for [`DATA_COLUMNS`].
fn data_params(from: usize) -> String {
    (from..from + 25)
        .map(|i| format!("${i}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn bind_data<'q>(
    q: sqlx::query::Query<'q, Postgres, sqlx::postgres::PgArguments>,
    d: &'q Data,
) -> sqlx::query::Query<'q, Postgres, sqlx::postgres::PgArguments> {
    q.bind(&d.kind)
        .bind(&d.name)
        .bind(&d.prefix)
        .bind(&d.given_name)
        .bind(&d.middle_name)
        .bind(&d.family_name)
        .bind(&d.suffix)
        .bind(&d.nickname)
        .bind(&d.phonetic_given)
        .bind(&d.phonetic_family)
        .bind(&d.organization)
        .bind(&d.department)
        .bind(&d.job_title)
        .bind(Json(&d.emails))
        .bind(Json(&d.phones))
        .bind(Json(&d.urls))
        .bind(Json(&d.addresses))
        .bind(Json(&d.profiles))
        .bind(Json(&d.related))
        .bind(Json(&d.dates))
        .bind(d.birthday)
        .bind(&d.notes)
        .bind(&d.tags)
        .bind(d.favorite)
        .bind(d.user_id)
}

async fn insert(
    tx: &mut Transaction<'_, Postgres>,
    v: &Viewer,
    book: &AddressBook,
    id: Uuid,
    uid: &str,
    d: &Data,
) -> Result<()> {
    insert_named(
        &mut *tx,
        v.household_id,
        v.user_id,
        book,
        id,
        uid,
        d,
        None,
        None,
    )
    .await
}

/// [`insert`] with a CardDAV resource name (else `<id>.vcf`) and the card the client sent.
#[allow(clippy::too_many_arguments)]
async fn insert_named(
    tx: &mut sqlx::PgConnection,
    household_id: Uuid,
    // The member who added it; none for a card synced from an account.
    created_by: Option<Uuid>,
    book: &AddressBook,
    id: Uuid,
    uid: &str,
    d: &Data,
    dav_name: Option<&str>,
    vcard: Option<&str>,
) -> Result<()> {
    let sql = format!(
        "INSERT INTO contacts (id, household_id, address_book_id, space_id, uid, dav_name, vcard,
                               created_by, {DATA_COLUMNS})
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, {})",
        data_params(9)
    );
    let q = sqlx::query(&sql)
        .bind(id)
        .bind(household_id)
        .bind(book.id)
        .bind(book.space_id)
        .bind(uid)
        .bind(dav_name)
        .bind(vcard)
        .bind(created_by);
    bind_data(q, d).execute(&mut *tx).await?;
    Ok(())
}

async fn write(tx: &mut sqlx::PgConnection, id: Uuid, d: &Data) -> Result<()> {
    let sets = DATA_COLUMNS
        .split(", ")
        .enumerate()
        .map(|(i, c)| format!("{c} = ${}", i + 2))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!("UPDATE contacts SET {sets} WHERE id = $1");
    bind_data(sqlx::query(&sql).bind(id), d)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

pub async fn create(db: &PgPool, v: &Viewer, input: NewContact) -> Result<Contact> {
    let book = books::for_contact(db, v, input.address_book_id, input.space).await?;
    let d = Data::from_new(input).clean()?;
    check_member(db, v.household_id, d.user_id).await?;
    check_member_free(db, book.id, d.user_id, None).await?;
    let id = new_id();
    let mut tx = db.begin().await?;
    insert(&mut tx, v, &book, id, &format!("{id}@homy"), &d).await?;
    tx.commit().await?;
    get(db, v, id).await
}

pub async fn update(db: &PgPool, v: &Viewer, id: Uuid, input: UpdateContact) -> Result<Contact> {
    let (cur, book) = get_writable(db, v, id).await?;
    let d = Data::of(&cur).patch(input).clean()?;
    if d.user_id != cur.user_id {
        check_member(db, v.household_id, d.user_id).await?;
        check_member_free(db, book.id, d.user_id, Some(id)).await?;
    }
    let mut tx = db.begin().await?;
    write(&mut tx, id, &d).await?;
    tx.commit().await?;
    get(db, v, id).await
}

pub async fn delete(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    get_writable(db, v, id).await?;
    sqlx::query("DELETE FROM contacts WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(v.household_id)
        .execute(db)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------- photos

/// A square JPEG of at most [`PHOTO_SIZE`] px from any image Homy reads (HEIC included).
/// Blocking: call it from `spawn_blocking`.
pub fn photo_jpeg(bytes: &[u8], mime: &str) -> std::result::Result<Vec<u8>, String> {
    let exif = exif::Reader::new()
        .read_from_container(&mut std::io::Cursor::new(bytes))
        .ok();
    let img = crate::photos::upright(bytes, mime, exif.as_ref())?;
    let side = img.width().min(img.height());
    if side == 0 {
        return Err("empty image".into());
    }
    let square = img.crop_imm(
        (img.width() - side) / 2,
        (img.height() - side) / 2,
        side,
        side,
    );
    let size = side.min(PHOTO_SIZE);
    let small = square.resize_exact(size, size, image::imageops::FilterType::Lanczos3);
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85)
        .encode_image(&small.to_rgb8())
        .map_err(|e| e.to_string())?;
    Ok(out)
}

async fn process_photo(bytes: Vec<u8>, mime: String) -> Result<Vec<u8>> {
    tokio::task::spawn_blocking(move || photo_jpeg(&bytes, &mime))
        .await
        .map_err(Error::internal)?
        .map_err(|e| Error::validation(format!("not an image Homy can read: {e}")))
}

async fn store_photo(tx: &mut sqlx::PgConnection, id: Uuid, jpeg: &[u8]) -> Result<()> {
    let etag = hex::encode(&sha2::Sha256::digest(jpeg)[..8]);
    sqlx::query(
        "INSERT INTO contact_photos (contact_id, bytes, etag) VALUES ($1, $2, $3)
         ON CONFLICT (contact_id) DO UPDATE SET bytes = EXCLUDED.bytes, etag = EXCLUDED.etag,
                                                updated_at = now()",
    )
    .bind(id)
    .bind(jpeg)
    .bind(etag)
    .execute(&mut *tx)
    .await?;
    // Clients sync on the contact's change.
    sqlx::query("UPDATE contacts SET updated_at = now() WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

pub async fn set_photo(
    db: &PgPool,
    v: &Viewer,
    id: Uuid,
    bytes: Vec<u8>,
    mime: &str,
) -> Result<Contact> {
    get_writable(db, v, id).await?;
    let jpeg = process_photo(bytes, mime.to_string()).await?;
    let mut tx = db.begin().await?;
    store_photo(&mut tx, id, &jpeg).await?;
    tx.commit().await?;
    get(db, v, id).await
}

pub async fn delete_photo(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Contact> {
    get_writable(db, v, id).await?;
    let mut tx = db.begin().await?;
    let r = sqlx::query("DELETE FROM contact_photos WHERE contact_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if r.rows_affected() > 0 {
        sqlx::query("UPDATE contacts SET updated_at = now() WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    get(db, v, id).await
}

/// The photo's JPEG bytes and ETag.
pub async fn photo(db: &PgPool, v: &Viewer, id: Uuid) -> Result<(Vec<u8>, String)> {
    get(db, v, id).await?;
    sqlx::query_as("SELECT bytes, etag FROM contact_photos WHERE contact_id = $1")
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("photo"))
}

async fn photos_of(db: &PgPool, ids: &[Uuid]) -> Result<HashMap<Uuid, Vec<u8>>> {
    let rows: Vec<(Uuid, Vec<u8>)> =
        sqlx::query_as("SELECT contact_id, bytes FROM contact_photos WHERE contact_id = ANY($1)")
            .bind(ids)
            .fetch_all(db)
            .await?;
    Ok(rows.into_iter().collect())
}

// ---------------------------------------------------------------- copy, move, merge

/// Copy a contact, with its photo, into another writable book.
pub async fn copy(db: &PgPool, v: &Viewer, id: Uuid, to: Uuid) -> Result<Contact> {
    let c = get(db, v, id).await?;
    let book = books::for_contact(db, v, Some(to), None).await?;
    let mut d = Data::of(&c);
    d.favorite = c.favorite;
    if check_member_free(db, book.id, d.user_id, None)
        .await
        .is_err()
    {
        d.user_id = None;
    }
    let new = new_id();
    let mut tx = db.begin().await?;
    insert(&mut tx, v, &book, new, &format!("{new}@homy"), &d).await?;
    sqlx::query(
        "INSERT INTO contact_photos (contact_id, bytes, etag)
         SELECT $2, bytes, etag FROM contact_photos WHERE contact_id = $1",
    )
    .bind(id)
    .bind(new)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    get(db, v, new).await
}

/// Move a contact to another writable book (and so maybe to another space).
pub async fn move_to(db: &PgPool, v: &Viewer, id: Uuid, to: Uuid) -> Result<Contact> {
    let (c, from) = get_writable(db, v, id).await?;
    let book = books::for_contact(db, v, Some(to), None).await?;
    if book.id == from.id {
        return Ok(c);
    }
    let uid_taken: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM contacts WHERE address_book_id = $1 AND uid = $2)",
    )
    .bind(book.id)
    .bind(&c.uid)
    .fetch_one(db)
    .await?;
    let member_taken = check_member_free(db, book.id, c.user_id, Some(id))
        .await
        .is_err();
    sqlx::query(
        "UPDATE contacts c SET address_book_id = $2, space_id = $3,
                uid = CASE WHEN $4 THEN id::text || '@homy' ELSE uid END,
                user_id = CASE WHEN $5 THEN NULL ELSE user_id END,
                dav_name = CASE WHEN EXISTS (SELECT 1 FROM contacts o
                                             WHERE o.address_book_id = $2
                                               AND o.dav_name = c.dav_name)
                                THEN id::text || '.vcf' ELSE dav_name END
         WHERE id = $1",
    )
    .bind(id)
    .bind(book.id)
    .bind(book.space_id)
    .bind(uid_taken)
    .bind(member_taken)
    .execute(db)
    .await?;
    get(db, v, id).await
}

/// Merge contacts of one writable book into `keep`, then delete them.
pub async fn merge(db: &PgPool, v: &Viewer, input: MergeContacts) -> Result<Contact> {
    let (keep, book) = get_writable(db, v, input.keep).await?;
    let mut others = Vec::new();
    for id in input.merge.iter().filter(|i| **i != input.keep) {
        let c = get(db, v, *id).await?;
        if c.address_book_id != book.id {
            return Err(Error::validation(
                "only contacts of the same address book can be merged",
            ));
        }
        if !others.iter().any(|o: &Contact| o.id == c.id) {
            others.push(c);
        }
    }
    if others.is_empty() {
        return Err(Error::validation("pick at least one contact to merge"));
    }
    let mut d = Data::of(&keep);
    for o in &others {
        d.absorb(Data::of(o));
    }
    let d = d.clean()?;
    let ids: Vec<Uuid> = others.iter().map(|o| o.id).collect();
    let id_texts: Vec<String> = ids.iter().map(Uuid::to_string).collect();
    let mut tx = db.begin().await?;
    if keep.photo_etag.is_none()
        && let Some(o) = others.iter().find(|o| o.photo_etag.is_some())
    {
        sqlx::query("UPDATE contact_photos SET contact_id = $1 WHERE contact_id = $2")
            .bind(keep.id)
            .bind(o.id)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query(
        "UPDATE people SET contact_id = $1 WHERE household_id = $2 AND contact_id = ANY($3)",
    )
    .bind(keep.id)
    .bind(v.household_id)
    .bind(&ids)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE contacts SET related = (
             SELECT jsonb_agg(CASE WHEN r->>'contact_id' = ANY($2)
                                   THEN jsonb_set(r, '{contact_id}', to_jsonb($1::text)) ELSE r END
                              ORDER BY n)
             FROM jsonb_array_elements(related) WITH ORDINALITY AS t(r, n))
         WHERE household_id = $3 AND EXISTS (
             SELECT 1 FROM jsonb_array_elements(related) r WHERE r->>'contact_id' = ANY($2))",
    )
    .bind(keep.id.to_string())
    .bind(&id_texts)
    .bind(v.household_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM contacts WHERE id = ANY($1)")
        .bind(&ids)
        .execute(&mut *tx)
        .await?;
    write(&mut tx, keep.id, &d).await?;
    tx.commit().await?;
    get(db, v, keep.id).await
}

/// Groups of contacts that look like the same person, in the books the member can change.
pub async fn duplicates(db: &PgPool, v: &Viewer) -> Result<Vec<ContactDuplicates>> {
    let pairs: Vec<(Uuid, Uuid)> = sqlx::query_as(&format!(
        "WITH visible AS (
             SELECT c.* FROM contacts c JOIN address_books b ON b.id = c.address_book_id
             WHERE c.household_id = $1 AND NOT b.read_only AND {}
         ),
         em AS (SELECT id, address_book_id, lower(e->>'value') AS v
                FROM visible, jsonb_array_elements(emails) e),
         ph AS (SELECT id, address_book_id,
                       right(regexp_replace(p->>'value', '\\D', '', 'g'), 9) AS v
                FROM visible, jsonb_array_elements(phones) p
                WHERE length(regexp_replace(p->>'value', '\\D', '', 'g')) >= 6)
         SELECT a.id, b.id FROM em a JOIN em b
             ON a.address_book_id = b.address_book_id AND a.v = b.v AND a.id < b.id
         UNION
         SELECT a.id, b.id FROM ph a JOIN ph b
             ON a.address_book_id = b.address_book_id AND a.v = b.v AND a.id < b.id
         UNION
         SELECT a.id, b.id FROM visible a JOIN visible b
             ON a.address_book_id = b.address_book_id AND a.id < b.id AND a.kind = b.kind
         WHERE similarity(lower(a.name), lower(b.name)) >= 0.8
         LIMIT 2000",
        Viewer::sql("c.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind_list())
    .fetch_all(db)
    .await?;
    // Union-find over the pairs.
    let mut parent: HashMap<Uuid, Uuid> = HashMap::new();
    fn find(p: &mut HashMap<Uuid, Uuid>, x: Uuid) -> Uuid {
        let up = *p.entry(x).or_insert(x);
        if up == x {
            return x;
        }
        let root = find(p, up);
        p.insert(x, root);
        root
    }
    for (a, b) in &pairs {
        let (ra, rb) = (find(&mut parent, *a), find(&mut parent, *b));
        if ra != rb {
            parent.insert(ra.max(rb), ra.min(rb));
        }
    }
    let ids: Vec<Uuid> = parent.keys().copied().collect();
    let mut groups: BTreeMap<Uuid, Vec<Uuid>> = BTreeMap::new();
    for id in &ids {
        let root = find(&mut parent, *id);
        groups.entry(root).or_default().push(*id);
    }
    let contacts = sqlx::query_as::<_, Contact>(&format!(
        "SELECT {COLUMNS} FROM {FROM} WHERE c.id = ANY($1) ORDER BY c.created_at"
    ))
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let mut out: Vec<ContactDuplicates> = groups
        .into_values()
        .map(|g| ContactDuplicates {
            contacts: contacts
                .iter()
                .filter(|c| g.contains(&c.id))
                .cloned()
                .collect(),
        })
        .filter(|g| g.contacts.len() > 1)
        .collect();
    out.sort_by_key(|g| g.contacts[0].name.to_lowercase());
    Ok(out)
}

// ---------------------------------------------------------------- activity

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
    let c = get(db, v, id).await?;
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
    let invoices = sqlx::query_as::<_, LinkedInvoice>(&format!(
        "SELECT id, payee, amount_minor, currency, due_date, status, paid_on FROM invoices
         WHERE household_id = $1 AND payee ILIKE ANY($2) AND {}
         ORDER BY coalesce(due_date, issue_date, created_at::date) DESC
         LIMIT $3",
        Viewer::sql("space_id", 4)
    ))
    .bind(household_id)
    .bind(&terms)
    .bind(ACTIVITY_LIMIT)
    .bind(v.bind())
    .fetch_all(db)
    .await?;
    let paid: Vec<(String, i64)> = sqlx::query_as(&format!(
        "SELECT currency, sum(amount_minor)::bigint FROM invoices
         WHERE household_id = $1 AND payee ILIKE ANY($2) AND status = 'paid'
           AND coalesce(paid_on, due_date, created_at::date) > $3 AND {}
         GROUP BY currency",
        Viewer::sql("space_id", 4)
    ))
    .bind(household_id)
    .bind(&terms)
    .bind(today - Days::new(365))
    .bind(v.bind())
    .fetch_all(db)
    .await?;
    let subscriptions = sqlx::query_as::<_, LinkedSubscription>(&format!(
        "SELECT id, name, amount_minor, currency, interval, interval_count, status
         FROM subscriptions WHERE household_id = $1 AND name ILIKE ANY($2) AND {}
         ORDER BY status = 'cancelled', lower(name) LIMIT $3",
        Viewer::sql("space_id", 4)
    ))
    .bind(household_id)
    .bind(&terms)
    .bind(ACTIVITY_LIMIT)
    .bind(v.bind())
    .fetch_all(db)
    .await?;
    let documents = sqlx::query_as::<_, LinkedDocument>(&format!(
        "SELECT id, title, doc_date, created_at FROM documents
         WHERE household_id = $1 AND {}
           AND (title ILIKE ANY($2) OR left(content_text, 2000) ILIKE ANY($2))
         ORDER BY coalesce(doc_date, created_at::date) DESC LIMIT $3",
        Viewer::sql("space_id", 4)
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
        Viewer::sql("space_id", 5)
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

/// Birthdays within `[from, to]` as all-day calendar items: contacts in `scope`, in books the
/// viewer doesn't hide.
pub async fn birthday_items(
    db: &PgPool,
    v: &Viewer,
    scope: &Scope,
    from: NaiveDate,
    to: NaiveDate,
    tz: Tz,
) -> Result<Vec<Occurrence>> {
    let rows: Vec<(Uuid, String, NaiveDate, Option<Uuid>)> = sqlx::query_as(&format!(
        "SELECT c.id, c.name, c.birthday, c.space_id FROM contacts c
         WHERE c.household_id = $1 AND c.birthday IS NOT NULL AND {} AND {}
           AND NOT EXISTS (SELECT 1 FROM address_book_hidden h
                           WHERE h.address_book_id = c.address_book_id AND h.user_id = $5)",
        Viewer::sql("c.space_id", 2),
        Scope::sql("c.space_id", 3)
    ))
    .bind(v.household_id)
    .bind(v.bind())
    .bind(scope.family)
    .bind(scope.owners.clone())
    .bind(v.user_id)
    .fetch_all(db)
    .await?;
    let mut out = Vec::new();
    for (id, name, b, owner) in rows {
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
                space_id: owner,
                calendar_id: None,
                color: None,
                invited: false,
                meeting_url: None,
                detached: false,
            });
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- vCard

/// Import contacts from a vCard file into a book (the Family default when none is named),
/// updating those whose UID is already in it.
pub async fn import_vcard(
    db: &PgPool,
    v: &Viewer,
    book_id: Option<Uuid>,
    bytes: &[u8],
) -> Result<VcardImportResult> {
    let book = books::for_contact(db, v, book_id, None).await?;
    let text = String::from_utf8_lossy(bytes);
    let cards = vcard::parse(&text).map_err(Error::validation)?;
    let mut res = VcardImportResult {
        created: 0,
        updated: 0,
    };
    // Apple group cards give their members a group.
    let (groups, cards): (Vec<Card>, Vec<Card>) = cards.into_iter().partition(|c| c.group);
    // Photos first, outside the transaction: decoding is slow.
    let mut prepared = Vec::new();
    for mut c in cards {
        let photo = match c.photo.take() {
            Some(p) => process_photo(p, String::new()).await.ok(),
            None => None,
        };
        let uid = short(&c.uid, 500);
        let Ok(d) = Data::of_card(c).clean() else {
            continue;
        };
        prepared.push((uid, d, photo));
    }
    let mut tx = db.begin().await?;
    for (uid, d, photo) in prepared {
        let existing: Option<Uuid> = if uid.is_empty() {
            None
        } else {
            sqlx::query_scalar("SELECT id FROM contacts WHERE address_book_id = $1 AND uid = $2")
                .bind(book.id)
                .bind(&uid)
                .fetch_optional(&mut *tx)
                .await?
        };
        let id = match existing {
            Some(id) => {
                // A re-import keeps what only Homy knows.
                let (favorite, user_id): (bool, Option<Uuid>) =
                    sqlx::query_as("SELECT favorite, user_id FROM contacts WHERE id = $1")
                        .bind(id)
                        .fetch_one(&mut *tx)
                        .await?;
                let d = Data {
                    favorite,
                    user_id,
                    ..d
                };
                write(&mut tx, id, &d).await?;
                res.updated += 1;
                id
            }
            None => {
                let id = new_id();
                let uid = if uid.is_empty() {
                    format!("{id}@homy")
                } else {
                    uid
                };
                insert(&mut tx, v, &book, id, &uid, &d).await?;
                res.created += 1;
                id
            }
        };
        if let Some(p) = photo {
            store_photo(&mut tx, id, &p).await?;
        }
    }
    for g in groups.iter().filter(|g| !g.name.trim().is_empty()) {
        add_group(&mut tx, book.id, g.name.trim(), &g.members).await?;
    }
    tx.commit().await?;
    Ok(res)
}

/// Give `group` to the book's contacts with these UIDs.
pub(crate) async fn add_group(
    tx: &mut sqlx::PgConnection,
    book_id: Uuid,
    group: &str,
    uids: &[String],
) -> Result<()> {
    sqlx::query(
        "UPDATE contacts SET tags = array_append(tags, $2)
         WHERE address_book_id = $1 AND uid = ANY($3) AND NOT ($2 = ANY(tags))",
    )
    .bind(book_id)
    .bind(group)
    .bind(uids)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

async fn cards_of(db: &PgPool, contacts: &[Contact]) -> Result<Vec<Card>> {
    let ids: Vec<Uuid> = contacts
        .iter()
        .filter(|c| c.photo_etag.is_some())
        .map(|c| c.id)
        .collect();
    let mut photos = photos_of(db, &ids).await?;
    Ok(contacts
        .iter()
        .map(|c| Data::of(c).card(&c.uid, photos.remove(&c.id)))
        .collect())
}

/// One book, or every book the member sees and doesn't hide, as vCard 3.0.
pub async fn export_vcard(db: &PgPool, v: &Viewer, book_id: Option<Uuid>) -> Result<String> {
    if let Some(b) = book_id {
        books::get(db, v, b).await?;
    }
    let all = list(
        db,
        v,
        ContactQuery {
            address_book_id: book_id,
            ..Default::default()
        },
    )
    .await?;
    Ok(vcard::write(&cards_of(db, &all).await?))
}

/// One contact as vCard 3.0, with a file name for it.
pub async fn contact_vcard(db: &PgPool, v: &Viewer, id: Uuid) -> Result<(String, String)> {
    let c = get(db, v, id).await?;
    let text = vcard::write(&cards_of(db, std::slice::from_ref(&c)).await?);
    Ok((vcard_name(&c.name), text))
}

/// A file name for a vCard about `name`.
fn vcard_name(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || ch == ' ' || ch == '-' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    format!("{}.vcf", name.trim())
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

    fn l(label: &str, value: &str) -> Labeled {
        Labeled {
            label: label.into(),
            value: value.into(),
        }
    }

    #[test]
    fn display_name_from_parts() {
        let d = Data {
            kind: "person".into(),
            prefix: "Dr".into(),
            given_name: " Anne ".into(),
            family_name: "Favre".into(),
            ..Default::default()
        }
        .clean()
        .unwrap();
        assert_eq!(d.name, "Dr Anne Favre");
        let org = Data {
            kind: "organization".into(),
            organization: "Swisscom".into(),
            ..Default::default()
        }
        .clean()
        .unwrap();
        assert_eq!(org.name, "Swisscom");
        assert!(
            Data {
                kind: "person".into(),
                ..Default::default()
            }
            .clean()
            .is_err()
        );
    }

    #[test]
    fn patch_rebuilds_name() {
        let d = Data {
            kind: "person".into(),
            name: "Anne Favre".into(),
            given_name: "Anne".into(),
            family_name: "Favre".into(),
            ..Default::default()
        };
        let d = d
            .patch(UpdateContact {
                family_name: Some("Rochat".into()),
                ..Default::default()
            })
            .clean()
            .unwrap();
        assert_eq!(d.name, "Anne Rochat");
    }

    #[test]
    fn merge_fills_and_combines() {
        let mut a = Data {
            kind: "person".into(),
            name: "Anne Favre".into(),
            emails: vec![l("work", "anne@favre.ch")],
            phones: vec![l("mobile", "+41 79 123 45 67")],
            tags: vec!["santé".into()],
            ..Default::default()
        };
        let b = Data {
            kind: "person".into(),
            name: "A. Favre".into(),
            job_title: "Dentiste".into(),
            emails: vec![l("", "ANNE@favre.ch"), l("home", "anne@home.ch")],
            phones: vec![l("", "079 123 45 67"), l("work", "+41 21 555 00 00")],
            tags: vec!["famille".into(), "santé".into()],
            notes: "Contrôle annuel".into(),
            ..Default::default()
        };
        a.absorb(b);
        let a = a.clean().unwrap();
        assert_eq!(a.name, "Anne Favre");
        assert_eq!(a.job_title, "Dentiste");
        assert_eq!(a.emails.len(), 2);
        assert_eq!(a.phones.len(), 2);
        assert_eq!(a.tags, ["santé", "famille"]);
        assert_eq!(a.notes, "Contrôle annuel");
    }

    #[test]
    fn photo_is_square_and_small() {
        let img = image::RgbImage::from_pixel(1200, 800, image::Rgb([200, 100, 50]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let jpeg = photo_jpeg(&png, "image/png").unwrap();
        let out = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((out.width(), out.height()), (PHOTO_SIZE, PHOTO_SIZE));
        assert!(photo_jpeg(b"nope", "image/png").is_err());
    }
}
