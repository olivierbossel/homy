//! Microsoft 365 / Outlook calendars over Microsoft Graph. Graph has no CalDAV: events are JSON,
//! turned into iCalendar here (and back) so they are stored like every other calendar's.
//! A series' changed occurrences stay on Microsoft's side: Homy shows the series' plain
//! occurrences for them.

use chrono::{DateTime, NaiveDate, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;
use serde_json::{Value, json};

use super::oauth::{self, OAuthApp};
use super::{Endpoints, RemoteCalendar, RemoteError, RemoteObject};
use crate::ics;

pub const SCOPES: &str = "offline_access User.Read Calendars.ReadWrite";
/// Asked on top of [`SCOPES`] to create Teams meetings (work and school accounts only).
pub const TEAMS_SCOPE: &str = "OnlineMeetings.ReadWrite";

pub fn authorize_url(
    ep: &Endpoints,
    app: &OAuthApp,
    redirect_uri: &str,
    state: &str,
    challenge: &str,
    teams: bool,
) -> String {
    let scopes = if teams {
        format!("{SCOPES} {TEAMS_SCOPE}")
    } else {
        SCOPES.to_string()
    };
    format!(
        "{}?{}",
        app.tenanted(&ep.ms_auth),
        oauth::query(&[
            ("client_id", &app.client_id),
            ("redirect_uri", redirect_uri),
            ("response_type", "code"),
            ("response_mode", "query"),
            ("scope", &scopes),
            ("state", state),
            ("code_challenge", challenge),
            ("code_challenge_method", "S256"),
        ])
    )
}

async fn send(req: reqwest::RequestBuilder) -> Result<Option<Value>, RemoteError> {
    let resp = req
        .header(
            "Prefer",
            "outlook.timezone=\"UTC\", outlook.body-content-type=\"text\"",
        )
        .send()
        .await?;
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

pub async fn email(
    http: &reqwest::Client,
    ep: &Endpoints,
    token: &str,
) -> Result<String, RemoteError> {
    let me = send(http.get(format!("{}/me", ep.graph)).bearer_auth(token))
        .await?
        .unwrap_or_default();
    Ok(me["mail"]
        .as_str()
        .or(me["userPrincipalName"].as_str())
        .unwrap_or("Microsoft")
        .to_string())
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

pub async fn calendars(
    http: &reqwest::Client,
    ep: &Endpoints,
    token: &str,
) -> Result<Vec<RemoteCalendar>, RemoteError> {
    Ok(all(http, format!("{}/me/calendars", ep.graph), token)
        .await?
        .into_iter()
        .filter_map(|c| {
            Some(RemoteCalendar {
                remote_id: c["id"].as_str()?.to_string(),
                name: c["name"].as_str().unwrap_or("Calendar").to_string(),
                color: c["hexColor"]
                    .as_str()
                    .filter(|h| !h.is_empty())
                    .map(str::to_string),
                writable: c["canEdit"].as_bool().unwrap_or(true),
            })
        })
        .collect())
}

const SELECT: &str = "id,changeKey,iCalUId,subject,body,location,start,end,isAllDay,recurrence,\
                      type,isReminderOn,reminderMinutesBeforeStart,originalStartTimeZone,isCancelled,\
                      organizer,attendees,onlineMeeting";

/// Every single event and series of a calendar, as objects keyed by Graph id.
pub async fn objects(
    http: &reqwest::Client,
    ep: &Endpoints,
    token: &str,
    calendar: &str,
) -> Result<Vec<RemoteObject>, RemoteError> {
    let url = format!(
        "{}/me/calendars/{}/events?$top=100&$select={SELECT}",
        ep.graph,
        oauth::urlencoding(calendar)
    );
    Ok(all(http, url, token)
        .await?
        .iter()
        .filter(|e| {
            matches!(
                e["type"].as_str(),
                Some("singleInstance" | "seriesMaster") | None
            ) && !e["isCancelled"].as_bool().unwrap_or(false)
        })
        .filter_map(|e| {
            Some(RemoteObject {
                href: e["id"].as_str()?.to_string(),
                etag: e["changeKey"].as_str().map(str::to_string),
                ics: to_ics(e)?,
            })
        })
        .collect())
}

/// Create (no `id`) or change an event from the master VEVENT of an object; its id and version.
pub async fn put(
    http: &reqwest::Client,
    ep: &Endpoints,
    token: &str,
    calendar: &str,
    id: Option<&str>,
    object: &str,
) -> Result<(String, Option<String>), RemoteError> {
    let obj = ics::parse_object(object, chrono_tz::UTC).map_err(RemoteError::Other)?;
    let master = obj
        .events
        .first()
        .ok_or_else(|| RemoteError::Other("empty event".into()))?;
    let body = to_graph(master)?;
    let req = match id {
        Some(id) => http.patch(format!("{}/me/events/{}", ep.graph, oauth::urlencoding(id))),
        None => http.post(format!(
            "{}/me/calendars/{}/events",
            ep.graph,
            oauth::urlencoding(calendar)
        )),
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
        http.delete(format!("{}/me/events/{}", ep.graph, oauth::urlencoding(id)))
            .bearer_auth(token),
    )
    .await?;
    Ok(())
}

// ---------------------------------------------------------------- Graph JSON <-> iCalendar

/// Common Windows time zone names Outlook still reports, as IANA zones.
const WINDOWS_ZONES: &[(&str, &str)] = &[
    ("UTC", "UTC"),
    ("W. Europe Standard Time", "Europe/Zurich"),
    ("Romance Standard Time", "Europe/Paris"),
    ("Central Europe Standard Time", "Europe/Budapest"),
    ("Central European Standard Time", "Europe/Warsaw"),
    ("GMT Standard Time", "Europe/London"),
    ("E. Europe Standard Time", "Europe/Chisinau"),
    ("FLE Standard Time", "Europe/Helsinki"),
    ("GTB Standard Time", "Europe/Bucharest"),
    ("Russian Standard Time", "Europe/Moscow"),
    ("Eastern Standard Time", "America/New_York"),
    ("Central Standard Time", "America/Chicago"),
    ("Mountain Standard Time", "America/Denver"),
    ("Pacific Standard Time", "America/Los_Angeles"),
    ("Atlantic Standard Time", "America/Halifax"),
    ("E. South America Standard Time", "America/Sao_Paulo"),
    ("India Standard Time", "Asia/Kolkata"),
    ("China Standard Time", "Asia/Shanghai"),
    ("Tokyo Standard Time", "Asia/Tokyo"),
    ("AUS Eastern Standard Time", "Australia/Sydney"),
];

pub fn zone(name: Option<&str>) -> Tz {
    let Some(n) = name else { return Tz::UTC };
    if let Ok(tz) = n.parse::<Tz>() {
        return tz;
    }
    WINDOWS_ZONES
        .iter()
        .find(|(w, _)| *w == n)
        .and_then(|(_, i)| i.parse().ok())
        .unwrap_or(Tz::UTC)
}

fn parse_utc(v: &Value) -> Option<DateTime<Utc>> {
    let s = v["dateTime"].as_str()?;
    let s = s.split('.').next()?;
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S")
        .ok()
        .map(|n| Utc.from_utc_datetime(&n))
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\\n")
        .replace('\n', "\\n")
}

/// A Graph event as a calendar object.
pub fn to_ics(e: &Value) -> Option<String> {
    let start = parse_utc(&e["start"])?;
    let end = parse_utc(&e["end"]).unwrap_or(start);
    let all_day = e["isAllDay"].as_bool().unwrap_or(false);
    let tz = zone(e["originalStartTimeZone"].as_str());
    let uid = e["iCalUId"].as_str().or(e["id"].as_str())?;
    let mut l = vec![
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".into(),
        "PRODID:-//Homy//Microsoft//EN".into(),
        "BEGIN:VEVENT".into(),
        format!("UID:{uid}"),
    ];
    if all_day {
        l.push(format!("DTSTART;VALUE=DATE:{}", start.format("%Y%m%d")));
        l.push(format!("DTEND;VALUE=DATE:{}", end.format("%Y%m%d")));
    } else if tz == Tz::UTC {
        l.push(format!("DTSTART:{}", start.format("%Y%m%dT%H%M%SZ")));
        l.push(format!("DTEND:{}", end.format("%Y%m%dT%H%M%SZ")));
    } else {
        let s = start.with_timezone(&tz);
        let en = end.with_timezone(&tz);
        l.push(format!(
            "DTSTART;TZID={}:{}",
            tz.name(),
            s.format("%Y%m%dT%H%M%S")
        ));
        l.push(format!(
            "DTEND;TZID={}:{}",
            tz.name(),
            en.format("%Y%m%dT%H%M%S")
        ));
    }
    l.push(format!(
        "SUMMARY:{}",
        esc(e["subject"].as_str().unwrap_or(""))
    ));
    if let Some(loc) = e["location"]["displayName"]
        .as_str()
        .filter(|s| !s.is_empty())
    {
        l.push(format!("LOCATION:{}", esc(loc)));
    }
    if let Some(body) = e["body"]["content"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        l.push(format!("DESCRIPTION:{}", esc(body)));
    }
    if let Some(rule) = rrule_from_graph(&e["recurrence"], all_day) {
        l.push(format!("RRULE:{rule}"));
    }
    if let Some(url) = e["onlineMeeting"]["joinUrl"]
        .as_str()
        .filter(|u| !u.is_empty())
    {
        l.push(format!("X-MICROSOFT-SKYPETEAMSMEETINGURL:{url}"));
    }
    let organizer = e["organizer"]["emailAddress"]["address"]
        .as_str()
        .filter(|a| a.contains('@'));
    if let Some(org) = organizer {
        let name = e["organizer"]["emailAddress"]["name"]
            .as_str()
            .unwrap_or("");
        l.push(format!(
            "ORGANIZER;CN=\"{}\":mailto:{org}",
            name.replace('"', "")
        ));
    }
    for a in e["attendees"].as_array().into_iter().flatten() {
        let Some(addr) = a["emailAddress"]["address"]
            .as_str()
            .filter(|a| a.contains('@'))
        else {
            continue;
        };
        if a["type"].as_str() == Some("resource") {
            continue;
        }
        let name = a["emailAddress"]["name"]
            .as_str()
            .unwrap_or("")
            .replace('"', "");
        let partstat = match a["status"]["response"].as_str() {
            Some("accepted") | Some("organizer") => "ACCEPTED",
            Some("tentativelyAccepted") => "TENTATIVE",
            Some("declined") => "DECLINED",
            _ => "NEEDS-ACTION",
        };
        l.push(format!(
            "ATTENDEE;CN=\"{name}\";PARTSTAT={partstat}:mailto:{addr}"
        ));
    }
    if e["isReminderOn"].as_bool().unwrap_or(false)
        && let Some(m) = e["reminderMinutesBeforeStart"].as_i64()
    {
        l.extend([
            "BEGIN:VALARM".into(),
            "ACTION:DISPLAY".into(),
            "DESCRIPTION:Reminder".into(),
            format!("TRIGGER:-PT{m}M"),
            "END:VALARM".into(),
        ]);
    }
    l.extend(["END:VEVENT".into(), "END:VCALENDAR".into()]);
    Some(l.join("\r\n") + "\r\n")
}

/// The master VEVENT as a Graph event body.
pub fn to_graph(e: &ics::IcsEvent) -> Result<Value, RemoteError> {
    let tz: Tz = e.tz.parse().unwrap_or(Tz::UTC);
    let (start, end) = if e.all_day {
        let d = |t: DateTime<Utc>| format!("{}T00:00:00", t.with_timezone(&tz).date_naive());
        (d(e.starts_at), d(e.ends_at))
    } else {
        let d = |t: DateTime<Utc>| t.format("%Y-%m-%dT%H:%M:%S").to_string();
        (d(e.starts_at), d(e.ends_at))
    };
    let mut body = json!({
        "subject": e.title,
        "body": {"contentType": "text", "content": e.notes},
        "location": {"displayName": e.location},
        "isAllDay": e.all_day,
        "start": {"dateTime": start, "timeZone": "UTC"},
        "end": {"dateTime": end, "timeZone": "UTC"},
        "isReminderOn": !e.reminders.is_empty(),
    });
    if let Some(m) = e.reminders.first() {
        body["reminderMinutesBeforeStart"] = json!(m);
    }
    // Outlook emails the guests itself.
    body["attendees"] = json!(
        e.attendees
            .iter()
            .filter(|a| e
                .organizer
                .as_ref()
                .is_none_or(|o| !o.email.eq_ignore_ascii_case(&a.email)))
            .map(|a| json!({
                "emailAddress": {"address": a.email, "name": a.name},
                "type": "required",
            }))
            .collect::<Vec<_>>()
    );
    body["recurrence"] = match &e.rrule {
        Some(rule) => rrule_to_graph(rule, e.starts_at.with_timezone(&tz).date_naive(), tz)?,
        None => Value::Null,
    };
    Ok(body)
}

const DAYS: [(&str, &str); 7] = [
    ("MO", "monday"),
    ("TU", "tuesday"),
    ("WE", "wednesday"),
    ("TH", "thursday"),
    ("FR", "friday"),
    ("SA", "saturday"),
    ("SU", "sunday"),
];
const INDEX: [(i32, &str); 5] = [
    (1, "first"),
    (2, "second"),
    (3, "third"),
    (4, "fourth"),
    (-1, "last"),
];

fn day_name(code: &str) -> Option<&'static str> {
    DAYS.iter().find(|(c, _)| *c == code).map(|(_, n)| *n)
}

fn day_code(name: &str) -> Option<&'static str> {
    DAYS.iter().find(|(_, n)| *n == name).map(|(c, _)| *c)
}

fn weekday_code(d: NaiveDate) -> &'static str {
    use chrono::Datelike;
    DAYS[d.weekday().num_days_from_monday() as usize].0
}

/// An RRULE as a Graph recurrence. Rules Graph can't express are refused.
pub fn rrule_to_graph(rule: &str, start: NaiveDate, tz: Tz) -> Result<Value, RemoteError> {
    use chrono::Datelike;
    let unsupported = || RemoteError::Other("this repeat can't be saved to Microsoft".into());
    let mut parts = std::collections::HashMap::new();
    for p in rule
        .trim_start_matches("RRULE:")
        .split(';')
        .filter(|p| !p.is_empty())
    {
        let (k, v) = p.split_once('=').ok_or_else(unsupported)?;
        parts.insert(k.to_uppercase(), v.to_uppercase());
    }
    for k in parts.keys() {
        if ![
            "FREQ",
            "INTERVAL",
            "BYDAY",
            "BYMONTHDAY",
            "BYMONTH",
            "COUNT",
            "UNTIL",
            "WKST",
            "BYSETPOS",
        ]
        .contains(&k.as_str())
        {
            return Err(unsupported());
        }
    }
    let interval: i64 = parts
        .get("INTERVAL")
        .map_or(Ok(1), |i| i.parse())
        .map_err(|_| unsupported())?;
    // BYDAY entries split into an optional ordinal and a day: "2TU", "-1FR", "MO".
    let byday: Vec<(Option<i32>, String)> = parts
        .get("BYDAY")
        .map(|d| {
            d.split(',')
                .map(|x| {
                    let split = x.len().saturating_sub(2);
                    let (n, day) = x.split_at(split);
                    (n.parse().ok(), day.to_string())
                })
                .collect()
        })
        .unwrap_or_default();
    let setpos: Option<i32> = parts.get("BYSETPOS").and_then(|p| p.parse().ok());
    let days = |list: &[(Option<i32>, String)]| -> Result<Vec<&'static str>, RemoteError> {
        list.iter()
            .map(|(_, d)| day_name(d).ok_or_else(unsupported))
            .collect()
    };
    let index_name = |n: i32| {
        INDEX
            .iter()
            .find(|(i, _)| *i == n)
            .map(|(_, s)| *s)
            .ok_or_else(unsupported)
    };
    let relative = || -> Result<Option<(Vec<&'static str>, &'static str)>, RemoteError> {
        match (byday.as_slice(), setpos) {
            ([], _) => Ok(None),
            ([(Some(n), _)], None) => Ok(Some((days(&byday)?, index_name(*n)?))),
            (list, Some(n)) if list.iter().all(|(o, _)| o.is_none()) => {
                Ok(Some((days(list)?, index_name(n)?)))
            }
            _ => Err(unsupported()),
        }
    };
    let month: u32 = parts
        .get("BYMONTH")
        .map_or(Ok(start.month()), |m| m.parse())
        .map_err(|_| unsupported())?;
    let day_of_month: u32 = parts
        .get("BYMONTHDAY")
        .map_or(Ok(start.day()), |m| m.parse())
        .map_err(|_| unsupported())?;
    let pattern = match parts.get("FREQ").map(String::as_str) {
        Some("DAILY") if byday.is_empty() => json!({"type": "daily", "interval": interval}),
        Some("WEEKLY") => {
            if byday.iter().any(|(n, _)| n.is_some()) {
                return Err(unsupported());
            }
            let list = if byday.is_empty() {
                vec![day_name(weekday_code(start)).expect("weekday")]
            } else {
                days(&byday)?
            };
            json!({"type": "weekly", "interval": interval, "daysOfWeek": list,
                   "firstDayOfWeek": parts.get("WKST").and_then(|w| day_name(w)).unwrap_or("monday")})
        }
        Some("MONTHLY") => match relative()? {
            Some((list, index)) => {
                json!({"type": "relativeMonthly", "interval": interval, "daysOfWeek": list, "index": index})
            }
            None => {
                json!({"type": "absoluteMonthly", "interval": interval, "dayOfMonth": day_of_month})
            }
        },
        Some("YEARLY") => match relative()? {
            Some((list, index)) => json!({"type": "relativeYearly", "interval": interval,
                                          "daysOfWeek": list, "index": index, "month": month}),
            None => json!({"type": "absoluteYearly", "interval": interval,
                           "dayOfMonth": day_of_month, "month": month}),
        },
        _ => return Err(unsupported()),
    };
    let start_date = start.format("%Y-%m-%d").to_string();
    let range = if let Some(c) = parts.get("COUNT") {
        json!({"type": "numbered", "startDate": start_date,
               "numberOfOccurrences": c.parse::<i64>().map_err(|_| unsupported())?})
    } else if let Some(u) = parts.get("UNTIL") {
        let date = if u.len() >= 15 && u.ends_with('Z') {
            NaiveDateTime::parse_from_str(&u[..15], "%Y%m%dT%H%M%S")
                .map(|n| Utc.from_utc_datetime(&n).with_timezone(&tz).date_naive())
                .map_err(|_| unsupported())?
        } else {
            NaiveDate::parse_from_str(&u[..8.min(u.len())], "%Y%m%d").map_err(|_| unsupported())?
        };
        json!({"type": "endDate", "startDate": start_date, "endDate": date.format("%Y-%m-%d").to_string()})
    } else {
        json!({"type": "noEnd", "startDate": start_date})
    };
    Ok(json!({"pattern": pattern, "range": range}))
}

/// A Graph recurrence as an RRULE.
pub fn rrule_from_graph(r: &Value, all_day: bool) -> Option<String> {
    let p = &r["pattern"];
    let kind = p["type"].as_str()?;
    let interval = p["interval"].as_i64().unwrap_or(1).max(1);
    let days: Vec<&str> = p["daysOfWeek"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|d| d.as_str().and_then(day_code))
                .collect()
        })
        .unwrap_or_default();
    let index = p["index"]
        .as_str()
        .and_then(|i| INDEX.iter().find(|(_, s)| *s == i).map(|(n, _)| *n))
        .unwrap_or(1);
    let mut rule = match kind {
        "daily" => "FREQ=DAILY".to_string(),
        "weekly" => format!("FREQ=WEEKLY;BYDAY={}", days.join(",")),
        "absoluteMonthly" => format!("FREQ=MONTHLY;BYMONTHDAY={}", p["dayOfMonth"].as_i64()?),
        "relativeMonthly" if days.len() == 1 => format!("FREQ=MONTHLY;BYDAY={index}{}", days[0]),
        "relativeMonthly" => format!("FREQ=MONTHLY;BYDAY={};BYSETPOS={index}", days.join(",")),
        "absoluteYearly" => format!(
            "FREQ=YEARLY;BYMONTH={};BYMONTHDAY={}",
            p["month"].as_i64()?,
            p["dayOfMonth"].as_i64()?
        ),
        "relativeYearly" => format!(
            "FREQ=YEARLY;BYMONTH={};BYDAY={index}{}",
            p["month"].as_i64()?,
            days.first()?
        ),
        _ => return None,
    };
    if interval > 1 {
        rule.push_str(&format!(";INTERVAL={interval}"));
    }
    let range = &r["range"];
    match range["type"].as_str() {
        Some("numbered") => rule.push_str(&format!(
            ";COUNT={}",
            range["numberOfOccurrences"].as_i64()?
        )),
        Some("endDate") => {
            let d = NaiveDate::parse_from_str(range["endDate"].as_str()?, "%Y-%m-%d").ok()?;
            if all_day {
                rule.push_str(&format!(";UNTIL={}", d.format("%Y%m%d")));
            } else {
                rule.push_str(&format!(";UNTIL={}T235959Z", d.format("%Y%m%d")));
            }
        }
        _ => {}
    }
    Some(rule)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn rrules_round_trip_through_graph() {
        let z = Tz::Europe__Zurich;
        for (rule, start) in [
            ("FREQ=DAILY;COUNT=5", "2026-12-23"),
            ("FREQ=WEEKLY;BYDAY=MO,WE", "2026-12-23"),
            ("FREQ=MONTHLY;BYMONTHDAY=15;INTERVAL=2", "2026-12-15"),
            ("FREQ=MONTHLY;BYDAY=-1FR", "2026-12-25"),
            ("FREQ=YEARLY;BYMONTH=12;BYMONTHDAY=24", "2026-12-24"),
            ("FREQ=YEARLY;BYMONTH=11;BYDAY=4TH", "2026-11-26"),
        ] {
            let g = rrule_to_graph(rule, d(start), z).unwrap();
            assert_eq!(rrule_from_graph(&g, false).unwrap(), rule, "{g}");
        }
        // A plain weekly rule takes the start's weekday.
        let g = rrule_to_graph("FREQ=WEEKLY", d("2026-12-23"), z).unwrap();
        assert_eq!(g["pattern"]["daysOfWeek"], json!(["wednesday"]));
        let g = rrule_to_graph("FREQ=DAILY;UNTIL=20261231T225959Z", d("2026-12-23"), z).unwrap();
        assert_eq!(g["range"]["endDate"], "2026-12-31");
        assert!(rrule_to_graph("FREQ=HOURLY", d("2026-12-23"), z).is_err());
        assert!(rrule_to_graph("FREQ=MONTHLY;BYDAY=1MO,3MO", d("2026-12-23"), z).is_err());
    }

    #[test]
    fn graph_events_become_objects() {
        let e = json!({
            "id": "AAMk=", "changeKey": "ck1", "iCalUId": "040000-uid",
            "subject": "Team, sync", "body": {"content": "Notes\nhere"},
            "location": {"displayName": "Room 1"},
            "start": {"dateTime": "2026-12-23T08:00:00.0000000", "timeZone": "UTC"},
            "end": {"dateTime": "2026-12-23T09:00:00.0000000", "timeZone": "UTC"},
            "isAllDay": false, "originalStartTimeZone": "W. Europe Standard Time",
            "recurrence": {"pattern": {"type": "weekly", "interval": 1, "daysOfWeek": ["wednesday"]},
                           "range": {"type": "noEnd", "startDate": "2026-12-23"}},
            "isReminderOn": true, "reminderMinutesBeforeStart": 15, "type": "seriesMaster"
        });
        let text = to_ics(&e).unwrap();
        let obj = ics::parse_object(&text, Tz::UTC).unwrap();
        let ev = &obj.events[0];
        assert_eq!(ev.uid, "040000-uid");
        assert_eq!(ev.title, "Team, sync");
        assert_eq!(ev.notes, "Notes\nhere");
        assert_eq!(ev.tz, "Europe/Zurich");
        assert_eq!(
            ev.starts_at,
            Utc.with_ymd_and_hms(2026, 12, 23, 8, 0, 0).unwrap()
        );
        assert_eq!(ev.rrule.as_deref(), Some("FREQ=WEEKLY;BYDAY=WE"));
        assert_eq!(ev.reminders, vec![15]);

        let back = to_graph(ev).unwrap();
        assert_eq!(back["start"]["dateTime"], "2026-12-23T08:00:00");
        assert_eq!(
            back["recurrence"]["pattern"]["daysOfWeek"],
            json!(["wednesday"])
        );
        assert_eq!(back["reminderMinutesBeforeStart"], 15);
    }

    #[test]
    fn graph_guests_and_teams_links_round_trip() {
        let e = json!({
            "id": "AAMk=", "iCalUId": "uid-2", "subject": "Review",
            "start": {"dateTime": "2026-12-23T08:00:00", "timeZone": "UTC"},
            "end": {"dateTime": "2026-12-23T09:00:00", "timeZone": "UTC"},
            "organizer": {"emailAddress": {"address": "ann@example.com", "name": "Ann"}},
            "attendees": [
                {"emailAddress": {"address": "bob@example.com", "name": "Bob"},
                 "status": {"response": "tentativelyAccepted"}, "type": "required"},
                {"emailAddress": {"address": "room@example.com", "name": "Room"},
                 "status": {"response": "none"}, "type": "resource"}
            ],
            "onlineMeeting": {"joinUrl": "https://teams.microsoft.com/l/meetup-join/x"}
        });
        let text = to_ics(&e).unwrap();
        let obj = ics::parse_object(&text, Tz::UTC).unwrap();
        let ev = &obj.events[0];
        assert_eq!(ev.organizer.as_ref().unwrap().email, "ann@example.com");
        assert_eq!(ev.attendees.len(), 1);
        assert_eq!(ev.attendees[0].email, "bob@example.com");
        assert_eq!(ev.attendees[0].partstat, "tentative");
        assert_eq!(
            ev.meeting_url.as_deref(),
            Some("https://teams.microsoft.com/l/meetup-join/x")
        );
        let back = to_graph(ev).unwrap();
        assert_eq!(
            back["attendees"][0]["emailAddress"]["address"],
            "bob@example.com"
        );
    }
}
