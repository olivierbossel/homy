//! ICS subscriptions: a link to an `.ics` file, read again periodically. Read-only.

use reqwest::{StatusCode, header};
use sha2::{Digest, Sha256};

use super::{RemoteError, RemoteObject};
use crate::ics;

/// Largest feed read, in bytes.
pub const MAX_BYTES: usize = 20 * 1024 * 1024;

/// `webcal://` is `https://`.
pub fn normalize(url: &str) -> Result<String, RemoteError> {
    let url = url.trim();
    let url = match url.strip_prefix("webcal://") {
        Some(rest) => format!("https://{rest}"),
        None => url.to_string(),
    };
    let u = reqwest::Url::parse(&url).map_err(|_| RemoteError::Other("not a valid link".into()))?;
    if !matches!(u.scheme(), "http" | "https") {
        return Err(RemoteError::Other(
            "the link must start with https:// or webcal://".into(),
        ));
    }
    Ok(u.to_string())
}

/// The feed's text, or `None` when it hasn't changed since `etag`; with its new ETag.
pub async fn fetch(
    http: &reqwest::Client,
    url: &str,
    etag: Option<&str>,
) -> Result<Option<(String, Option<String>)>, RemoteError> {
    let mut r = http.get(url).header(header::ACCEPT, "text/calendar, */*");
    if let Some(e) = etag {
        r = r.header(header::IF_NONE_MATCH, e);
    }
    let mut resp = r.send().await?;
    let status = resp.status();
    if status == StatusCode::NOT_MODIFIED {
        return Ok(None);
    }
    if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
        return Err(RemoteError::Auth);
    }
    if !status.is_success() {
        return Err(RemoteError::Other(format!("the link answered {status}")));
    }
    let new_etag = resp
        .headers()
        .get(header::ETAG)
        .and_then(|e| e.to_str().ok())
        .map(str::to_string);
    let mut body = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        body.extend_from_slice(&chunk);
        if body.len() > MAX_BYTES {
            return Err(RemoteError::Other("the calendar file is too large".into()));
        }
    }
    let text = String::from_utf8_lossy(&body).into_owned();
    if !text.contains("BEGIN:VCALENDAR") {
        return Err(RemoteError::Other(
            "this link isn't an iCalendar (.ics) file".into(),
        ));
    }
    Ok(Some((text, new_etag)))
}

/// One object per UID (the series with its changed occurrences). Each object's "href" is its UID
/// and its "ETag" a hash of its text, so unchanged events are skipped.
pub fn split(text: &str) -> Result<Vec<RemoteObject>, RemoteError> {
    let obj = ics::parse_object(text, chrono_tz::UTC).map_err(RemoteError::Other)?;
    let mut groups: Vec<(String, Vec<&ics::IcsEvent>)> = Vec::new();
    for e in &obj.events {
        match groups.iter_mut().find(|(uid, _)| *uid == e.uid) {
            Some((_, list)) => list.push(e),
            None => groups.push((e.uid.clone(), vec![e])),
        }
    }
    let mut out = Vec::new();
    for (uid, mut events) in groups {
        // A feed may hold only changed occurrences of a series it doesn't include; skip those.
        events.sort_by_key(|e| e.recurrence_id.is_some());
        if events.first().is_none_or(|e| e.recurrence_id.is_some()) {
            continue;
        }
        let mut s = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Homy//Feed//EN\r\n");
        for l in obj.timezones.lines().filter(|l| !l.trim().is_empty()) {
            s.push_str(l.trim_end_matches('\r'));
            s.push_str("\r\n");
        }
        for e in &events {
            for l in &e.raw {
                s.push_str(l);
                s.push_str("\r\n");
            }
        }
        s.push_str("END:VCALENDAR\r\n");
        let hash = hex(&Sha256::digest(s.as_bytes())[..12]);
        out.push(RemoteObject {
            href: uid,
            etag: Some(hash),
            ics: s,
        });
    }
    Ok(out)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webcal_and_schemes() {
        assert_eq!(
            normalize("webcal://example.org/a.ics").unwrap(),
            "https://example.org/a.ics"
        );
        assert!(normalize("file:///etc/passwd").is_err());
    }

    #[test]
    fn splits_by_uid() {
        let feed = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\n\
BEGIN:VEVENT\r\nUID:a\r\nDTSTART:20261224T100000Z\r\nDTEND:20261224T110000Z\r\nSUMMARY:A\r\nRRULE:FREQ=DAILY;COUNT=3\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:b\r\nDTSTART;VALUE=DATE:20261225\r\nSUMMARY:B\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:a\r\nRECURRENCE-ID:20261225T100000Z\r\nDTSTART:20261225T120000Z\r\nDTEND:20261225T130000Z\r\nSUMMARY:A later\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:orphan\r\nRECURRENCE-ID:20261225T100000Z\r\nDTSTART:20261225T120000Z\r\nSUMMARY:X\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n";
        let objs = split(feed).unwrap();
        assert_eq!(
            objs.iter().map(|o| o.href.as_str()).collect::<Vec<_>>(),
            ["a", "b"]
        );
        let a = ics::parse_object(&objs[0].ics, chrono_tz::UTC).unwrap();
        assert_eq!(a.events.len(), 2);
        assert!(a.events[1].recurrence_id.is_some());
        assert_eq!(split(feed).unwrap()[0].etag, objs[0].etag);
    }
}
