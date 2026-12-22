//! Assistant tools of the Calendar app.

use crate::assistant::{ToolCtx, amount, date_schema, obj, parse, parse_time, spec};
use crate::calendar;
use crate::error::{Error, Result};
use crate::ics::local_to_utc;
use chrono::{Days, NaiveDate, NaiveTime};
use chrono_tz::Tz;
use homy_ai::ToolSpec;
use serde::Deserialize;
use serde_json::{Value, json};

/// Tools that create or change data (left out for read-only members).
pub const WRITES: &[&str] = &["add_event"];

pub fn tools() -> Vec<ToolSpec> {
    vec![
        spec(
            "calendar",
            "Events between two days (at most 62 days), with the bills due, subscription renewals \
             and birthdays of the apps that are on.",
            obj(
                json!({"from": date_schema(), "to": date_schema()}),
                &["from", "to"],
            ),
        ),
        spec(
            "add_event",
            "Add an event to the household calendar. Without start_time it is an all-day event.",
            obj(
                json!({
                    "title": {"type": "string"},
                    "date": date_schema(),
                    "start_time": {"type": "string", "description": "HH:MM, local time"},
                    "end_time": {"type": "string", "description": "HH:MM; default one hour after the start"},
                    "end_date": {"type": "string", "description": "YYYY-MM-DD, for events over several days"},
                    "location": {"type": "string"},
                    "notes": {"type": "string"},
                    "repeat": {"type": "string", "enum": ["none", "daily", "weekly", "monthly", "yearly"]},
                    "private": {"type": "boolean", "description": "Only in the member's own calendar instead of the family's (default false)"}
                }),
                &["title", "date"],
            ),
        ),
    ]
}

fn occurrence_json(o: &calendar::Occurrence, tz: Tz) -> Value {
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
    if o.owner_id.is_some() {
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
struct EventInput {
    title: String,
    date: NaiveDate,
    start_time: Option<String>,
    end_time: Option<String>,
    end_date: Option<NaiveDate>,
    #[serde(default)]
    location: String,
    #[serde(default)]
    notes: String,
    repeat: Option<String>,
    #[serde(default)]
    private: bool,
}

async fn range(ctx: &ToolCtx<'_>, from: NaiveDate, to: NaiveDate) -> Result<Vec<Value>> {
    let items = calendar::range(
        ctx.db,
        &ctx.viewer,
        ctx.apps,
        calendar::RangeQuery {
            from,
            to,
            tz: Some(ctx.tz.name().into()),
            space: None,
        },
    )
    .await?;
    Ok(items.iter().map(|o| occurrence_json(o, ctx.tz)).collect())
}

pub async fn call(ctx: &ToolCtx<'_>, name: &str, input: Value) -> Result<Value> {
    match name {
        "calendar" => {
            let i: RangeInput = parse(input)?;
            if i.to < i.from || (i.to - i.from).num_days() > 62 {
                return Err(Error::validation("the range must be 0 to 62 days"));
            }
            Ok(json!({"items": range(ctx, i.from, i.to).await?}))
        }
        "add_event" => {
            let i: EventInput = parse(input)?;
            let start_time = i
                .start_time
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty());
            let (all_day, starts_at, ends_at) = match start_time {
                None => {
                    let last = i.end_date.unwrap_or(i.date).max(i.date);
                    let s = local_to_utc(i.date.and_time(NaiveTime::MIN), ctx.tz);
                    let e = local_to_utc((last + Days::new(1)).and_time(NaiveTime::MIN), ctx.tz);
                    (true, s, e)
                }
                Some(st) => {
                    let s = local_to_utc(i.date.and_time(parse_time(st)?), ctx.tz);
                    let e = match i
                        .end_time
                        .as_deref()
                        .map(str::trim)
                        .filter(|t| !t.is_empty())
                    {
                        Some(et) => local_to_utc(
                            i.end_date.unwrap_or(i.date).and_time(parse_time(et)?),
                            ctx.tz,
                        ),
                        None => s + chrono::Duration::hours(1),
                    };
                    (false, s, e)
                }
            };
            let rrule = match i.repeat.as_deref().unwrap_or("none") {
                "none" | "" => None,
                r @ ("daily" | "weekly" | "monthly" | "yearly") => {
                    Some(format!("FREQ={}", r.to_uppercase()))
                }
                _ => {
                    return Err(Error::validation(
                        "repeat must be none, daily, weekly, monthly or yearly",
                    ));
                }
            };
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
                    rrule,
                    space: Some(if i.private {
                        crate::spaces::Space::Mine
                    } else {
                        crate::spaces::Space::Family
                    }),
                },
            )
            .await?;
            Ok(json!({"created": {
                "id": ev.id,
                "title": ev.title,
                "date": ev.starts_at.with_timezone(&ctx.tz).date_naive(),
                "time": (!ev.all_day).then(|| ev.starts_at.with_timezone(&ctx.tz).format("%H:%M").to_string()),
                "repeats": ev.rrule,
            }}))
        }
        other => Err(Error::validation(format!("unknown tool: {other}"))),
    }
}

/// The next seven days for the assistant's overview.
pub async fn overview(ctx: &ToolCtx<'_>) -> Result<Value> {
    let today = ctx.today();
    Ok(json!(range(ctx, today, today + Days::new(6)).await?))
}
