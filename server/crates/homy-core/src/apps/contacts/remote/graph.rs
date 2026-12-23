//! Microsoft contacts over Graph: contact folders are the address books, and each contact maps
//! to a vCard and back. Fields Graph can't hold stay in Homy.

use chrono::NaiveDate;
use serde_json::{Value, json};

use super::{RemoteBook, RemoteCard};
use crate::calendar::providers::{Endpoints, RemoteError};
use crate::connections::oauth::urlencoding;
use crate::contacts::vcard::{self, Card, ContactProfile, Labeled, PostalAddress, Related};

/// The member's main contacts folder.
pub const DEFAULT: &str = "default";

async fn send(req: reqwest::RequestBuilder) -> Result<Option<Value>, RemoteError> {
    let resp = req.send().await?;
    let status = resp.status();
    match status.as_u16() {
        401 => return Err(RemoteError::Auth),
        403 => return Err(RemoteError::Forbidden),
        412 | 409 => return Err(RemoteError::Precondition),
        404 => return Ok(None),
        _ => {}
    }
    if !status.is_success() {
        return Err(RemoteError::Other(format!("Microsoft answered {status}")));
    }
    if status.as_u16() == 204 {
        return Ok(Some(Value::Null));
    }
    resp.json()
        .await
        .map(Some)
        .map_err(|e| RemoteError::Other(format!("unexpected answer from Microsoft: {e}")))
}

/// Follow `@odata.nextLink` pages.
async fn all(http: &reqwest::Client, url: String, token: &str) -> Result<Vec<Value>, RemoteError> {
    let mut out = Vec::new();
    let mut next = Some(url);
    while let Some(u) = next.take() {
        let page = send(http.get(&u).bearer_auth(token))
            .await?
            .unwrap_or_default();
        if let Some(items) = page["value"].as_array() {
            out.extend(items.iter().cloned());
        }
        next = page["@odata.nextLink"].as_str().map(str::to_string);
    }
    Ok(out)
}

fn contacts_url(ep: &Endpoints, folder: &str) -> String {
    if folder == DEFAULT {
        format!("{}/me/contacts", ep.graph)
    } else {
        format!(
            "{}/me/contactFolders/{}/contacts",
            ep.graph,
            urlencoding(folder)
        )
    }
}

/// The main folder and the member's other contact folders.
pub async fn folders(
    http: &reqwest::Client,
    ep: &Endpoints,
    token: &str,
) -> Result<Vec<RemoteBook>, RemoteError> {
    let mut out = vec![RemoteBook {
        remote_id: DEFAULT.into(),
        name: "Contacts".into(),
        writable: true,
    }];
    for f in all(http, format!("{}/me/contactFolders", ep.graph), token).await? {
        if let Some(id) = f["id"].as_str() {
            out.push(RemoteBook {
                remote_id: id.to_string(),
                name: f["displayName"].as_str().unwrap_or("Contacts").to_string(),
                writable: true,
            });
        }
    }
    Ok(out)
}

/// Every contact of a folder, as cards (the id is the href, the change key the ETag).
pub async fn list(
    http: &reqwest::Client,
    ep: &Endpoints,
    token: &str,
    folder: &str,
) -> Result<Vec<RemoteCard>, RemoteError> {
    let url = format!("{}?$top=100", contacts_url(ep, folder));
    Ok(all(http, url, token)
        .await?
        .iter()
        .filter_map(|c| {
            let id = c["id"].as_str()?;
            Some(RemoteCard {
                href: id.to_string(),
                etag: c["changeKey"].as_str().map(str::to_string),
                vcard: vcard::write_one(&to_card(c), &[]),
            })
        })
        .collect())
}

/// Create (no `id`) or change a contact from a vCard; its id and change key.
pub async fn put(
    http: &reqwest::Client,
    ep: &Endpoints,
    token: &str,
    folder: &str,
    id: Option<&str>,
    text: &str,
) -> Result<(String, Option<String>), RemoteError> {
    let card = vcard::parse(text)
        .map_err(RemoteError::Other)?
        .into_iter()
        .next()
        .ok_or_else(|| RemoteError::Other("empty card".into()))?;
    let body = to_graph(&card);
    let req = match id {
        Some(id) => http.patch(format!("{}/me/contacts/{}", ep.graph, urlencoding(id))),
        None => http.post(contacts_url(ep, folder)),
    };
    let r = send(req.bearer_auth(token).json(&body))
        .await?
        .ok_or(RemoteError::Precondition)?;
    let new_id = r["id"]
        .as_str()
        .map(str::to_string)
        .or(id.map(str::to_string));
    Ok((
        new_id.ok_or_else(|| RemoteError::Other("Microsoft returned no id".into()))?,
        r["changeKey"].as_str().map(str::to_string),
    ))
}

pub async fn delete(
    http: &reqwest::Client,
    ep: &Endpoints,
    token: &str,
    id: &str,
) -> Result<(), RemoteError> {
    send(
        http.delete(format!("{}/me/contacts/{}", ep.graph, urlencoding(id)))
            .bearer_auth(token),
    )
    .await?;
    Ok(())
}

// ---------------------------------------------------------------- Graph JSON <-> vCard

fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").trim().to_string()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(s)
                .filter(|x| !x.is_empty())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
}

fn address(label: &str, a: &Value) -> Option<PostalAddress> {
    let p = PostalAddress {
        label: label.into(),
        street: s(&a["street"]),
        locality: s(&a["city"]),
        region: s(&a["state"]),
        postal_code: s(&a["postalCode"]),
        country: s(&a["countryOrRegion"]),
    };
    (!p.is_empty()).then_some(p)
}

fn labeled(label: &str, value: String) -> Labeled {
    Labeled {
        label: label.into(),
        value,
    }
}

/// A Graph contact as a card. The id is the card's UID.
pub fn to_card(c: &Value) -> Card {
    let mut card = Card {
        uid: s(&c["id"]),
        name: s(&c["displayName"]),
        prefix: s(&c["title"]),
        given_name: s(&c["givenName"]),
        middle_name: s(&c["middleName"]),
        family_name: s(&c["surname"]),
        suffix: s(&c["generation"]),
        nickname: s(&c["nickName"]),
        phonetic_given: s(&c["yomiGivenName"]),
        phonetic_family: s(&c["yomiSurname"]),
        organization: s(&c["companyName"]),
        department: s(&c["department"]),
        job_title: s(&c["jobTitle"]),
        notes: s(&c["personalNotes"]),
        tags: strings(&c["categories"]),
        ..Card::default()
    };
    if card.name.is_empty() {
        card.name = [&card.given_name, &card.family_name]
            .iter()
            .filter(|x| !x.is_empty())
            .map(|x| x.as_str())
            .collect::<Vec<_>>()
            .join(" ");
    }
    if let Some(list) = c["emailAddresses"].as_array() {
        for e in list {
            let a = s(&e["address"]);
            if !a.is_empty() {
                card.emails.push(labeled("", a));
            }
        }
    }
    let mobile = s(&c["mobilePhone"]);
    if !mobile.is_empty() {
        card.phones.push(labeled("mobile", mobile));
    }
    for p in strings(&c["homePhones"]) {
        card.phones.push(labeled("home", p));
    }
    for p in strings(&c["businessPhones"]) {
        card.phones.push(labeled("work", p));
    }
    for (label, key) in [
        ("home", "homeAddress"),
        ("work", "businessAddress"),
        ("other", "otherAddress"),
    ] {
        if let Some(a) = address(label, &c[key]) {
            card.addresses.push(a);
        }
    }
    let home_page = s(&c["businessHomePage"]);
    if !home_page.is_empty() {
        card.urls.push(labeled("homepage", home_page));
    }
    for im in strings(&c["imAddresses"]) {
        card.profiles.push(ContactProfile {
            label: String::new(),
            service: "im".into(),
            value: im,
        });
    }
    let spouse = s(&c["spouseName"]);
    if !spouse.is_empty() {
        card.related.push(Related {
            label: "spouse".into(),
            name: spouse,
            contact_id: None,
        });
    }
    for child in strings(&c["children"]) {
        card.related.push(Related {
            label: "child".into(),
            name: child,
            contact_id: None,
        });
    }
    card.birthday = c["birthday"]
        .as_str()
        .and_then(|b| b.get(..10))
        .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());
    card
}

fn graph_address(a: Option<&PostalAddress>) -> Value {
    match a {
        Some(a) => json!({
            "street": a.street,
            "city": a.locality,
            "state": a.region,
            "postalCode": a.postal_code,
            "countryOrRegion": a.country,
        }),
        None => json!({}),
    }
}

/// A card as a Graph contact. Every field it maps is set, so that a cleared one is cleared at
/// Microsoft too.
pub fn to_graph(card: &Card) -> Value {
    let is = |l: &Labeled, k: &str| l.label.eq_ignore_ascii_case(k);
    let mobile = card
        .phones
        .iter()
        .find(|p| is(p, "mobile") || is(p, "iphone"))
        .map(|p| p.value.clone());
    let business: Vec<&str> = card
        .phones
        .iter()
        .filter(|p| p.label.to_ascii_lowercase().starts_with("work"))
        .map(|p| p.value.as_str())
        .collect();
    let home: Vec<&str> = card
        .phones
        .iter()
        .filter(|p| {
            Some(&p.value) != mobile.as_ref() && !p.label.to_ascii_lowercase().starts_with("work")
        })
        .map(|p| p.value.as_str())
        .collect();
    let addr = |k: &str| {
        card.addresses
            .iter()
            .find(|a| a.label.eq_ignore_ascii_case(k))
    };
    let home_addr = addr("home").or_else(|| {
        card.addresses
            .iter()
            .find(|a| !["work", "other"].contains(&a.label.to_ascii_lowercase().as_str()))
    });
    let related = |k: &str| {
        card.related
            .iter()
            .filter(|r| r.label.eq_ignore_ascii_case(k))
            .map(|r| r.name.clone())
            .collect::<Vec<_>>()
    };
    json!({
        "displayName": card.name,
        "title": card.prefix,
        "givenName": card.given_name,
        "middleName": card.middle_name,
        "surname": card.family_name,
        "generation": card.suffix,
        "nickName": card.nickname,
        "yomiGivenName": card.phonetic_given,
        "yomiSurname": card.phonetic_family,
        "companyName": card.organization,
        "department": card.department,
        "jobTitle": card.job_title,
        "personalNotes": card.notes,
        "categories": card.tags,
        "emailAddresses": card.emails.iter().take(3)
            .map(|e| json!({"address": e.value, "name": card.name}))
            .collect::<Vec<_>>(),
        "mobilePhone": mobile,
        "businessPhones": business,
        "homePhones": home,
        "homeAddress": graph_address(home_addr),
        "businessAddress": graph_address(addr("work")),
        "otherAddress": graph_address(addr("other")),
        "businessHomePage": card.urls.first().map(|u| u.value.clone()),
        "imAddresses": card.profiles.iter().map(|p| p.value.clone()).collect::<Vec<_>>(),
        "spouseName": related("spouse").into_iter().next().unwrap_or_default(),
        "children": related("child"),
        "birthday": card.birthday.map(|b| format!("{b}T00:00:00Z")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_contacts_round_trip_through_cards() {
        let g = json!({
            "id": "AAMk1",
            "changeKey": "ck1",
            "displayName": "Ana Keller",
            "givenName": "Ana",
            "surname": "Keller",
            "companyName": "Migros",
            "jobTitle": "Buyer",
            "emailAddresses": [{"address": "ana@example.com", "name": "Ana"}],
            "mobilePhone": "+41 79 123 45 67",
            "businessPhones": ["+41 44 000 00 00"],
            "homePhones": [],
            "homeAddress": {"street": "Bahnhofstrasse 1", "city": "Zürich", "postalCode": "8001",
                            "countryOrRegion": "Switzerland"},
            "businessAddress": {},
            "birthday": "1990-05-04T00:00:00Z",
            "personalNotes": "Met at school",
            "categories": ["Friends"],
            "spouseName": "Luc",
            "children": ["Mia"],
        });
        let card = to_card(&g);
        assert_eq!(card.uid, "AAMk1");
        assert_eq!(card.name, "Ana Keller");
        assert_eq!(card.phones[0], labeled("mobile", "+41 79 123 45 67".into()));
        assert_eq!(card.phones[1].label, "work");
        assert_eq!(card.addresses.len(), 1);
        assert_eq!(card.addresses[0].locality, "Zürich");
        assert_eq!(card.birthday, NaiveDate::from_ymd_opt(1990, 5, 4));
        assert_eq!(card.related.len(), 2);

        // Through vCard text and back to Graph.
        let text = vcard::write_one(&card, &[]);
        let again = vcard::parse(&text).unwrap().remove(0);
        let back = to_graph(&again);
        assert_eq!(back["givenName"], "Ana");
        assert_eq!(back["companyName"], "Migros");
        assert_eq!(back["mobilePhone"], "+41 79 123 45 67");
        assert_eq!(back["businessPhones"], json!(["+41 44 000 00 00"]));
        assert_eq!(back["homePhones"], json!([]));
        assert_eq!(back["emailAddresses"][0]["address"], "ana@example.com");
        assert_eq!(back["homeAddress"]["city"], "Zürich");
        assert_eq!(back["businessAddress"], json!({}));
        assert_eq!(back["birthday"], "1990-05-04T00:00:00Z");
        assert_eq!(back["categories"], json!(["Friends"]));
        assert_eq!(back["spouseName"], "Luc");
        assert_eq!(back["children"], json!(["Mia"]));
    }

    #[test]
    fn a_cleared_field_is_sent_empty() {
        let card = Card {
            name: "Bo".into(),
            ..Card::default()
        };
        let g = to_graph(&card);
        assert_eq!(g["mobilePhone"], Value::Null);
        assert_eq!(g["emailAddresses"], json!([]));
        assert_eq!(g["birthday"], Value::Null);
    }
}
