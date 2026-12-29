//! Assistant tools of the Calendar app.

use crate::assistant::{
    ToolCtx, amount, date_schema, new_item_space, new_item_space_schema, obj, parse, parse_id,
    parse_time, spec,
};
use crate::calendar::{
    self,
    calendars::{self, AgentAccess, Calendar},
    meetings,
    scheduling::NewGuest,
};
use crate::error::{Error, Result};
use crate::ics::local_to_utc;
use chrono::{Days, NaiveDate, NaiveTime};
use chrono_tz::Tz;
use homy_ai::ToolSpec;
use serde::Deserialize;
use serde_json::{Value, json};

/// Tools that create or change data (left out for read-only members).
pub const WRITES: &[&str] = &["add_event", "update_event", "delete_event"];

fn time_props() -> Value {
    json!({
        "date": date_schema(),
        "start_time": {"type": "string", "description": "HH:MM, local time; without it the event is all-day"},
        "end_time": {"type": "string", "description": "HH:MM; default one hour after the start"},
        "end_date": {"type": "string", "description": "YYYY-MM-DD, for events over several days"},
        "location": {"type": "string"},
        "notes": {"type": "string"},
        "repeat": {"type": "string", "enum": ["none", "daily", "weekly", "monthly", "yearly"]},
        "calendar": {"type": "string", "description": "Name or id of a calendar with write access (see `calendars`)"},
        "invite": {"type": "array", "items": {"type": "string"}, "description": "Email addresses to invite (household members see it in Homy, others get an email)"},
        "meeting": {"type": "boolean", "description": "Add a video meeting link (Jitsi)"}
    })
}

pub fn tools() -> Vec<ToolSpec> {
    let mut add = time_props();
    add["title"] = json!({"type": "string"});
    add["space"] = new_item_space_schema();
    let mut upd = time_props();
    upd["id"] = json!({"type": "string", "description": "The event's ref_id from `calendar`"});
    upd["title"] = json!({"type": "string"});
    vec![
        spec(
            "calendars",
            "The calendars the assistant may use, with their space (family or mine) and access \
             (read, or write to add, change and delete events).",
            obj(json!({}), &[]),
        ),
        spec(
            "calendar",
            "Events between two days (at most 62 days) from the calendars the assistant may read, \
             with the bills due, subscription renewals and birthdays of the apps that are on.",
            obj(
                json!({"from": date_schema(), "to": date_schema()}),
                &["from", "to"],
            ),
        ),
        spec(
            "add_event",
            "Add an event to a calendar with write access (default: the default calendar \
             of `space`). Without start_time it is an all-day event.",
            obj(add, &["title", "date"]),
        ),
        spec(
            "update_event",
            "Change an event of a calendar with write access; only the fields given change. \
             Giving a date or times replaces the event's times. A calendar moves it.",
            obj(upd, &["id"]),
        ),
        spec(
            "delete_event",
            "Delete an event (the whole series if it repeats) from a calendar with write access.",
            obj(json!({"id": {"type": "string"}}), &["id"]),
        ),
    ]
}

/// The calendars agents may see (access read or write).
async fn agent_calendars(ctx: &ToolCtx<'_>) -> Result<Vec<Calendar>> {
    Ok(calendars::list(ctx.db, &ctx.viewer)
        .await?
        .into_iter()
        .filter(|c| c.access() != AgentAccess::None)
        .collect())
}

/// A calendar agents may write to, by name or id; else the default of the space.
async fn writable(ctx: &ToolCtx<'_>, name: Option<&str>, space: Option<&str>) -> Result<Calendar> {
    let name = name.map(str::trim).filter(|n| !n.is_empty());
    // Its default calendar exists before the list is read.
    let default = match name {
        Some(_) => None,
        None => {
            let space = new_item_space(ctx, space).await?;
            Some(calendars::ensure_default(ctx.db, ctx.household_id, space).await?)
        }
    };
    let cals = agent_calendars(ctx).await?;
    let cal = match name {
        Some(n) => cals
            .iter()
            .find(|c| c.id.to_string() == n)
            .or_else(|| cals.iter().find(|c| c.name.eq_ignore_ascii_case(n)))
            .ok_or_else(|| {
                Error::validation(format!("no calendar named {n} is open to the assistant"))
            })?,
        None => cals.iter().find(|c| Some(c.id) == default).ok_or_else(|| {
            Error::Forbidden(
                "the default calendar is closed to the assistant; name a calendar".into(),
            )
        })?,
    };
    if cal.access() != AgentAccess::Write || cal.read_only() {
        return Err(Error::Forbidden(format!(
            "the assistant can only read the calendar {}",
            cal.name
        )));
    }
    Ok(cal.clone())
}

fn occurrence_json(
    o: &calendar::Occurrence,
    tz: Tz,
    cals: &[Calendar],
    viewer: &crate::spaces::Viewer,
) -> Value {
    let time = (!o.all_day).then(|| {
        format!(
            "{}–{}",
            o.starts_at.with_timezone(&tz).format("%H:%M"),
            o.ends_at.with_timezone(&tz).format("%H:%M")
        )
    });
    let mut v = json!({
        "kind": o.kind,
        "ref_id": o.ref_id,
        "title": o.title,
        "date": o.date,
        "time": time.unwrap_or_else(|| "all day".into()),
    });
    if let Some(c) = o
        .calendar_id
        .and_then(|id| cals.iter().find(|c| c.id == id))
    {
        v["calendar"] = json!(c.name);
        if c.access() == AgentAccess::Read {
            v["read_only"] = json!(true);
        }
    }
    if o.space_id.is_some_and(|s| !viewer.is_family(s)) {
        v["private"] = json!(true);
    }
    if o.end_date != o.date {
        v["end_date"] = json!(o.end_date);
    }
    if !o.location.is_empty() {
        v["location"] = json!(o.location);
    }
    if let (Some(a), Some(c)) = (o.amount_minor, &o.currency) {
        v["amount"] = json!(amount(a, c));
    }
    if let Some(age) = o.age {
        v["age"] = json!(age);
    }
    if o.recurring && o.kind == "event" {
        v["recurring"] = json!(true);
    }
    v
}

#[derive(Deserialize)]
struct RangeInput {
    from: NaiveDate,
    to: NaiveDate,
}

#[derive(Deserialize)]
struct Times {
    date: Option<NaiveDate>,
    start_time: Option<String>,
    end_time: Option<String>,
    end_date: Option<NaiveDate>,
}

#[derive(Deserialize)]
struct EventInput {
    title: String,
    #[serde(flatten)]
    times: Times,
    #[serde(default)]
    location: String,
    #[serde(default)]
    notes: String,
    repeat: Option<String>,
    calendar: Option<String>,
    space: Option<String>,
    /// What agents sent before `space`: kept, so nothing meant to be private is shared.
    #[serde(default)]
    private: bool,
    #[serde(default)]
    invite: Vec<String>,
    #[serde(default)]
    meeting: bool,
}

#[derive(Deserialize)]
struct UpdateInput {
    id: String,
    title: Option<String>,
    #[serde(flatten)]
    times: Times,
    location: Option<String>,
    notes: Option<String>,
    repeat: Option<String>,
    calendar: Option<String>,
    #[serde(default)]
    invite: Vec<String>,
    #[serde(default)]
    meeting: bool,
}

#[derive(Deserialize)]
struct IdInput {
    id: String,
}

fn trimmed(s: &Option<String>) -> Option<&str> {
    s.as_deref().map(str::trim).filter(|t| !t.is_empty())
}

/// `(all_day, starts_at, ends_at)` from a date and optional times, in the member's zone.
fn times(
    t: &Times,
    date: NaiveDate,
    tz: Tz,
) -> Result<(
    bool,
    chrono::DateTime<chrono::Utc>,
    chrono::DateTime<chrono::Utc>,
)> {
    Ok(match trimmed(&t.start_time) {
        None => {
            let last = t.end_date.unwrap_or(date).max(date);
            let s = local_to_utc(date.and_time(NaiveTime::MIN), tz);
            let e = local_to_utc((last + Days::new(1)).and_time(NaiveTime::MIN), tz);
            (true, s, e)
        }
        Some(st) => {
            let s = local_to_utc(date.and_time(parse_time(st)?), tz);
            let e = match trimmed(&t.end_time) {
                Some(et) => local_to_utc(t.end_date.unwrap_or(date).and_time(parse_time(et)?), tz),
                None => s + chrono::Duration::hours(1),
            };
            (false, s, e)
        }
    })
}

fn rrule_of(repeat: &str) -> Result<Option<String>> {
    match repeat {
        "none" | "" => Ok(None),
        r @ ("daily" | "weekly" | "monthly" | "yearly") => {
            Ok(Some(format!("FREQ={}", r.to_uppercase())))
        }
        _ => Err(Error::validation(
            "repeat must be none, daily, weekly, monthly or yearly",
        )),
    }
}

fn event_json(ev: &calendar::Event, tz: Tz, cal: &str) -> Value {
    json!({
        "id": ev.id,
        "title": ev.title,
        "calendar": cal,
        "date": ev.starts_at.with_timezone(&tz).date_naive(),
        "time": (!ev.all_day).then(|| ev.starts_at.with_timezone(&tz).format("%H:%M").to_string()),
        "repeats": ev.rrule,
        "guests": ev.guests.iter().map(|g| json!({"email": g.email, "answer": g.partstat})).collect::<Vec<_>>(),
        "meeting": ev.meeting_url,
    })
}

async fn range(ctx: &ToolCtx<'_>, from: NaiveDate, to: NaiveDate) -> Result<Vec<Value>> {
    let cals = agent_calendars(ctx).await?;
    let items = calendar::range_in(
        ctx.db,
        &ctx.viewer,
        ctx.apps,
        calendar::RangeQuery {
            from,
            to,
            tz: Some(ctx.tz.name().into()),
            space: None,
            calendars: None,
            todo: None,
        },
        &cals,
        false,
    )
    .await?;
    // Birthdays of contacts in address books closed to agents stay out.
    let closed = if ctx.apps.contains(crate::apps::AppId::Contacts) {
        crate::contacts::closed_to_agents(ctx.db, &ctx.viewer).await?
    } else {
        vec![]
    };
    Ok(items
        .iter()
        .filter(|o| !(o.kind == "birthday" && closed.contains(&o.ref_id)))
        .map(|o| occurrence_json(o, ctx.tz, &cals, &ctx.viewer))
        .collect())
}

/// An event in a calendar agents may write to.
async fn writable_event(ctx: &ToolCtx<'_>, id: &str) -> Result<(calendar::Event, Calendar)> {
    let ev = calendar::get(ctx.db, &ctx.viewer, parse_id(id)?).await?;
    let cal = agent_calendars(ctx)
        .await?
        .into_iter()
        .find(|c| c.id == ev.calendar_id)
        .ok_or_else(|| Error::not_found("event"))?;
    let cal = writable(ctx, Some(&cal.id.to_string()), None).await?;
    Ok((ev, cal))
}

pub async fn call(ctx: &ToolCtx<'_>, name: &str, input: Value) -> Result<Value> {
    match name {
        "calendars" => {
            let cals = agent_calendars(ctx).await?;
            Ok(json!({"calendars": cals.iter().map(|c| json!({
                "id": c.id,
                "name": c.name,
                "space": ctx.viewer.word(c.space_id),
                "access": if c.read_only() { "read" } else { c.access().as_str() },
                "default": c.is_default,
            })).collect::<Vec<_>>()}))
        }
        "calendar" => {
            let i: RangeInput = parse(input)?;
            if i.to < i.from || (i.to - i.from).num_days() > 62 {
                return Err(Error::validation("the range must be 0 to 62 days"));
            }
            Ok(json!({"items": range(ctx, i.from, i.to).await?}))
        }
        "add_event" => {
            let i: EventInput = parse(input)?;
            let date = i
                .times
                .date
                .ok_or_else(|| Error::validation("date is required"))?;
            let cal = writable(
                ctx,
                i.calendar.as_deref(),
                i.space.as_deref().or(i.private.then_some("mine")),
            )
            .await?;
            let (all_day, starts_at, ends_at) = times(&i.times, date, ctx.tz)?;
            let meeting_url = match i.meeting {
                true => Some(meetings::jitsi_link(ctx.db, ctx.household_id).await?),
                false => None,
            };
            let guests = i
                .invite
                .iter()
                .map(|e| NewGuest {
                    email: e.clone(),
                    name: String::new(),
                })
                .collect();
            let ev = calendar::create(
                ctx.db,
                &ctx.viewer,
                calendar::NewEvent {
                    title: i.title,
                    starts_at,
                    ends_at: Some(ends_at),
                    all_day,
                    tz: Some(ctx.tz.name().into()),
                    location: i.location,
                    notes: i.notes,
                    rrule: rrule_of(i.repeat.as_deref().unwrap_or("none"))?,
                    reminders: None,
                    calendar_id: Some(cal.id),
                    space: None,
                    guests,
                    meeting_url,
                    ..Default::default()
                },
            )
            .await?;
            Ok(json!({"created": event_json(&ev, ctx.tz, &cal.name)}))
        }
        "update_event" => {
            let i: UpdateInput = parse(input)?;
            let (ev, mut cal) = writable_event(ctx, &i.id).await?;
            if i.calendar.is_some() {
                cal = writable(ctx, i.calendar.as_deref(), None).await?;
            }
            let timed = i.times.date.is_some()
                || trimmed(&i.times.start_time).is_some()
                || trimmed(&i.times.end_time).is_some()
                || i.times.end_date.is_some();
            let (mut all_day, mut starts_at, mut ends_at) = (None, None, None);
            if timed {
                let tz = ctx.tz;
                let date = i
                    .times
                    .date
                    .unwrap_or_else(|| ev.starts_at.with_timezone(&tz).date_naive());
                // Keep the current times unless new ones are given.
                let t = Times {
                    date: Some(date),
                    start_time: i.times.start_time.clone().or_else(|| {
                        (!ev.all_day)
                            .then(|| ev.starts_at.with_timezone(&tz).format("%H:%M").to_string())
                    }),
                    end_time: i.times.end_time.clone(),
                    end_date: i.times.end_date,
                };
                let (a, s, e) = times(&t, date, tz)?;
                // Same length as before when only the start moves.
                let e = if !a && trimmed(&i.times.end_time).is_none() && !ev.all_day {
                    s + (ev.ends_at - ev.starts_at)
                } else {
                    e
                };
                (all_day, starts_at, ends_at) = (Some(a), Some(s), Some(e));
            }
            // Invites add to the current guests.
            let guests = (!i.invite.is_empty()).then(|| {
                let mut list: Vec<NewGuest> = ev
                    .guests
                    .iter()
                    .map(|g| NewGuest {
                        email: g.email.clone(),
                        name: g.name.clone(),
                    })
                    .collect();
                list.extend(i.invite.iter().map(|e| NewGuest {
                    email: e.clone(),
                    name: String::new(),
                }));
                list
            });
            let meeting_url = match (i.meeting, &ev.meeting_url) {
                (true, None) => Some(Some(meetings::jitsi_link(ctx.db, ctx.household_id).await?)),
                _ => None,
            };
            let ev = calendar::update(
                ctx.db,
                &ctx.viewer,
                ev.id,
                calendar::UpdateEvent {
                    title: i.title,
                    starts_at,
                    ends_at,
                    all_day,
                    tz: timed.then(|| ctx.tz.name().to_string()),
                    location: i.location,
                    notes: i.notes,
                    rrule: i.repeat.as_deref().map(rrule_of).transpose()?,
                    reminders: None,
                    calendar_id: Some(cal.id),
                    space: None,
                    guests,
                    meeting_url,
                    ..Default::default()
                },
            )
            .await?;
            Ok(json!({"updated": event_json(&ev, ctx.tz, &cal.name)}))
        }
        "delete_event" => {
            let i: IdInput = parse(input)?;
            let (ev, _) = writable_event(ctx, &i.id).await?;
            calendar::delete(ctx.db, &ctx.viewer, ev.id).await?;
            Ok(json!({"deleted": ev.id, "title": ev.title}))
        }
        other => Err(Error::validation(format!("unknown tool: {other}"))),
    }
}

/// The next seven days for the assistant's overview.
pub async fn overview(ctx: &ToolCtx<'_>) -> Result<Value> {
    let today = ctx.today();
    Ok(json!(range(ctx, today, today + Days::new(6)).await?))
}
