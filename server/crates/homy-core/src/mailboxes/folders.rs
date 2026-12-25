//! The folders of a mail account as a tree, and their names: IMAP writes accents and other
//! scripts in "modified UTF-7" (RFC 3501, 5.1.3), so `Reçus` travels as `Re&AOc-us`.

use base64::Engine;
use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use serde::Serialize;
use std::borrow::Cow;
use std::collections::HashMap;
use utoipa::ToSchema;

/// Base64 with `,` in place of `/`, unpadded.
const B64: GeneralPurpose = GeneralPurpose::new(
    &alphabet::IMAP_MUTF7,
    GeneralPurposeConfig::new()
        .with_encode_padding(false)
        .with_decode_padding_mode(DecodePaddingMode::RequireNone),
);

/// A folder of an address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct MailFolder {
    pub name: String,
    /// What to save as the address's folder.
    pub path: String,
    /// The path of the folder it is in.
    pub parent: Option<String>,
    /// Whether it holds mail; others only hold folders.
    pub selectable: bool,
}

/// A folder as the server lists it.
#[derive(Debug, Clone)]
pub struct Listed {
    pub name: String,
    pub delimiter: Option<char>,
    pub selectable: bool,
}

/// `None` when `name` isn't valid modified UTF-7.
fn decode(name: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = name;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let (coded, after) = rest[i + 1..].split_once('-')?;
        if coded.is_empty() {
            out.push('&');
        } else {
            let bytes = B64.decode(coded).ok()?;
            if bytes.is_empty() || bytes.len() % 2 != 0 {
                return None;
            }
            let units: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| u16::from_be_bytes(*b))
                .collect();
            out.push_str(&String::from_utf16(&units).ok()?);
        }
        rest = after;
    }
    out.push_str(rest);
    Some(out)
}

fn encode(name: &str) -> String {
    fn flush(out: &mut String, run: &mut Vec<u8>) {
        if !run.is_empty() {
            out.push('&');
            out.push_str(&B64.encode(&run));
            out.push('-');
            run.clear();
        }
    }
    let mut out = String::new();
    let mut run = Vec::new();
    for c in name.chars() {
        if (' '..='~').contains(&c) {
            flush(&mut out, &mut run);
            out.push(c);
            if c == '&' {
                out.push('-');
            }
        } else {
            let mut units = [0; 2];
            for u in c.encode_utf16(&mut units) {
                run.extend(u.to_be_bytes());
            }
        }
    }
    flush(&mut out, &mut run);
    out
}

/// A saved or typed folder name as the server knows it. Names already in modified UTF-7 (typed
/// that way before Homy listed folders) are left as they are.
pub fn wire_name(name: &str) -> Cow<'_, str> {
    if name.is_ascii() && decode(name).is_some() {
        Cow::Borrowed(name)
    } else {
        Cow::Owned(encode(name))
    }
}

/// The server's list as a tree with readable names. Parents the server left out are added, not
/// selectable.
pub fn tree(listed: Vec<Listed>) -> Vec<MailFolder> {
    let mut out: Vec<MailFolder> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    for l in listed {
        let mut path = decode(&l.name).unwrap_or(l.name);
        if path.eq_ignore_ascii_case("INBOX") {
            path = "INBOX".into();
        }
        // Every folder on the way down, the listed one last.
        let mut ends: Vec<usize> = match l.delimiter {
            Some(d) => path
                .match_indices(d)
                .map(|(i, _)| i)
                .filter(|i| *i > 0 && *i + d.len_utf8() < path.len())
                .collect(),
            None => vec![],
        };
        ends.push(path.len());
        let mut parent: Option<String> = None;
        let mut start = 0;
        for (n, end) in ends.iter().enumerate() {
            let here = path[..*end].to_string();
            let selectable = n + 1 == ends.len() && l.selectable;
            match at.get(&here) {
                Some(i) => out[*i].selectable |= selectable,
                None => {
                    at.insert(here.clone(), out.len());
                    out.push(MailFolder {
                        name: path[start..*end].to_string(),
                        path: here.clone(),
                        parent: parent.clone(),
                        selectable,
                    });
                }
            }
            parent = Some(here);
            start = end + l.delimiter.map_or(0, char::len_utf8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_travel_in_modified_utf7() {
        for (name, wire) in [
            ("INBOX", "INBOX"),
            ("Reçus", "Re&AOc-us"),
            ("Bills & co", "Bills &- co"),
            ("日本語", "&ZeVnLIqe-"),
            ("🏠", "&2Dzf4A-"),
        ] {
            assert_eq!(encode(name), wire);
            assert_eq!(decode(wire).as_deref(), Some(name));
            assert_eq!(wire_name(name), wire);
            // Saved in the server's form before: sent as is.
            assert_eq!(wire_name(wire), wire);
        }
        assert_eq!(decode("Bills & co"), None);
        assert_eq!(decode("&AOk"), None);
    }

    #[test]
    fn a_flat_list_becomes_a_tree() {
        let l = |name: &str, selectable| Listed {
            name: name.into(),
            delimiter: Some('/'),
            selectable,
        };
        let folders = tree(vec![
            l("Inbox", true),
            l("[Gmail]/Tous", true),
            l("[Gmail]", false),
            l("Maison/Re&AOc-us", true),
        ]);
        let got: Vec<_> = folders
            .iter()
            .map(|f| {
                (
                    f.name.as_str(),
                    f.path.as_str(),
                    f.parent.as_deref(),
                    f.selectable,
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                ("INBOX", "INBOX", None, true),
                ("[Gmail]", "[Gmail]", None, false),
                ("Tous", "[Gmail]/Tous", Some("[Gmail]"), true),
                ("Maison", "Maison", None, false),
                ("Reçus", "Maison/Reçus", Some("Maison"), true),
            ]
        );
    }
}
