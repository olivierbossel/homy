//! vCard 3.0/4.0 reading and vCard 3.0 writing. Pure functions.
//!
//! Labels: well-known ones are stored as lowercase keys (`mobile`, `home`, `work`, `anniversary`,
//! `spouse`…), which the app translates; anything else is kept as the text the member typed.
//! They come from `TYPE` parameters or from Apple's grouped `X-ABLabel` lines
//! (`item1.TEL:…` + `item1.X-ABLabel:_$!<Mobile>!$_`), and are written back the same ways.

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use utoipa::ToSchema;
use uuid::Uuid;

/// Year used for dates without a year (Apple's convention).
pub const NO_YEAR: i32 = 1604;

/// A phone number, email address or website, with its label. Clients may also send a plain
/// string, which has no label.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(from = "LabeledIn")]
pub struct Labeled {
    #[serde(default)]
    pub label: String,
    pub value: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum LabeledIn {
    Text(String),
    Full {
        #[serde(default)]
        label: String,
        value: String,
    },
}

impl From<LabeledIn> for Labeled {
    fn from(i: LabeledIn) -> Self {
        match i {
            LabeledIn::Text(value) => Labeled {
                label: String::new(),
                value,
            },
            LabeledIn::Full { label, value } => Labeled { label, value },
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PostalAddress {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub street: String,
    /// City.
    #[serde(default)]
    pub locality: String,
    /// State, canton or province.
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub postal_code: String,
    #[serde(default)]
    pub country: String,
}

impl PostalAddress {
    pub fn is_empty(&self) -> bool {
        [
            &self.street,
            &self.locality,
            &self.region,
            &self.postal_code,
            &self.country,
        ]
        .iter()
        .all(|s| s.trim().is_empty())
    }
}

/// A messaging account or social profile.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ContactProfile {
    #[serde(default)]
    pub label: String,
    /// `skype`, `signal`, `telegram`, `whatsapp`, `x`, `linkedin`… or any name.
    pub service: String,
    /// The handle or the profile's address.
    pub value: String,
}

/// Someone related to the contact (spouse, child, assistant…).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Related {
    #[serde(default)]
    pub label: String,
    pub name: String,
    /// The contact it is, when it is one in Homy.
    #[serde(default)]
    pub contact_id: Option<Uuid>,
}

/// An anniversary or another date to remember; year 1604 means no year.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ContactDate {
    #[serde(default)]
    pub label: String,
    pub date: NaiveDate,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Card {
    pub uid: String,
    pub organization_kind: bool,
    /// Display name (FN).
    pub name: String,
    pub prefix: String,
    pub given_name: String,
    pub middle_name: String,
    pub family_name: String,
    pub suffix: String,
    pub nickname: String,
    pub phonetic_given: String,
    pub phonetic_family: String,
    pub organization: String,
    pub department: String,
    pub job_title: String,
    pub emails: Vec<Labeled>,
    pub phones: Vec<Labeled>,
    pub urls: Vec<Labeled>,
    pub addresses: Vec<PostalAddress>,
    pub profiles: Vec<ContactProfile>,
    pub related: Vec<Related>,
    pub dates: Vec<ContactDate>,
    pub birthday: Option<NaiveDate>,
    pub notes: String,
    pub tags: Vec<String>,
    /// Image bytes as found in the card (any format).
    pub photo: Option<Vec<u8>>,
    /// A PHOTO Homy can't read (a URL): the contact's photo is left as it is.
    pub photo_unreadable: bool,
    /// An Apple group card (`X-ADDRESSBOOKSERVER-KIND:group`, or vCard 4 `KIND:group`).
    pub group: bool,
    /// A group's member UIDs (`urn:uuid:` removed).
    pub members: Vec<String>,
}

/// Properties [`parse`] reads (with `X-ABLabel` and the envelope); others are kept as they are
/// by [`extras`].
const KNOWN: &[&str] = &[
    "BEGIN",
    "END",
    "VERSION",
    "PRODID",
    "REV",
    "FN",
    "N",
    "NICKNAME",
    "X-PHONETIC-FIRST-NAME",
    "X-PHONETIC-LAST-NAME",
    "ORG",
    "TITLE",
    "EMAIL",
    "TEL",
    "URL",
    "ADR",
    "IMPP",
    "X-SOCIALPROFILE",
    "X-SKYPE",
    "X-SKYPE-USERNAME",
    "X-JABBER",
    "X-AIM",
    "X-ICQ",
    "X-MSN",
    "X-YAHOO",
    "X-GTALK",
    "X-GOOGLE-TALK",
    "RELATED",
    "X-ABRELATEDNAMES",
    "ANNIVERSARY",
    "X-ANNIVERSARY",
    "X-ABDATE",
    "BDAY",
    "NOTE",
    "CATEGORIES",
    "UID",
    "KIND",
    "X-ABSHOWAS",
    "PHOTO",
    "X-ABLABEL",
    "X-ADDRESSBOOKSERVER-KIND",
    "X-ADDRESSBOOKSERVER-MEMBER",
    "MEMBER",
];

/// Services written as `X-SOCIALPROFILE` rather than `IMPP`.
const SOCIAL: &[&str] = &[
    "x",
    "twitter",
    "facebook",
    "linkedin",
    "instagram",
    "mastodon",
    "bluesky",
    "github",
    "youtube",
    "tiktok",
    "flickr",
    "myspace",
    "sinaweibo",
];

// ---------------------------------------------------------------- text helpers

fn unfold(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        if (raw.starts_with(' ') || raw.starts_with('\t')) && !out.is_empty() {
            out.last_mut().expect("non-empty").push_str(&raw[1..]);
        } else if !raw.is_empty() {
            out.push(raw.to_string());
        }
    }
    out
}

/// Split on unescaped `sep`, unescaping each part.
fn split_unescape(s: &str, sep: char) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') | Some('N') => parts.last_mut().expect("part").push('\n'),
                Some(o) => parts.last_mut().expect("part").push(o),
                None => {}
            }
        } else if c == sep {
            parts.push(String::new());
        } else {
            parts.last_mut().expect("part").push(c);
        }
    }
    parts
}

fn unescape(s: &str) -> String {
    split_unescape(s, '\u{0}').concat().trim().to_string()
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace(',', "\\,")
        .replace(';', "\\;")
        .replace("\r\n", "\\n")
        .replace('\n', "\\n")
}

pub fn parse_birthday(v: &str) -> Option<NaiveDate> {
    let v = v.trim();
    let v = v.split('T').next().unwrap_or(v);
    if let Some(md) = v.strip_prefix("--") {
        let md = md.replace('-', "");
        return NaiveDate::parse_from_str(&format!("{NO_YEAR}{md}"), "%Y%m%d").ok();
    }
    NaiveDate::parse_from_str(v, "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(v, "%Y%m%d"))
        .ok()
}

fn format_date(d: NaiveDate) -> String {
    if d.year() == NO_YEAR {
        format!("--{}", d.format("%m%d"))
    } else {
        d.format("%Y-%m-%d").to_string()
    }
}

/// A parsed content line: `group.NAME;PARAMS:value`.
struct Line<'a> {
    group: Option<String>,
    name: String,
    /// Lowercase parameter names with their values (lowercased for TYPE).
    params: Vec<(String, String)>,
    value: &'a str,
}

impl Line<'_> {
    fn types(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (k, v) in &self.params {
            if k == "type" {
                out.extend(
                    v.split(',')
                        .map(|t| t.trim().trim_matches('"').to_ascii_lowercase()),
                );
            }
        }
        out
    }

    fn param(&self, key: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.trim_matches('"'))
    }

    fn preferred(&self) -> bool {
        self.types().iter().any(|t| t == "pref") || self.param("pref").is_some()
    }
}

fn parse_line(line: &str) -> Option<Line<'_>> {
    // The value starts at the first colon outside quotes.
    let mut quoted = false;
    let mut split = None;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ':' if !quoted => {
                split = Some(i);
                break;
            }
            _ => {}
        }
    }
    let i = split?;
    let (head, value) = (&line[..i], &line[i + 1..]);
    let mut parts = head.split(';');
    let full = parts.next().unwrap_or_default();
    let (group, name) = match full.rsplit_once('.') {
        Some((g, n)) => (Some(g.to_ascii_lowercase()), n),
        None => (None, full),
    };
    let params = parts
        .map(|p| match p.split_once('=') {
            Some((k, v)) => (k.trim().to_ascii_lowercase(), v.to_string()),
            // vCard 2.1/3.0 bare types: `TEL;CELL:…`.
            None => ("type".to_string(), p.to_string()),
        })
        .collect();
    Some(Line {
        group,
        name: name.to_ascii_uppercase(),
        params,
        value,
    })
}

/// Apple's built-in labels look like `_$!<Mobile>!$_`; they become lowercase keys.
fn label_from_ab(l: &str) -> String {
    let l = l.trim();
    match l.strip_prefix("_$!<").and_then(|r| r.strip_suffix(">!$_")) {
        Some(k) => k.to_ascii_lowercase(),
        None => l.to_string(),
    }
}

/// Apple's form of a known label, else the label itself.
fn label_to_ab(l: &str) -> String {
    const KNOWN: &[(&str, &str)] = &[
        ("mobile", "Mobile"),
        ("home", "Home"),
        ("work", "Work"),
        ("other", "Other"),
        ("main", "Main"),
        ("homepage", "HomePage"),
        ("anniversary", "Anniversary"),
        ("spouse", "Spouse"),
        ("partner", "Partner"),
        ("child", "Child"),
        ("mother", "Mother"),
        ("father", "Father"),
        ("parent", "Parent"),
        ("brother", "Brother"),
        ("sister", "Sister"),
        ("friend", "Friend"),
        ("assistant", "Assistant"),
        ("manager", "Manager"),
    ];
    match KNOWN.iter().find(|(k, _)| *k == l) {
        Some((_, ab)) => format!("_$!<{ab}>!$_"),
        None => l.to_string(),
    }
}

/// The label a TYPE list means for a phone.
fn phone_label(types: &[String]) -> String {
    let has = |t: &str| types.iter().any(|x| x == t);
    if has("fax") {
        return if has("home") {
            "home fax".into()
        } else if has("work") {
            "work fax".into()
        } else {
            "fax".into()
        };
    }
    for (t, l) in [
        ("iphone", "iphone"),
        ("cell", "mobile"),
        ("pager", "pager"),
        ("main", "main"),
        ("home", "home"),
        ("work", "work"),
        ("other", "other"),
    ] {
        if has(t) {
            return l.into();
        }
    }
    String::new()
}

/// The label a TYPE list means for an email, address or website.
fn place_label(types: &[String]) -> String {
    for t in ["home", "work", "other"] {
        if types.iter().any(|x| x == t) {
            return t.into();
        }
    }
    String::new()
}

fn decode_photo(l: &Line) -> Option<Vec<u8>> {
    let v = l.value.trim();
    let data = if let Some(rest) = v.strip_prefix("data:") {
        rest.split_once(',')?.1
    } else if l
        .param("encoding")
        .is_some_and(|e| e.eq_ignore_ascii_case("b") || e.eq_ignore_ascii_case("base64"))
    {
        v
    } else {
        return None;
    };
    let clean: String = data.chars().filter(|c| !c.is_whitespace()).collect();
    STANDARD
        .decode(&clean)
        .or_else(|_| STANDARD_NO_PAD.decode(clean.trim_end_matches('=')))
        .ok()
        .filter(|b| !b.is_empty())
}

/// A value an IMPP line carries: `skype:handle` → (`skype`, `handle`).
fn split_scheme(v: &str) -> (String, String) {
    match v.split_once(':') {
        Some((s, h)) if !s.contains('/') && !s.contains('@') => (
            s.to_ascii_lowercase(),
            h.trim_start_matches("//").to_string(),
        ),
        _ => (String::new(), v.to_string()),
    }
}

/// Where a labeled item went, so a grouped `X-ABLabel` can name it later.
#[derive(Clone, Copy)]
enum Slot {
    Email(usize),
    Phone(usize),
    Url(usize),
    Address(usize),
    ContactProfile(usize),
    Related(usize),
    Date(usize),
}

fn push_pref<T>(list: &mut Vec<T>, item: T, _pref: bool) -> usize {
    // Preferred items move to the front once the card is read, so group labels still match.
    list.push(item);
    list.len() - 1
}

/// Move the first preferred item of each list to the front.
fn apply_prefs(c: &mut Card, prefs: &[Slot]) {
    fn front<T>(list: &mut [T], i: usize) {
        if i < list.len() {
            list[..=i].rotate_right(1);
        }
    }
    let mut done = [false; 7];
    for s in prefs {
        let (k, i) = match *s {
            Slot::Email(i) => (0, i),
            Slot::Phone(i) => (1, i),
            Slot::Url(i) => (2, i),
            Slot::Address(i) => (3, i),
            Slot::ContactProfile(i) => (4, i),
            Slot::Related(i) => (5, i),
            Slot::Date(i) => (6, i),
        };
        if done[k] {
            continue;
        }
        done[k] = true;
        match k {
            0 => front(&mut c.emails, i),
            1 => front(&mut c.phones, i),
            2 => front(&mut c.urls, i),
            3 => front(&mut c.addresses, i),
            _ => {}
        }
    }
}

/// Read every VCARD in `text`.
pub fn parse(text: &str) -> Result<Vec<Card>, String> {
    let lines = unfold(text.trim_start_matches('\u{feff}'));
    if !lines.iter().any(|l| l.eq_ignore_ascii_case("BEGIN:VCARD")) {
        return Err("not a vCard file".into());
    }
    let mut out = Vec::new();
    let mut cur: Option<Card> = None;
    let mut labels: HashMap<String, String> = HashMap::new();
    let mut slots: Vec<(String, Slot)> = Vec::new();
    let mut prefs: Vec<Slot> = Vec::new();
    for raw in &lines {
        let Some(l) = parse_line(raw) else { continue };
        match l.name.as_str() {
            "BEGIN" if l.value.eq_ignore_ascii_case("VCARD") => {
                cur = Some(Card::default());
                labels.clear();
                slots.clear();
                prefs.clear();
            }
            "END" if l.value.eq_ignore_ascii_case("VCARD") => {
                if let Some(mut c) = cur.take() {
                    apply_labels(&mut c, &labels, &slots);
                    apply_prefs(&mut c, &prefs);
                    finish(&mut c);
                    out.push(c);
                }
            }
            _ => {
                let Some(c) = cur.as_mut() else { continue };
                let slot = read_property(c, &l);
                if let Some(s) = slot {
                    if l.preferred() {
                        prefs.push(s);
                    }
                    if let Some(g) = l.group.clone() {
                        slots.push((g, s));
                    }
                }
                if l.name == "X-ABLABEL"
                    && let Some(g) = &l.group
                {
                    labels.insert(g.clone(), label_from_ab(&unescape(l.value)));
                }
            }
        }
    }
    Ok(out)
}

fn apply_labels(c: &mut Card, labels: &HashMap<String, String>, slots: &[(String, Slot)]) {
    for (g, slot) in slots {
        let Some(label) = labels.get(g).cloned() else {
            continue;
        };
        let target = match *slot {
            Slot::Email(i) => c.emails.get_mut(i).map(|x| &mut x.label),
            Slot::Phone(i) => c.phones.get_mut(i).map(|x| &mut x.label),
            Slot::Url(i) => c.urls.get_mut(i).map(|x| &mut x.label),
            Slot::Address(i) => c.addresses.get_mut(i).map(|x| &mut x.label),
            Slot::ContactProfile(i) => c.profiles.get_mut(i).map(|x| &mut x.label),
            Slot::Related(i) => c.related.get_mut(i).map(|x| &mut x.label),
            Slot::Date(i) => c.dates.get_mut(i).map(|x| &mut x.label),
        };
        if let Some(t) = target {
            *t = label;
        }
    }
}

/// Fill the display name from the structured name or the organisation.
fn finish(c: &mut Card) {
    if c.name.trim().is_empty() {
        c.name = [
            &c.prefix,
            &c.given_name,
            &c.middle_name,
            &c.family_name,
            &c.suffix,
        ]
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    }
    if c.name.trim().is_empty() {
        c.name = c.organization.clone();
    }
    if c.name.trim().is_empty() && !c.group {
        c.name = c
            .emails
            .first()
            .or(c.phones.first())
            .map(|x| x.value.clone())
            .unwrap_or_default();
    }
}

/// Read one property into the card. Returns where a labeled item went.
fn read_property(c: &mut Card, l: &Line) -> Option<Slot> {
    let value = l.value;
    match l.name.as_str() {
        "FN" => c.name = unescape(value),
        "N" => {
            let p = split_unescape(value, ';');
            let get = |i: usize| p.get(i).map(|s| s.trim().to_string()).unwrap_or_default();
            c.family_name = get(0);
            c.given_name = get(1);
            c.middle_name = get(2);
            c.prefix = get(3);
            c.suffix = get(4);
        }
        "NICKNAME" => c.nickname = unescape(value),
        "X-PHONETIC-FIRST-NAME" => c.phonetic_given = unescape(value),
        "X-PHONETIC-LAST-NAME" => c.phonetic_family = unescape(value),
        "ORG" => {
            let p: Vec<String> = split_unescape(value, ';')
                .into_iter()
                .map(|s| s.trim().to_string())
                .collect();
            c.organization = p.first().cloned().unwrap_or_default();
            c.department = p[1.min(p.len())..]
                .iter()
                .filter(|s| !s.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
        }
        "TITLE" => c.job_title = unescape(value),
        "EMAIL" => {
            let e = unescape(value).trim_start_matches("mailto:").to_string();
            if !e.is_empty() && !c.emails.iter().any(|x| x.value.eq_ignore_ascii_case(&e)) {
                let item = Labeled {
                    label: place_label(&l.types()),
                    value: e,
                };
                return Some(Slot::Email(push_pref(&mut c.emails, item, l.preferred())));
            }
        }
        "TEL" => {
            let t = unescape(value).trim_start_matches("tel:").to_string();
            if !t.is_empty() && !c.phones.iter().any(|x| x.value == t) {
                let item = Labeled {
                    label: phone_label(&l.types()),
                    value: t,
                };
                return Some(Slot::Phone(push_pref(&mut c.phones, item, l.preferred())));
            }
        }
        "URL" => {
            let u = unescape(value);
            if !u.is_empty() {
                let item = Labeled {
                    label: place_label(&l.types()),
                    value: u,
                };
                return Some(Slot::Url(push_pref(&mut c.urls, item, l.preferred())));
            }
        }
        "ADR" => {
            // PO box; extended; street; locality; region; code; country
            let p = split_unescape(value, ';');
            let get = |i: usize| p.get(i).map(|s| s.trim().to_string()).unwrap_or_default();
            let street = [get(0), get(1), get(2)]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("\n");
            let a = PostalAddress {
                label: place_label(&l.types()),
                street,
                locality: get(3),
                region: get(4),
                postal_code: get(5),
                country: get(6),
            };
            if !a.is_empty() {
                return Some(Slot::Address(push_pref(&mut c.addresses, a, l.preferred())));
            }
        }
        "IMPP" => {
            let (scheme, handle) = split_scheme(&unescape(value));
            let service = l
                .param("x-service-type")
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or(scheme);
            if !handle.is_empty() {
                let item = ContactProfile {
                    label: place_label(&l.types()),
                    service: im_service(&service),
                    value: handle,
                };
                c.profiles.push(item);
                return Some(Slot::ContactProfile(c.profiles.len() - 1));
            }
        }
        "X-SOCIALPROFILE" => {
            let service = l
                .types()
                .into_iter()
                .find(|t| t != "pref")
                .unwrap_or_default();
            let v = unescape(value);
            let v = v.strip_prefix("x-apple:").map(str::to_string).unwrap_or(v);
            let handle = l.param("x-user").map(str::to_string).unwrap_or(v);
            if !handle.is_empty() {
                c.profiles.push(ContactProfile {
                    label: String::new(),
                    service: if service == "twitter" {
                        "x".into()
                    } else {
                        service
                    },
                    value: handle,
                });
                return Some(Slot::ContactProfile(c.profiles.len() - 1));
            }
        }
        "X-SKYPE" | "X-SKYPE-USERNAME" | "X-JABBER" | "X-AIM" | "X-ICQ" | "X-MSN" | "X-YAHOO"
        | "X-QQ" | "X-GOOGLE-TALK" => {
            let v = unescape(value);
            if !v.is_empty() {
                let service = l.name.trim_start_matches("X-").to_ascii_lowercase();
                c.profiles.push(ContactProfile {
                    label: place_label(&l.types()),
                    service: im_service(service.trim_end_matches("-username")),
                    value: v,
                });
                return Some(Slot::ContactProfile(c.profiles.len() - 1));
            }
        }
        "RELATED" | "X-ABRELATEDNAMES" => {
            let v = unescape(value);
            // A URI to another card carries no name to show.
            if !v.is_empty() && !v.starts_with("urn:") {
                let label = l
                    .types()
                    .into_iter()
                    .find(|t| t != "pref")
                    .unwrap_or_default();
                c.related.push(Related {
                    label,
                    name: v,
                    contact_id: None,
                });
                return Some(Slot::Related(c.related.len() - 1));
            }
        }
        "ANNIVERSARY" | "X-ANNIVERSARY" | "X-ABDATE" => {
            if let Some(d) = parse_birthday(value) {
                let label = if l.name == "X-ABDATE" {
                    String::new()
                } else {
                    "anniversary".into()
                };
                c.dates.push(ContactDate { label, date: d });
                return Some(Slot::Date(c.dates.len() - 1));
            }
        }
        "BDAY" => c.birthday = parse_birthday(value),
        "NOTE" => c.notes = unescape(value),
        "CATEGORIES" => {
            for t in split_unescape(value, ',') {
                let t = t.trim().to_string();
                if !t.is_empty() && !c.tags.contains(&t) {
                    c.tags.push(t);
                }
            }
        }
        "UID" => c.uid = value.trim().trim_start_matches("urn:uuid:").to_string(),
        "KIND" => {
            c.organization_kind = value.trim().eq_ignore_ascii_case("org");
            c.group |= value.trim().eq_ignore_ascii_case("group");
        }
        "X-ADDRESSBOOKSERVER-KIND" => c.group = value.trim().eq_ignore_ascii_case("group"),
        "X-ADDRESSBOOKSERVER-MEMBER" | "MEMBER" => {
            let m = value.trim().trim_start_matches("urn:uuid:").to_string();
            if !m.is_empty() && !c.members.contains(&m) {
                c.members.push(m);
            }
        }
        "X-ABSHOWAS" => c.organization_kind |= value.trim().eq_ignore_ascii_case("COMPANY"),
        "PHOTO" if c.photo.is_none() => {
            c.photo = decode_photo(l);
            c.photo_unreadable = c.photo.is_none();
        }
        _ => {}
    }
    None
}

fn im_service(s: &str) -> String {
    match s {
        "xmpp" | "jabber" | "gtalk" | "google-talk" => "xmpp".into(),
        "x-apple" | "" => "other".into(),
        o => o.into(),
    }
}

// ---------------------------------------------------------------- writing

fn fold(line: &str, out: &mut String) {
    let mut count = 0;
    for ch in line.chars() {
        let len = ch.len_utf8();
        if count + len > 75 {
            out.push_str("\r\n ");
            count = 1;
        }
        out.push(ch);
        count += len;
    }
    out.push_str("\r\n");
}

/// Writes labeled items: known labels as TYPE parameters, others in an `itemN` group with
/// `X-ABLabel`.
struct Writer {
    out: String,
    item: u32,
}

impl Writer {
    fn line(&mut self, l: &str) {
        fold(l, &mut self.out);
    }

    /// `prop` is the property with its fixed parameters (`EMAIL;TYPE=INTERNET`), `types` the
    /// TYPE values a known label maps to (`None`: use a label line).
    fn labeled(
        &mut self,
        prop: &str,
        types: Option<&[&str]>,
        label: &str,
        pref: bool,
        value: &str,
    ) {
        match types {
            Some(t) => {
                let mut t: Vec<&str> = t.to_vec();
                if pref {
                    t.push("pref");
                }
                let sep = if prop.contains(";TYPE=") {
                    ","
                } else {
                    ";TYPE="
                };
                let params = if t.is_empty() {
                    String::new()
                } else {
                    format!("{sep}{}", t.join(","))
                };
                self.line(&format!("{prop}{params}:{value}"));
            }
            None => {
                self.item += 1;
                let g = format!("item{}", self.item);
                let p = if pref {
                    if prop.contains(";TYPE=") {
                        format!("{prop},pref")
                    } else {
                        format!("{prop};TYPE=pref")
                    }
                } else {
                    prop.to_string()
                };
                self.line(&format!("{g}.{p}:{value}"));
                self.line(&format!("{g}.X-ABLabel:{}", escape(&label_to_ab(label))));
            }
        }
    }
}

fn phone_types(label: &str) -> Option<&'static [&'static str]> {
    Some(match label {
        "" => &[],
        "mobile" => &["CELL"],
        "iphone" => &["IPHONE", "CELL"],
        "home" => &["HOME"],
        "work" => &["WORK"],
        "main" => &["MAIN"],
        "pager" => &["PAGER"],
        "home fax" => &["HOME", "FAX"],
        "work fax" => &["WORK", "FAX"],
        "fax" => &["FAX"],
        "other" => &["OTHER"],
        _ => return None,
    })
}

fn place_types(label: &str) -> Option<&'static [&'static str]> {
    Some(match label {
        "" => &[],
        "home" => &["HOME"],
        "work" => &["WORK"],
        "other" => &["OTHER"],
        _ => return None,
    })
}

/// The first card's content lines Homy doesn't read, to serve them back. Lines grouped with a
/// property Homy reads (its label, Apple's country code…) go with it; other groups are renamed so
/// they can't clash with the `itemN` groups Homy writes. A PHOTO Homy can't read (a URL) is kept
/// unless `has_photo`.
pub fn extras(text: &str, has_photo: bool) -> Vec<String> {
    let lines = unfold(text.trim_start_matches('\u{feff}'));
    let mut card: Vec<(Option<String>, String, String)> = Vec::new();
    let mut inside = false;
    for raw in &lines {
        let Some(l) = parse_line(raw) else { continue };
        match l.name.as_str() {
            "BEGIN" if l.value.eq_ignore_ascii_case("VCARD") => inside = true,
            "END" if l.value.eq_ignore_ascii_case("VCARD") => break,
            _ if inside => card.push((l.group.clone(), l.name.clone(), raw.clone())),
            _ => {}
        }
    }
    let known_groups: HashSet<String> = card
        .iter()
        .filter(|(g, n, _)| g.is_some() && KNOWN.contains(&n.as_str()) && n != "X-ABLABEL")
        .filter_map(|(g, _, _)| g.clone())
        .collect();
    let mut renamed: HashMap<String, String> = HashMap::new();
    let mut out = Vec::new();
    for (group, name, raw) in card {
        let photo_url = name == "PHOTO"
            && !has_photo
            && parse_line(&raw).is_some_and(|l| decode_photo(&l).is_none());
        // A label rides with its group: it stays when the labeled line does.
        let label_of_extra =
            name == "X-ABLABEL" && group.as_ref().is_some_and(|g| !known_groups.contains(g));
        if KNOWN.contains(&name.as_str()) && !photo_url && !label_of_extra {
            continue;
        }
        match group {
            None => out.push(raw),
            Some(g) if known_groups.contains(&g) => {}
            Some(g) => {
                let n = renamed.len() + 1;
                let to = renamed
                    .entry(g)
                    .or_insert_with(|| format!("homyx{n}"))
                    .clone();
                let rest = raw.split_once('.').map(|(_, r)| r).unwrap_or(&raw);
                out.push(format!("{to}.{rest}"));
            }
        }
    }
    out
}

/// The card's text without inline photos (they are kept apart), to store as the raw card.
pub fn without_photo(text: &str) -> String {
    let mut out = String::new();
    for raw in unfold(text.trim_start_matches('\u{feff}')) {
        let keep = parse_line(&raw).is_none_or(|l| l.name != "PHOTO" || decode_photo(&l).is_none());
        if keep {
            out.push_str(&raw);
            out.push_str("\r\n");
        }
    }
    out
}

/// One card, with the `extras` a client sent before END.
pub fn write_one(card: &Card, extras: &[String]) -> String {
    let mut text = write(std::slice::from_ref(card));
    if !extras.is_empty() && text.ends_with("END:VCARD\r\n") {
        text.truncate(text.len() - "END:VCARD\r\n".len());
        for e in extras {
            fold(e, &mut text);
        }
        text.push_str("END:VCARD\r\n");
    }
    text
}

/// An Apple group card: its name, UID and members, with the other lines the client sent.
pub fn write_group(raw: &str, uid: &str, name: &str, members: &[String]) -> String {
    let mut out = String::new();
    for l in [
        "BEGIN:VCARD".to_string(),
        "VERSION:3.0".into(),
        "PRODID:-//Homy//Contacts//EN".into(),
        format!("UID:{uid}"),
        format!("FN:{}", escape(name)),
        format!("N:{};;;;", escape(name)),
        "X-ADDRESSBOOKSERVER-KIND:group".into(),
    ] {
        fold(&l, &mut out);
    }
    for e in extras(raw, true) {
        fold(&e, &mut out);
    }
    for m in members {
        fold(
            &format!("X-ADDRESSBOOKSERVER-MEMBER:urn:uuid:{m}"),
            &mut out,
        );
    }
    out.push_str("END:VCARD\r\n");
    out
}

/// Write cards as vCard 3.0.
pub fn write(cards: &[Card]) -> String {
    let mut w = Writer {
        out: String::new(),
        item: 0,
    };
    for c in cards {
        w.item = 0;
        w.line("BEGIN:VCARD");
        w.line("VERSION:3.0");
        w.line("PRODID:-//Homy//Contacts//EN");
        w.line(&format!("UID:{}", c.uid));
        w.line(&format!("FN:{}", escape(&c.name)));
        let structured = [
            &c.family_name,
            &c.given_name,
            &c.middle_name,
            &c.prefix,
            &c.suffix,
        ]
        .iter()
        .any(|s| !s.trim().is_empty());
        if structured {
            w.line(&format!(
                "N:{};{};{};{};{}",
                escape(&c.family_name),
                escape(&c.given_name),
                escape(&c.middle_name),
                escape(&c.prefix),
                escape(&c.suffix)
            ));
        } else if c.organization_kind {
            w.line("N:;;;;");
        } else {
            // Best effort: the last word is the family name.
            let (given, family) = match c.name.trim().rsplit_once(' ') {
                Some((g, f)) => (g, f),
                None => ("", c.name.trim()),
            };
            w.line(&format!("N:{};{};;;", escape(family), escape(given)));
        }
        if !c.nickname.is_empty() {
            w.line(&format!("NICKNAME:{}", escape(&c.nickname)));
        }
        if !c.phonetic_given.is_empty() {
            w.line(&format!(
                "X-PHONETIC-FIRST-NAME:{}",
                escape(&c.phonetic_given)
            ));
        }
        if !c.phonetic_family.is_empty() {
            w.line(&format!(
                "X-PHONETIC-LAST-NAME:{}",
                escape(&c.phonetic_family)
            ));
        }
        let org = if c.organization_kind && c.organization.is_empty() {
            &c.name
        } else {
            &c.organization
        };
        if !org.is_empty() || !c.department.is_empty() {
            let mut v = escape(org);
            if !c.department.is_empty() {
                v = format!("{v};{}", escape(&c.department));
            }
            w.line(&format!("ORG:{v}"));
        }
        if c.organization_kind {
            w.line("X-ABShowAs:COMPANY");
        }
        if !c.job_title.is_empty() {
            w.line(&format!("TITLE:{}", escape(&c.job_title)));
        }
        for (i, e) in c.emails.iter().enumerate() {
            w.labeled(
                "EMAIL;TYPE=INTERNET",
                place_types(&e.label),
                &e.label,
                i == 0 && c.emails.len() > 1,
                &escape(&e.value),
            );
        }
        for (i, p) in c.phones.iter().enumerate() {
            w.labeled(
                "TEL",
                phone_types(&p.label),
                &p.label,
                i == 0 && c.phones.len() > 1,
                &escape(&p.value),
            );
        }
        for (i, a) in c.addresses.iter().enumerate() {
            let v = format!(
                ";;{};{};{};{};{}",
                escape(&a.street),
                escape(&a.locality),
                escape(&a.region),
                escape(&a.postal_code),
                escape(&a.country)
            );
            w.labeled(
                "ADR",
                place_types(&a.label),
                &a.label,
                i == 0 && c.addresses.len() > 1,
                &v,
            );
        }
        for u in &c.urls {
            let types = match u.label.as_str() {
                "homepage" => None,
                l => place_types(l),
            };
            w.labeled("URL", types, &u.label, false, &escape(&u.value));
        }
        for p in &c.profiles {
            if SOCIAL.contains(&p.service.as_str()) {
                let t = if p.service == "x" {
                    "twitter"
                } else {
                    &p.service
                };
                w.line(&format!(
                    "X-SOCIALPROFILE;TYPE={t};x-user={}:{}",
                    escape(&p.value),
                    escape(&p.value)
                ));
            } else {
                let scheme = match p.service.as_str() {
                    "other" | "" => "x-apple".to_string(),
                    s => s.replace(' ', "-"),
                };
                let prop = format!("IMPP;X-SERVICE-TYPE={}", escape(&p.service));
                w.labeled(
                    &prop,
                    place_types(&p.label),
                    &p.label,
                    false,
                    &format!("{scheme}:{}", escape(&p.value)),
                );
            }
        }
        for r in &c.related {
            w.labeled(
                "X-ABRELATEDNAMES",
                if r.label.is_empty() { Some(&[]) } else { None },
                &r.label,
                false,
                &escape(&r.name),
            );
        }
        for d in &c.dates {
            let label = d.label.as_str();
            let types: Option<&[&str]> = if d.label.is_empty() { Some(&[]) } else { None };
            w.labeled("X-ABDATE", types, label, false, &format_date(d.date));
        }
        if let Some(b) = c.birthday {
            w.line(&format!("BDAY:{}", format_date(b)));
        }
        if !c.notes.is_empty() {
            w.line(&format!("NOTE:{}", escape(&c.notes)));
        }
        if !c.tags.is_empty() {
            let tags: Vec<String> = c.tags.iter().map(|t| escape(t)).collect();
            w.line(&format!("CATEGORIES:{}", tags.join(",")));
        }
        if let Some(p) = &c.photo {
            w.line(&format!(
                "PHOTO;ENCODING=b;TYPE=JPEG:{}",
                STANDARD.encode(p)
            ));
        }
        w.line("END:VCARD");
    }
    w.out
}

#[cfg(test)]
mod tests {
    use super::*;

    const VCF: &str = "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Favre;Anne;;Dr;\r\nFN:Dr Anne Favre\r\n\
ORG:Cabinet dentaire;Lausanne\r\nitem1.EMAIL;type=INTERNET;type=pref:anne@favre\r\n .ch\r\n\
TEL;type=CELL:+41 79 123 45 67\r\nTEL;type=WORK:+41 21 555 00 00\r\n\
ADR;type=WORK:;;Av. de la Gare 1;Lausanne;VD;1003;Suisse\r\nBDAY:1975-06-02\r\n\
NOTE:Contrôle\\, chaque année\\nApporter carte\r\nCATEGORIES:santé,famille\r\nPHOTO;ENCODING=b:AAAA\r\n\
UID:abc-1\r\nEND:VCARD\r\nBEGIN:VCARD\r\nVERSION:4.0\r\nKIND:org\r\nFN:Swisscom\r\nBDAY:--0314\r\nEND:VCARD\r\n\
BEGIN:VCARD\r\nVERSION:3.0\r\nN:Martin;Jules;;;\r\nEND:VCARD\r\n";

    #[test]
    fn reads_cards() {
        let c = parse(VCF).unwrap();
        assert_eq!(c.len(), 3);
        assert_eq!(c[0].name, "Dr Anne Favre");
        assert_eq!(c[0].prefix, "Dr");
        assert_eq!(c[0].given_name, "Anne");
        assert_eq!(c[0].family_name, "Favre");
        assert_eq!(c[0].organization, "Cabinet dentaire");
        assert_eq!(c[0].department, "Lausanne");
        assert_eq!(c[0].emails[0].value, "anne@favre.ch");
        assert_eq!(c[0].phones.len(), 2);
        assert_eq!(c[0].phones[0].label, "mobile");
        assert_eq!(c[0].phones[1].label, "work");
        assert_eq!(c[0].addresses[0].street, "Av. de la Gare 1");
        assert_eq!(c[0].addresses[0].postal_code, "1003");
        assert_eq!(c[0].addresses[0].label, "work");
        assert_eq!(c[0].birthday, NaiveDate::from_ymd_opt(1975, 6, 2));
        assert_eq!(c[0].notes, "Contrôle, chaque année\nApporter carte");
        assert_eq!(c[0].tags, ["santé", "famille"]);
        assert_eq!(c[0].uid, "abc-1");
        assert_eq!(c[0].photo.as_deref(), Some(&[0u8, 0, 0][..]));
        assert!(c[1].organization_kind);
        assert_eq!(c[1].birthday, NaiveDate::from_ymd_opt(NO_YEAR, 3, 14));
        assert_eq!(c[2].name, "Jules Martin");
    }

    /// As Apple Contacts exports it.
    const APPLE: &str = "BEGIN:VCARD\r\nVERSION:3.0\r\nPRODID:-//Apple Inc.//macOS 15.0//EN\r\n\
N:Muster;Hans;Peter;;\r\nFN:Hans Peter Muster\r\nNICKNAME:Hänsu\r\n\
X-PHONETIC-FIRST-NAME:Hanss\r\nORG:Muster AG;Einkauf\r\nTITLE:Chef\r\n\
item1.EMAIL;type=INTERNET;type=pref:hans@muster.ch\r\nitem1.X-ABLabel:_$!<Other>!$_\r\n\
TEL;type=IPHONE;type=CELL;type=VOICE;type=pref:+41 79 000 00 00\r\n\
item2.TEL:+41 21 111 11 11\r\nitem2.X-ABLabel:Cabinet\r\n\
item3.ADR;type=HOME;type=pref:;;Rue du Lac 3;Vevey;VD;1800;Suisse\r\nitem3.X-ABADR:ch\r\n\
item4.URL;type=pref:https://muster.ch\r\nitem4.X-ABLabel:_$!<HomePage>!$_\r\n\
item5.X-ABDATE;type=pref:2010-06-15\r\nitem5.X-ABLabel:_$!<Anniversary>!$_\r\n\
item6.X-ABRELATEDNAMES;type=pref:Anna Muster\r\nitem6.X-ABLabel:_$!<Spouse>!$_\r\n\
IMPP;X-SERVICE-TYPE=Skype;type=HOME;type=pref:skype:hans.muster\r\n\
X-SOCIALPROFILE;type=twitter;x-user=hansm:x-apple:hansm\r\n\
BDAY;X-APPLE-OMIT-YEAR=1604:1604-02-29\r\nEND:VCARD\r\n";

    #[test]
    fn reads_apple() {
        let c = &parse(APPLE).unwrap()[0];
        assert_eq!(c.middle_name, "Peter");
        assert_eq!(c.nickname, "Hänsu");
        assert_eq!(c.phonetic_given, "Hanss");
        assert_eq!(c.department, "Einkauf");
        assert_eq!(c.job_title, "Chef");
        assert_eq!(c.emails[0].label, "other");
        assert_eq!(c.phones[0].label, "iphone");
        assert_eq!(
            c.phones[1],
            Labeled {
                label: "Cabinet".into(),
                value: "+41 21 111 11 11".into()
            }
        );
        assert_eq!(c.addresses[0].locality, "Vevey");
        assert_eq!(c.urls[0].label, "homepage");
        assert_eq!(c.dates[0].label, "anniversary");
        assert_eq!(c.related[0].label, "spouse");
        assert_eq!(c.related[0].name, "Anna Muster");
        assert_eq!(c.profiles[0].service, "skype");
        assert_eq!(c.profiles[0].value, "hans.muster");
        assert_eq!(c.profiles[1].service, "x");
        assert_eq!(c.profiles[1].value, "hansm");
        assert_eq!(c.birthday, NaiveDate::from_ymd_opt(NO_YEAR, 2, 29));
    }

    /// As Google Contacts exports it (vCard 3.0, custom labels through X-ABLabel too).
    const GOOGLE: &str = "BEGIN:VCARD\nVERSION:3.0\nFN:Léa Rossi\nN:Rossi;Léa;;;\n\
EMAIL;TYPE=INTERNET;TYPE=HOME:lea@example.com\nTEL;TYPE=CELL:079 222 33 44\n\
item1.TEL:021 333 44 55\nitem1.X-ABLabel:Grand-maman\nCATEGORIES:myContacts,Famille\nEND:VCARD\n";

    /// As Outlook writes it (vCard 2.1-style bare types, data URI photo from v4 tools).
    const OUTLOOK: &str = "BEGIN:VCARD\r\nVERSION:4.0\r\nN:Keller;Tom\r\nFN:Tom Keller\r\n\
TEL;TYPE=work,voice;PREF=1:+41 44 000 00 00\r\nTEL;TYPE=cell:+41 78 000 00 00\r\n\
EMAIL;TYPE=work:tom@keller.ch\r\nANNIVERSARY:20150501\r\nRELATED;TYPE=child;VALUE=text:Mia\r\n\
PHOTO:data:image/png;base64,iVBORw0KGgo=\r\nEND:VCARD\r\n";

    #[test]
    fn reads_google_and_outlook() {
        let g = &parse(GOOGLE).unwrap()[0];
        assert_eq!(g.emails[0].label, "home");
        assert_eq!(g.phones[1].label, "Grand-maman");
        assert_eq!(g.tags, ["myContacts", "Famille"]);
        let o = &parse(OUTLOOK).unwrap()[0];
        assert_eq!(o.phones[0].label, "work");
        assert_eq!(o.phones[1].label, "mobile");
        assert_eq!(
            o.dates[0].date,
            NaiveDate::from_ymd_opt(2015, 5, 1).unwrap()
        );
        assert_eq!(o.related[0].label, "child");
        assert_eq!(
            o.photo.as_deref().map(|p| &p[..4]),
            Some(&[0x89, b'P', b'N', b'G'][..])
        );
    }

    #[test]
    fn round_trips() {
        for text in [VCF, APPLE, GOOGLE, OUTLOOK] {
            let cards = parse(text).unwrap();
            let back = parse(&write(&cards)).unwrap();
            assert_eq!(back.len(), cards.len());
            for (a, b) in cards.iter().zip(&back) {
                assert_eq!(a.name, b.name);
                assert_eq!(a.family_name, b.family_name);
                assert_eq!(a.emails, b.emails);
                assert_eq!(a.phones, b.phones);
                assert_eq!(a.addresses, b.addresses);
                assert_eq!(a.urls, b.urls);
                assert_eq!(a.profiles, b.profiles);
                assert_eq!(a.related, b.related);
                assert_eq!(a.dates, b.dates);
                assert_eq!(a.notes, b.notes);
                assert_eq!(a.tags, b.tags);
                assert_eq!(a.birthday, b.birthday);
                assert_eq!(a.photo, b.photo);
                assert_eq!(a.organization_kind, b.organization_kind);
                assert_eq!(a.department, b.department);
            }
        }
        assert!(parse("nope").is_err());
    }

    #[test]
    fn keeps_what_it_does_not_read() {
        let raw = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:u1\r\nFN:Anne\r\nX-PHONETIC-ORG:Ka\r\n\
item1.TEL:+41 1\r\nitem1.X-ABLabel:Chalet\r\nitem2.X-FOO:bar\r\nitem2.X-ABLabel:Thing\r\n\
PHOTO;VALUE=uri:https://example.org/a.jpg\r\nPHOTO;ENCODING=b:AAAA\r\nEND:VCARD\r\n";
        let kept = extras(raw, false);
        assert_eq!(
            kept,
            [
                "X-PHONETIC-ORG:Ka",
                "homyx1.X-FOO:bar",
                "homyx1.X-ABLabel:Thing",
                "PHOTO;VALUE=uri:https://example.org/a.jpg"
            ]
        );
        assert_eq!(
            extras(raw, true).len(),
            3,
            "a photo Homy has replaces the URL"
        );
        assert!(!without_photo(raw).contains("AAAA"));
        assert!(without_photo(raw).contains("example.org/a.jpg"));

        let card = &parse(raw).unwrap()[0];
        let out = write_one(card, &kept);
        assert!(out.contains("UID:u1\r\n") && out.contains("X-PHONETIC-ORG:Ka\r\n"));
        assert!(out.ends_with(
            "homyx1.X-ABLabel:Thing\r\nPHOTO;VALUE=uri:https://example.org/a.jpg\r\nEND:VCARD\r\n"
        ));
        let back = &parse(&out).unwrap()[0];
        assert_eq!(back.phones, card.phones);
        assert_eq!(extras(&out, false), kept, "stable across round trips");
    }

    #[test]
    fn reads_and_writes_groups() {
        let apple = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:g1\r\nFN:Sport\r\nN:Sport;;;;\r\n\
X-ADDRESSBOOKSERVER-KIND:group\r\nX-ADDRESSBOOKSERVER-MEMBER:urn:uuid:a\r\n\
X-ADDRESSBOOKSERVER-MEMBER:urn:uuid:b\r\nEND:VCARD\r\n";
        let g = &parse(apple).unwrap()[0];
        assert!(g.group);
        assert_eq!(g.name, "Sport");
        assert_eq!(g.members, ["a", "b"]);
        let v4 = "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:g2\r\nFN:Club\r\nKIND:group\r\nMEMBER:urn:uuid:c\r\nEND:VCARD\r\n";
        let g2 = &parse(v4).unwrap()[0];
        assert!(g2.group);
        assert_eq!(g2.members, ["c"]);

        let out = write_group(apple, "g1", "Sport & co", &["b".into(), "d".into()]);
        let back = &parse(&out).unwrap()[0];
        assert_eq!(back.name, "Sport & co");
        assert_eq!(back.members, ["b", "d"]);
        assert_eq!(out.matches("X-ADDRESSBOOKSERVER-KIND").count(), 1);

        // A card without a name is named after its email, then its phone.
        let nameless = "BEGIN:VCARD\r\nVERSION:3.0\r\nEMAIL:x@y.ch\r\nEND:VCARD\r\n";
        assert_eq!(parse(nameless).unwrap()[0].name, "x@y.ch");
    }
}
