//! Minimal iCalendar (RFC 5545) reading and writing for VEVENTs. Pure functions.

use chrono::{DateTime, Days, NaiveDate, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;

/// An event read from an ICS file, resolved to absolute times.
#[derive(Debug, Clone, PartialEq)]
pub struct IcsEvent {
    pub uid: String,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub all_day: bool,
    /// IANA zone the event's wall-clock times live in.
    pub tz: String,
    pub location: String,
    pub notes: String,
    pub rrule: Option<String>,
    pub exdates: Vec<DateTime<Utc>>,
}

/// A VEVENT to write.
#[derive(Debug, Clone)]
pub struct OutEvent {
    pub uid: String,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub all_day: bool,
    pub tz: String,
    pub location: String,
    pub notes: String,
    pub rrule: Option<String>,
    pub exdates: Vec<DateTime<Utc>>,
}

struct Line {
    name: String,
    params: Vec<(String, String)>,
    value: String,
}

impl Line {
    fn param(&self, key: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }
}

/// Undo line folding (CRLF/LF followed by a space or tab).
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

fn parse_line(l: &str) -> Option<Line> {
    // The value starts at the first ':' outside a quoted parameter value.
    let mut in_quote = false;
    let mut split = None;
    for (i, c) in l.char_indices() {
        match c {
            '"' => in_quote = !in_quote,
            ':' if !in_quote => {
                split = Some(i);
                break;
            }
            _ => {}
        }
    }
    let i = split?;
    let (head, value) = (&l[..i], &l[i + 1..]);
    let mut parts = head.split(';');
    let name = parts.next()?.trim().to_ascii_uppercase();
    let params = parts
        .filter_map(|p| p.split_once('='))
        .map(|(k, v)| {
            (
                k.trim().to_ascii_uppercase(),
                v.trim_matches('"').to_string(),
            )
        })
        .collect();
    Some(Line {
        name,
        params,
        value: value.to_string(),
    })
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') | Some('N') => out.push('\n'),
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\\n")
        .replace('\n', "\\n")
}

/// Resolve a local wall-clock time in `tz` (earliest instant on DST overlaps, shifted on gaps).
pub fn local_to_utc(local: NaiveDateTime, tz: Tz) -> DateTime<Utc> {
    match tz.from_local_datetime(&local) {
        chrono::LocalResult::Single(d) => d.with_timezone(&Utc),
        chrono::LocalResult::Ambiguous(a, _) => a.with_timezone(&Utc),
        chrono::LocalResult::None => tz
            .from_local_datetime(&(local + chrono::Duration::hours(1)))
            .earliest()
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or_else(|| Utc.from_utc_datetime(&local)),
    }
}

/// A DTSTART/DTEND/EXDATE value: `(utc instant, is_date, tz used)`.
fn parse_time(value: &str, tzid: Option<&str>, fallback: Tz) -> Option<(DateTime<Utc>, bool, Tz)> {
    let v = value.trim();
    if v.len() == 8 {
        let d = NaiveDate::parse_from_str(v, "%Y%m%d").ok()?;
        let tz = tzid.and_then(|t| t.parse().ok()).unwrap_or(fallback);
        return Some((local_to_utc(d.and_hms_opt(0, 0, 0)?, tz), true, tz));
    }
    if let Some(utc) = v.strip_suffix('Z') {
        let n = NaiveDateTime::parse_from_str(utc, "%Y%m%dT%H%M%S").ok()?;
        let tz = tzid.and_then(|t| t.parse().ok()).unwrap_or(fallback);
        return Some((Utc.from_utc_datetime(&n), false, tz));
    }
    let n = NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S").ok()?;
    let tz = tzid.and_then(|t| t.parse().ok()).unwrap_or(fallback);
    Some((local_to_utc(n, tz), false, tz))
}

/// Parse an ISO 8601 duration such as `PT1H30M`, `P1D`, `P2W`.
fn parse_duration(v: &str) -> Option<chrono::Duration> {
    let v = v.trim();
    let (neg, v) = match v.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, v.strip_prefix('+').unwrap_or(v)),
    };
    let v = v.strip_prefix('P')?;
    let mut total = chrono::Duration::zero();
    let mut num = String::new();
    let mut in_time = false;
    for c in v.chars() {
        match c {
            'T' => in_time = true,
            '0'..='9' => num.push(c),
            _ => {
                let n: i64 = num.parse().ok()?;
                num.clear();
                total += match (c, in_time) {
                    ('W', _) => chrono::Duration::weeks(n),
                    ('D', _) => chrono::Duration::days(n),
                    ('H', true) => chrono::Duration::hours(n),
                    ('M', true) => chrono::Duration::minutes(n),
                    ('S', true) => chrono::Duration::seconds(n),
                    _ => return None,
                };
            }
        }
    }
    Some(if neg { -total } else { total })
}

/// Read every VEVENT. Floating times and unknown TZIDs use `fallback_tz`.
pub fn parse(text: &str, fallback_tz: Tz) -> Result<Vec<IcsEvent>, String> {
    let lines = unfold(text.trim_start_matches('\u{feff}'));
    if !lines
        .iter()
        .any(|l| l.eq_ignore_ascii_case("BEGIN:VCALENDAR"))
    {
        return Err("not an iCalendar file".into());
    }
    let mut out = Vec::new();
    let mut cur: Option<Vec<Line>> = None;
    let mut depth = 0; // nested components (VALARM) inside VEVENT
    for raw in &lines {
        let Some(line) = parse_line(raw) else {
            continue;
        };
        match (line.name.as_str(), line.value.to_ascii_uppercase().as_str()) {
            ("BEGIN", "VEVENT") => cur = Some(Vec::new()),
            ("BEGIN", _) if cur.is_some() => depth += 1,
            ("END", "VEVENT") => {
                if let Some(props) = cur.take()
                    && let Some(e) = build(&props, fallback_tz)
                {
                    out.push(e);
                }
                depth = 0;
            }
            ("END", _) if cur.is_some() => depth -= 1,
            _ => {
                if depth == 0
                    && let Some(c) = cur.as_mut()
                {
                    c.push(line);
                }
            }
        }
    }
    Ok(out)
}

fn build(props: &[Line], fallback: Tz) -> Option<IcsEvent> {
    let get = |n: &str| props.iter().find(|l| l.name == n);
    let start = get("DTSTART")?;
    let (starts_at, all_day, tz) = parse_time(&start.value, start.param("TZID"), fallback)?;
    let all_day = all_day
        || start
            .param("VALUE")
            .is_some_and(|v| v.eq_ignore_ascii_case("DATE"));
    let ends_at = match get("DTEND") {
        Some(e) => parse_time(&e.value, e.param("TZID"), tz).map(|t| t.0)?,
        None => match get("DURATION").and_then(|d| parse_duration(&d.value)) {
            Some(d) => starts_at + d,
            None if all_day => starts_at + chrono::Duration::days(1),
            None => starts_at,
        },
    };
    let exdates = props
        .iter()
        .filter(|l| l.name == "EXDATE")
        .flat_map(|l| {
            let tzid = l.param("TZID").map(str::to_string);
            l.value
                .split(',')
                .filter_map(move |v| parse_time(v, tzid.as_deref(), tz).map(|t| t.0))
                .collect::<Vec<_>>()
        })
        .collect();
    Some(IcsEvent {
        uid: get("UID")
            .map(|l| l.value.trim().to_string())
            .filter(|u| !u.is_empty())?,
        title: get("SUMMARY")
            .map(|l| unescape(&l.value))
            .unwrap_or_default(),
        starts_at,
        ends_at: ends_at.max(starts_at),
        all_day,
        tz: tz.name().to_string(),
        location: get("LOCATION")
            .map(|l| unescape(&l.value))
            .unwrap_or_default(),
        notes: get("DESCRIPTION")
            .map(|l| unescape(&l.value))
            .unwrap_or_default(),
        rrule: get("RRULE")
            .map(|l| l.value.trim().to_string())
            .filter(|r| !r.is_empty()),
        exdates,
    })
}

/// Fold a content line at 75 octets (on char boundaries).
fn fold(line: &str, out: &mut String) {
    let mut count = 0;
    for c in line.chars() {
        let len = c.len_utf8();
        if count + len > 75 {
            out.push_str("\r\n ");
            count = 1;
        }
        out.push(c);
        count += len;
    }
    out.push_str("\r\n");
}

fn fmt_local(t: DateTime<Utc>, tz: Tz, date_only: bool) -> String {
    let l = t.with_timezone(&tz);
    if date_only {
        l.format("%Y%m%d").to_string()
    } else {
        l.format("%Y%m%dT%H%M%S").to_string()
    }
}

/// Write a VCALENDAR with the given events.
pub fn write(name: &str, events: &[OutEvent], now: DateTime<Utc>) -> String {
    let mut out = String::new();
    for l in [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//Homy//Homy Calendar//EN",
        "CALSCALE:GREGORIAN",
        "METHOD:PUBLISH",
    ] {
        fold(l, &mut out);
    }
    fold(&format!("X-WR-CALNAME:{}", escape(name)), &mut out);
    let stamp = now.format("%Y%m%dT%H%M%SZ").to_string();
    for e in events {
        let tz: Tz = e.tz.parse().unwrap_or(chrono_tz::UTC);
        fold("BEGIN:VEVENT", &mut out);
        fold(&format!("UID:{}", e.uid), &mut out);
        fold(&format!("DTSTAMP:{stamp}"), &mut out);
        if e.all_day {
            let end = if e.ends_at > e.starts_at {
                e.ends_at
            } else {
                e.starts_at
                    .checked_add_days(Days::new(1))
                    .unwrap_or(e.starts_at)
            };
            fold(
                &format!("DTSTART;VALUE=DATE:{}", fmt_local(e.starts_at, tz, true)),
                &mut out,
            );
            fold(
                &format!("DTEND;VALUE=DATE:{}", fmt_local(end, tz, true)),
                &mut out,
            );
        } else {
            fold(
                &format!(
                    "DTSTART;TZID={}:{}",
                    tz.name(),
                    fmt_local(e.starts_at, tz, false)
                ),
                &mut out,
            );
            fold(
                &format!(
                    "DTEND;TZID={}:{}",
                    tz.name(),
                    fmt_local(e.ends_at, tz, false)
                ),
                &mut out,
            );
        }
        fold(&format!("SUMMARY:{}", escape(&e.title)), &mut out);
        if !e.location.is_empty() {
            fold(&format!("LOCATION:{}", escape(&e.location)), &mut out);
        }
        if !e.notes.is_empty() {
            fold(&format!("DESCRIPTION:{}", escape(&e.notes)), &mut out);
        }
        if let Some(r) = &e.rrule {
            fold(&format!("RRULE:{r}"), &mut out);
        }
        for x in &e.exdates {
            if e.all_day {
                fold(
                    &format!("EXDATE;VALUE=DATE:{}", fmt_local(*x, tz, true)),
                    &mut out,
                );
            } else {
                fold(
                    &format!("EXDATE;TZID={}:{}", tz.name(), fmt_local(*x, tz, false)),
                    &mut out,
                );
            }
        }
        fold("END:VEVENT", &mut out);
    }
    fold("END:VCALENDAR", &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZURICH: Tz = chrono_tz::Europe::Zurich;

    #[test]
    fn reads_events() {
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:a@school\r\n\
DTSTART;TZID=Europe/Zurich:20261016T170000\r\nDTEND;TZID=Europe/Zurich:20261016T183000\r\n\
SUMMARY:Natation\\, Léa\r\nLOCATION:Piscine de Mon-Repos\r\nRRULE:FREQ=WEEKLY;BYDAY=FR\r\n\
EXDATE;TZID=Europe/Zurich:20261023T170000\r\nBEGIN:VALARM\r\nTRIGGER:-PT15M\r\nDESCRIPTION:Reminder\r\nEND:VALARM\r\n\
DESCRIPTION:Apporter le bonnet\\nEt les lunettes\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:b@school\r\nDTSTART;VALUE=DATE:20261221\r\nDTEND;VALUE=DATE:20270104\r\nSUMMARY:Vacances d'hiver\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:c@x\r\nDTSTART:20261201T080000Z\r\nDURATION:PT1H\r\nSUMMARY:Call with a very long title that will be folded across lines because it is long\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n";
        let e = parse(ics, chrono_tz::UTC).unwrap();
        assert_eq!(e.len(), 3);
        assert_eq!(e[0].title, "Natation, Léa");
        assert_eq!(e[0].tz, "Europe/Zurich");
        assert_eq!(e[0].starts_at.to_rfc3339(), "2026-10-16T15:00:00+00:00");
        assert_eq!((e[0].ends_at - e[0].starts_at).num_minutes(), 90);
        assert_eq!(e[0].rrule.as_deref(), Some("FREQ=WEEKLY;BYDAY=FR"));
        assert_eq!(e[0].exdates.len(), 1);
        assert_eq!(e[0].notes, "Apporter le bonnet\nEt les lunettes");
        assert!(e[1].all_day);
        assert_eq!((e[1].ends_at - e[1].starts_at).num_days(), 14);
        assert_eq!((e[2].ends_at - e[2].starts_at).num_minutes(), 60);
    }

    #[test]
    fn round_trips() {
        let ev = OutEvent {
            uid: "x@homy".into(),
            title: "Dîner, chez Mamie; dessert".into(),
            starts_at: local_to_utc(
                NaiveDate::from_ymd_opt(2026, 12, 24)
                    .unwrap()
                    .and_hms_opt(19, 0, 0)
                    .unwrap(),
                ZURICH,
            ),
            ends_at: local_to_utc(
                NaiveDate::from_ymd_opt(2026, 12, 24)
                    .unwrap()
                    .and_hms_opt(23, 0, 0)
                    .unwrap(),
                ZURICH,
            ),
            all_day: false,
            tz: "Europe/Zurich".into(),
            location: "Lausanne".into(),
            notes: "a".repeat(200),
            rrule: Some("FREQ=YEARLY".into()),
            exdates: vec![],
        };
        let text = write("Famille", std::slice::from_ref(&ev), Utc::now());
        assert!(text.lines().all(|l| l.len() <= 76));
        let back = parse(&text, chrono_tz::UTC).unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].title, ev.title);
        assert_eq!(back[0].starts_at, ev.starts_at);
        assert_eq!(back[0].notes, ev.notes);
        assert_eq!(back[0].rrule, ev.rrule);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse("hello", chrono_tz::UTC).is_err());
    }
}
