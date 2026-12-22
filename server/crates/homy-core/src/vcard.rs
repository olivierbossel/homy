//! Minimal vCard 3.0/4.0 reading and vCard 3.0 writing. Pure functions.

use chrono::NaiveDate;

/// Year used for birthdays without a year (Apple's convention).
pub const NO_YEAR: i32 = 1604;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Card {
    pub uid: String,
    pub organization_kind: bool,
    pub name: String,
    pub organization: String,
    pub emails: Vec<String>,
    pub phones: Vec<String>,
    pub address: String,
    pub birthday: Option<NaiveDate>,
    pub notes: String,
    pub tags: Vec<String>,
}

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
    split_unescape(s, '\u{0}').concat()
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

/// Read every VCARD in `text`.
pub fn parse(text: &str) -> Result<Vec<Card>, String> {
    let lines = unfold(text.trim_start_matches('\u{feff}'));
    if !lines.iter().any(|l| l.eq_ignore_ascii_case("BEGIN:VCARD")) {
        return Err("not a vCard file".into());
    }
    let mut out = Vec::new();
    let mut cur: Option<(Card, Option<String>)> = None; // card + N fallback
    for line in &lines {
        let Some((head, value)) = line.split_once(':') else {
            continue;
        };
        let name = head.split(';').next().unwrap_or_default();
        // Strip a group prefix such as `item1.EMAIL`.
        let name = name.rsplit('.').next().unwrap_or(name).to_ascii_uppercase();
        match (name.as_str(), value) {
            ("BEGIN", v) if v.eq_ignore_ascii_case("VCARD") => cur = Some((Card::default(), None)),
            ("END", v) if v.eq_ignore_ascii_case("VCARD") => {
                if let Some((mut c, n)) = cur.take() {
                    if c.name.trim().is_empty() {
                        c.name = n.unwrap_or_default();
                    }
                    if c.name.trim().is_empty() {
                        c.name = c.organization.clone();
                    }
                    if !c.name.trim().is_empty() {
                        out.push(c);
                    }
                }
            }
            _ => {
                let Some((c, n)) = cur.as_mut() else { continue };
                match name.as_str() {
                    "FN" => c.name = unescape(value).trim().to_string(),
                    "N" => {
                        let p = split_unescape(value, ';');
                        let get = |i: usize| p.get(i).map(|s| s.trim()).unwrap_or_default();
                        let full = [get(3), get(1), get(2), get(0), get(4)]
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join(" ");
                        *n = Some(full);
                    }
                    "ORG" => {
                        c.organization = split_unescape(value, ';')
                            .into_iter()
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join(", ")
                    }
                    "EMAIL" => {
                        let e = unescape(value).trim().to_string();
                        if !e.is_empty() && !c.emails.contains(&e) {
                            c.emails.push(e);
                        }
                    }
                    "TEL" => {
                        let t = unescape(value)
                            .trim()
                            .trim_start_matches("tel:")
                            .to_string();
                        if !t.is_empty() && !c.phones.contains(&t) {
                            c.phones.push(t);
                        }
                    }
                    "ADR" if c.address.is_empty() => {
                        // PO box; extended; street; locality; region; code; country
                        let p = split_unescape(value, ';');
                        let get = |i: usize| p.get(i).map(|s| s.trim()).unwrap_or_default();
                        let city = [get(5), get(3)]
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join(" ");
                        c.address = [get(0), get(1), get(2), &city, get(4), get(6)]
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join("\n");
                    }
                    "BDAY" => c.birthday = parse_birthday(value),
                    "NOTE" => c.notes = unescape(value).trim().to_string(),
                    "CATEGORIES" => {
                        c.tags = split_unescape(value, ',')
                            .into_iter()
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect()
                    }
                    "UID" => c.uid = value.trim().trim_start_matches("urn:uuid:").to_string(),
                    "KIND" => c.organization_kind = value.trim().eq_ignore_ascii_case("org"),
                    "X-ABSHOWAS" => {
                        c.organization_kind |= value.trim().eq_ignore_ascii_case("COMPANY")
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(out)
}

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

/// Write cards as vCard 3.0.
pub fn write(cards: &[Card]) -> String {
    let mut out = String::new();
    for c in cards {
        fold("BEGIN:VCARD", &mut out);
        fold("VERSION:3.0", &mut out);
        fold(&format!("UID:{}", c.uid), &mut out);
        fold(&format!("FN:{}", escape(&c.name)), &mut out);
        if c.organization_kind {
            fold(&format!("N:{};;;;", escape(&c.name)), &mut out);
            fold(&format!("ORG:{}", escape(&c.name)), &mut out);
            fold("X-ABShowAs:COMPANY", &mut out);
        } else {
            // Best effort: last word is the family name.
            let (given, family) = match c.name.trim().rsplit_once(' ') {
                Some((g, f)) => (g, f),
                None => ("", c.name.trim()),
            };
            fold(
                &format!("N:{};{};;;", escape(family), escape(given)),
                &mut out,
            );
            if !c.organization.is_empty() {
                fold(&format!("ORG:{}", escape(&c.organization)), &mut out);
            }
        }
        for e in &c.emails {
            fold(&format!("EMAIL;TYPE=INTERNET:{}", escape(e)), &mut out);
        }
        for p in &c.phones {
            fold(&format!("TEL:{}", escape(p)), &mut out);
        }
        if !c.address.is_empty() {
            // Keep the free-form address in the street field.
            fold(&format!("ADR:;;{};;;;", escape(&c.address)), &mut out);
        }
        if let Some(b) = c.birthday {
            if chrono::Datelike::year(&b) == NO_YEAR {
                fold(&format!("BDAY:--{}", b.format("%m%d")), &mut out);
            } else {
                fold(&format!("BDAY:{}", b.format("%Y-%m-%d")), &mut out);
            }
        }
        if !c.notes.is_empty() {
            fold(&format!("NOTE:{}", escape(&c.notes)), &mut out);
        }
        if !c.tags.is_empty() {
            let tags: Vec<String> = c.tags.iter().map(|t| escape(t)).collect();
            fold(&format!("CATEGORIES:{}", tags.join(",")), &mut out);
        }
        fold("END:VCARD", &mut out);
    }
    out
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
        assert_eq!(c[0].organization, "Cabinet dentaire, Lausanne");
        assert_eq!(c[0].emails, ["anne@favre.ch"]);
        assert_eq!(c[0].phones.len(), 2);
        assert_eq!(c[0].address, "Av. de la Gare 1\n1003 Lausanne\nVD\nSuisse");
        assert_eq!(c[0].birthday, NaiveDate::from_ymd_opt(1975, 6, 2));
        assert_eq!(c[0].notes, "Contrôle, chaque année\nApporter carte");
        assert_eq!(c[0].tags, ["santé", "famille"]);
        assert_eq!(c[0].uid, "abc-1");
        assert!(c[1].organization_kind);
        assert_eq!(c[1].birthday, NaiveDate::from_ymd_opt(NO_YEAR, 3, 14));
        assert_eq!(c[2].name, "Jules Martin");
    }

    #[test]
    fn round_trips() {
        let cards = parse(VCF).unwrap();
        let back = parse(&write(&cards)).unwrap();
        assert_eq!(back.len(), 3);
        assert_eq!(back[0].name, cards[0].name);
        assert_eq!(back[0].notes, cards[0].notes);
        assert_eq!(back[0].tags, cards[0].tags);
        assert_eq!(back[1].birthday, cards[1].birthday);
        assert!(back[1].organization_kind);
        assert!(parse("nope").is_err());
    }
}
