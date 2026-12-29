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
    /// For a changed occurrence of a series: the start it replaces.
    pub recurrence_id: Option<DateTime<Utc>>,
    /// Minutes before the start of each display alarm relative to the start.
    pub reminders: Vec<i32>,
    /// The VEVENT's content lines as read (unfolded), from BEGIN to END.
    pub raw: Vec<String>,
    pub organizer: Option<Person>,
    pub attendees: Vec<Attendee>,
    /// A video meeting link (CONFERENCE, X-GOOGLE-CONFERENCE, Teams, or a meeting URL).
    pub meeting_url: Option<String>,
    pub sequence: i32,
}

/// Someone named in an event: an email and a display name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Person {
    pub email: String,
    pub name: String,
}

/// A guest and their answer: `needs-action`, `accepted`, `tentative` or `declined`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Attendee {
    pub email: String,
    pub name: String,
    pub partstat: String,
}

/// A VEVENT to write.
#[derive(Debug, Clone, Default)]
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
    pub recurrence_id: Option<DateTime<Utc>>,
    pub reminders: Vec<i32>,
    /// The VEVENT as a client sent it (unfolded lines): written verbatim instead of the fields.
    pub raw: Option<String>,
    pub organizer: Option<Person>,
    pub attendees: Vec<Attendee>,
    pub meeting_url: Option<String>,
    pub sequence: i32,
    /// Written with `STATUS:CANCELLED` (an iMIP CANCEL).
    pub cancelled: bool,
}

impl OutEvent {
    /// A generated VEVENT for these fields (no raw text).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        uid: String,
        title: String,
        starts_at: DateTime<Utc>,
        ends_at: DateTime<Utc>,
        all_day: bool,
        tz: String,
        location: String,
        notes: String,
    ) -> Self {
        OutEvent {
            uid,
            title,
            starts_at,
            ends_at,
            all_day,
            tz,
            location,
            notes,
            rrule: None,
            exdates: vec![],
            recurrence_id: None,
            reminders: vec![],
            raw: None,
            ..Default::default()
        }
    }
}

/// A calendar object read from ICS: its events (series first) and its VTIMEZONEs (unfolded lines).
#[derive(Debug, Clone, Default)]
pub struct IcsObject {
    /// What a message asks with it (iTIP): `REQUEST`, `CANCEL`, `REPLY`…
    pub method: Option<String>,
    pub events: Vec<IcsEvent>,
    pub timezones: String,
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

/// `mailto:a@b` → `a@b` (lowercased); `None` for other addresses.
fn mailto(value: &str) -> Option<String> {
    let v = value.trim();
    let addr = v
        .get(..7)
        .filter(|p| p.eq_ignore_ascii_case("mailto:"))
        .map(|_| &v[7..])?;
    let addr = addr.trim();
    (addr.contains('@') && !addr.starts_with('@')).then(|| addr.to_ascii_lowercase())
}

fn partstat_of(v: Option<&str>) -> String {
    match v.map(str::to_ascii_uppercase).as_deref() {
        Some("ACCEPTED") => "accepted",
        Some("TENTATIVE") => "tentative",
        Some("DECLINED") => "declined",
        _ => "needs-action",
    }
    .to_string()
}

/// Whether a URL looks like a video meeting (for events that only carry `URL:`).
pub fn is_meeting_url(url: &str) -> bool {
    let u = url.to_ascii_lowercase();
    (u.starts_with("https://") || u.starts_with("http://"))
        && [
            "meet.google.com/",
            "zoom.us/",
            "teams.microsoft.com/",
            "teams.live.com/",
            "meet.jit.si/",
            "jitsi",
            "whereby.com/",
            "webex.com/",
        ]
        .iter()
        .any(|m| u.contains(m))
}

/// A `CN` parameter value: quoted when it holds separators.
fn cn(name: &str) -> String {
    let n = name.replace(['"', '\r', '\n'], "");
    if n.contains([',', ';', ':']) {
        format!("\"{n}\"")
    } else {
        n
    }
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
    parse_object(text, fallback_tz).map(|o| o.events)
}

/// Read every VEVENT and keep the VTIMEZONEs, for storing a calendar object as sent.
pub fn parse_object(text: &str, fallback_tz: Tz) -> Result<IcsObject, String> {
    let lines = unfold(text.trim_start_matches('\u{feff}'));
    if !lines
        .iter()
        .any(|l| l.eq_ignore_ascii_case("BEGIN:VCALENDAR"))
    {
        return Err("not an iCalendar file".into());
    }
    let mut out = IcsObject::default();
    let mut cur: Option<(Vec<Line>, Vec<String>, Vec<i32>)> = None;
    // Nested components inside the VEVENT: (name, TRIGGER lines seen).
    let mut nested: Vec<(String, Vec<Line>)> = Vec::new();
    let mut in_tz = 0;
    for raw in &lines {
        let Some(line) = parse_line(raw) else {
            continue;
        };
        let value = line.value.trim().to_ascii_uppercase();
        if cur.is_none() {
            if line.name == "METHOD" && in_tz == 0 {
                out.method = Some(value.clone());
            }
            match (line.name.as_str(), value.as_str()) {
                ("BEGIN", "VTIMEZONE") => in_tz += 1,
                ("BEGIN", _) if in_tz > 0 => in_tz += 1,
                _ => {}
            }
            if in_tz > 0 {
                out.timezones.push_str(raw);
                out.timezones.push_str("\r\n");
                if line.name == "END" {
                    in_tz -= 1;
                }
                continue;
            }
        }
        match (line.name.as_str(), value.as_str()) {
            ("BEGIN", "VEVENT") if cur.is_none() => {
                cur = Some((Vec::new(), vec![raw.clone()], Vec::new()));
            }
            ("BEGIN", other) if cur.is_some() => {
                nested.push((other.to_string(), Vec::new()));
                cur.as_mut().expect("in VEVENT").1.push(raw.clone());
            }
            ("END", "VEVENT") if nested.is_empty() => {
                if let Some((props, mut rawl, reminders)) = cur.take() {
                    rawl.push(raw.clone());
                    if let Some(mut e) = build(&props, fallback_tz) {
                        e.reminders = reminders;
                        e.raw = rawl;
                        out.events.push(e);
                    }
                }
            }
            ("END", _) if cur.is_some() => {
                let c = cur.as_mut().expect("in VEVENT");
                c.1.push(raw.clone());
                if let Some((name, props)) = nested.pop()
                    && name == "VALARM"
                    && let Some(m) = alarm_minutes(&props)
                    && !c.2.contains(&m)
                {
                    c.2.push(m);
                }
            }
            _ => {
                if let Some(c) = cur.as_mut() {
                    c.1.push(raw.clone());
                    match nested.last_mut() {
                        Some((_, props)) => props.push(line),
                        None => c.0.push(line),
                    }
                }
            }
        }
    }
    // Series first, then their changed occurrences.
    out.events.sort_by_key(|e| e.recurrence_id.is_some());
    Ok(out)
}

/// Minutes before the start of a display alarm with a relative trigger, if it is one.
fn alarm_minutes(props: &[Line]) -> Option<i32> {
    let t = props.iter().find(|l| l.name == "TRIGGER")?;
    if t.param("VALUE")
        .is_some_and(|v| v.eq_ignore_ascii_case("DATE-TIME"))
        || t.param("RELATED")
            .is_some_and(|v| v.eq_ignore_ascii_case("END"))
    {
        return None;
    }
    let d = parse_duration(&t.value)?;
    let m = -d.num_minutes();
    (0..=MAX_REMINDER_MINUTES).contains(&m).then_some(m as i32)
}

/// Longest reminder: four weeks before.
pub const MAX_REMINDER_MINUTES: i64 = 4 * 7 * 24 * 60;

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
        recurrence_id: get("RECURRENCE-ID")
            .and_then(|l| parse_time(&l.value, l.param("TZID"), tz))
            .map(|t| t.0),
        reminders: vec![],
        raw: vec![],
        organizer: get("ORGANIZER").and_then(|l| {
            Some(Person {
                email: mailto(&l.value)?,
                name: l.param("CN").unwrap_or_default().to_string(),
            })
        }),
        attendees: props
            .iter()
            .filter(|l| l.name == "ATTENDEE")
            .filter(|l| {
                !l.param("CUTYPE").is_some_and(|c| {
                    c.eq_ignore_ascii_case("ROOM") || c.eq_ignore_ascii_case("RESOURCE")
                })
            })
            .filter_map(|l| {
                Some(Attendee {
                    email: mailto(&l.value)?,
                    name: l.param("CN").unwrap_or_default().to_string(),
                    partstat: partstat_of(l.param("PARTSTAT")),
                })
            })
            .collect(),
        meeting_url: [
            "CONFERENCE",
            "X-GOOGLE-CONFERENCE",
            "X-MICROSOFT-SKYPETEAMSMEETINGURL",
        ]
        .iter()
        .find_map(|n| get(n))
        .map(|l| l.value.trim().to_string())
        .or_else(|| {
            get("URL")
                .map(|l| l.value.trim().to_string())
                .filter(|u| is_meeting_url(u))
        })
        .filter(|u| u.starts_with("https://") || u.starts_with("http://")),
        sequence: get("SEQUENCE")
            .and_then(|l| l.value.trim().parse().ok())
            .unwrap_or(0),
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
    for e in events {
        write_event(e, now, &mut out);
    }
    fold("END:VCALENDAR", &mut out);
    out
}

/// Write one calendar object (a series and its changed occurrences) for CalDAV.
pub fn write_object(events: &[OutEvent], timezones: &str, now: DateTime<Utc>) -> String {
    let mut out = String::new();
    for l in [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//Homy//Homy Calendar//EN",
        "CALSCALE:GREGORIAN",
    ] {
        fold(l, &mut out);
    }
    for l in timezones.lines().filter(|l| !l.trim().is_empty()) {
        fold(l.trim_end_matches('\r'), &mut out);
    }
    for e in events {
        write_event(e, now, &mut out);
    }
    fold("END:VCALENDAR", &mut out);
    out
}

/// An iMIP message (`REQUEST`, `CANCEL` or `REPLY`) with one event and its changed occurrences.
pub fn write_itip(method: &str, events: &[OutEvent], now: DateTime<Utc>) -> String {
    let mut out = String::new();
    for l in [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//Homy//Homy Calendar//EN",
        "CALSCALE:GREGORIAN",
    ] {
        fold(l, &mut out);
    }
    fold(&format!("METHOD:{method}"), &mut out);
    for e in events {
        let e = OutEvent {
            raw: None,
            cancelled: method == "CANCEL",
            ..e.clone()
        };
        write_event(&e, now, &mut out);
    }
    fold("END:VCALENDAR", &mut out);
    out
}

fn write_time(name: &str, t: DateTime<Utc>, tz: Tz, all_day: bool, out: &mut String) {
    if all_day {
        fold(
            &format!("{name};VALUE=DATE:{}", fmt_local(t, tz, true)),
            out,
        );
    } else {
        fold(
            &format!("{name};TZID={}:{}", tz.name(), fmt_local(t, tz, false)),
            out,
        );
    }
}

fn write_event(e: &OutEvent, now: DateTime<Utc>, out: &mut String) {
    if let Some(raw) = &e.raw {
        for l in raw.lines().filter(|l| !l.trim().is_empty()) {
            fold(l.trim_end_matches('\r'), out);
        }
        return;
    }
    let tz: Tz = e.tz.parse().unwrap_or(chrono_tz::UTC);
    fold("BEGIN:VEVENT", out);
    fold(&format!("UID:{}", e.uid), out);
    fold(&format!("DTSTAMP:{}", now.format("%Y%m%dT%H%M%SZ")), out);
    if let Some(r) = e.recurrence_id {
        write_time("RECURRENCE-ID", r, tz, e.all_day, out);
    }
    let end = if e.all_day && e.ends_at <= e.starts_at {
        e.starts_at
            .checked_add_days(Days::new(1))
            .unwrap_or(e.starts_at)
    } else {
        e.ends_at
    };
    write_time("DTSTART", e.starts_at, tz, e.all_day, out);
    write_time("DTEND", end, tz, e.all_day, out);
    fold(&format!("SUMMARY:{}", escape(&e.title)), out);
    if !e.location.is_empty() {
        fold(&format!("LOCATION:{}", escape(&e.location)), out);
    }
    if !e.notes.is_empty() {
        fold(&format!("DESCRIPTION:{}", escape(&e.notes)), out);
    }
    if e.sequence > 0 {
        fold(&format!("SEQUENCE:{}", e.sequence), out);
    }
    if e.cancelled {
        fold("STATUS:CANCELLED", out);
    }
    if let Some(o) = &e.organizer {
        let name = if o.name.is_empty() {
            String::new()
        } else {
            format!(";CN={}", cn(&o.name))
        };
        fold(&format!("ORGANIZER{name}:mailto:{}", o.email), out);
    }
    for a in &e.attendees {
        let name = if a.name.is_empty() {
            String::new()
        } else {
            format!(";CN={}", cn(&a.name))
        };
        let rsvp = if a.partstat == "needs-action" {
            ";RSVP=TRUE"
        } else {
            ""
        };
        fold(
            &format!(
                "ATTENDEE{name};ROLE=REQ-PARTICIPANT;PARTSTAT={}{rsvp}:mailto:{}",
                a.partstat.to_ascii_uppercase(),
                a.email
            ),
            out,
        );
    }
    if let Some(u) = &e.meeting_url {
        fold(
            &format!("CONFERENCE;VALUE=URI;FEATURE=VIDEO;LABEL=Join:{u}"),
            out,
        );
        fold(&format!("URL:{u}"), out);
    }
    if let Some(r) = &e.rrule {
        fold(&format!("RRULE:{r}"), out);
    }
    for x in &e.exdates {
        write_time("EXDATE", *x, tz, e.all_day, out);
    }
    for m in &e.reminders {
        fold("BEGIN:VALARM", out);
        fold("ACTION:DISPLAY", out);
        fold(&format!("DESCRIPTION:{}", escape(&e.title)), out);
        fold(&format!("TRIGGER:-PT{m}M"), out);
        fold("END:VALARM", out);
    }
    fold("END:VEVENT", out);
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
            recurrence_id: None,
            reminders: vec![15, 1440],
            raw: None,
            ..Default::default()
        };
        let text = write("Famille", std::slice::from_ref(&ev), Utc::now());
        assert!(text.lines().all(|l| l.len() <= 76));
        let back = parse(&text, chrono_tz::UTC).unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].title, ev.title);
        assert_eq!(back[0].starts_at, ev.starts_at);
        assert_eq!(back[0].notes, ev.notes);
        assert_eq!(back[0].rrule, ev.rrule);
        assert_eq!(back[0].reminders, [15, 1440]);
    }

    #[test]
    fn keeps_objects_as_sent() {
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTIMEZONE\r\nTZID:Europe/Zurich\r\n\
BEGIN:STANDARD\r\nDTSTART:19701025T030000\r\nTZOFFSETFROM:+0200\r\nTZOFFSETTO:+0100\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n\
BEGIN:VEVENT\r\nUID:s@phone\r\nRECURRENCE-ID;TZID=Europe/Zurich:20261023T170000\r\n\
DTSTART;TZID=Europe/Zurich:20261023T180000\r\nDTEND;TZID=Europe/Zurich:20261023T190000\r\nSUMMARY:Swim (late)\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:s@phone\r\nDTSTART;TZID=Europe/Zurich:20261016T170000\r\nDTEND;TZID=Europe/Zurich:20261016T180000\r\n\
SUMMARY:Swim\r\nRRULE:FREQ=WEEKLY\r\nATTENDEE;CN=Ana:mailto:ana@example.com\r\nX-APPLE-TRAVEL-ADVISORY-BEHAVIOR:AUTOMATIC\r\n\
BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT30M\r\nEND:VALARM\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER;RELATED=END:PT0M\r\nEND:VALARM\r\n\
END:VEVENT\r\nEND:VCALENDAR\r\n";
        let o = parse_object(ics, chrono_tz::UTC).unwrap();
        assert!(
            o.timezones.starts_with("BEGIN:VTIMEZONE") && o.timezones.contains("END:VTIMEZONE")
        );
        assert_eq!(o.events.len(), 2);
        let (series, moved) = (&o.events[0], &o.events[1]);
        assert!(series.recurrence_id.is_none());
        assert_eq!(series.reminders, [30]);
        assert_eq!(series.title, "Swim");
        assert_eq!(
            moved.recurrence_id.unwrap().to_rfc3339(),
            "2026-10-23T15:00:00+00:00"
        );
        assert_eq!(series.raw.first().map(String::as_str), Some("BEGIN:VEVENT"));
        assert_eq!(series.raw.last().map(String::as_str), Some("END:VEVENT"));
        // Written back verbatim, unknown properties included.
        let out = write_object(
            &[OutEvent {
                raw: Some(series.raw.join("\r\n")),
                ..OutEvent::new(
                    "s@phone".into(),
                    "Swim".into(),
                    series.starts_at,
                    series.ends_at,
                    false,
                    "Europe/Zurich".into(),
                    String::new(),
                    String::new(),
                )
            }],
            &o.timezones,
            Utc::now(),
        );
        assert!(out.contains("X-APPLE-TRAVEL-ADVISORY-BEHAVIOR:AUTOMATIC"));
        assert!(out.contains("ATTENDEE;CN=Ana:mailto:ana@example.com"));
        assert!(out.contains("TZOFFSETTO:+0100"));
        assert_eq!(parse(&out, chrono_tz::UTC).unwrap()[0].reminders, [30]);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse("hello", chrono_tz::UTC).is_err());
    }
}
