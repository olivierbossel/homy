//! Assistant tools of the Rewards app.

use super::wins::RewardWin;
use super::{NewReward, Prize, RewardOffer, State, create, guardian, page, pocket};
use crate::assistant::{ToolCtx, amount, date_schema, obj, parse, spec};
use crate::error::{Error, Result};
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

/// Tools that create or change data (left out for read-only members).
pub const WRITES: &[&str] = &["offer_reward"];

/// Wins a tool lists, the latest ones.
const MAX_LISTED: usize = 30;

pub fn tools() -> Vec<homy_ai::ToolSpec> {
    let who = "A child's first name, for a parent; leave it out for the member";
    vec![
        spec(
            "rewards",
            "What a member can win (chores, tasks, challenges, chores several times in a row, goals of \
             the family), what they have won, and their pocket money; for parents also what waits for \
             their OK and what is to give.",
            obj(
                json!({"member": {"type": "string", "description": who}}),
                &[],
            ),
        ),
        spec(
            "offer_reward",
            "Offer a reward for a challenge, such as reading 5 books. The prize is an amount of money \
             or anything in words. For a chore or a task, set the reward of that chore or task instead.",
            obj(
                json!({
                    "title": {"type": "string", "description": "What to do"},
                    "member": {"type": "string", "description": "First name of the child who can win it, \
                        or \"anyone\"; leave it out for the member"},
                    "amount": {"type": "number", "description": "Money, in the household's currency"},
                    "prize": {"type": "string", "description": "Anything else, such as cinema tickets"},
                    "times": {"type": "integer", "minimum": 1, "maximum": 1000},
                    "until": date_schema()
                }),
                &["title"],
            ),
        ),
    ]
}

#[derive(Deserialize)]
struct Who {
    member: Option<String>,
}

#[derive(Deserialize)]
struct Offer {
    title: String,
    member: Option<String>,
    amount: Option<f64>,
    prize: Option<String>,
    times: Option<i32>,
    until: Option<NaiveDate>,
}

pub async fn call(ctx: &ToolCtx<'_>, name: &str, input: Value) -> Result<Value> {
    match name {
        "rewards" => {
            let i: Who = parse(input)?;
            show(ctx, i.member.as_deref()).await
        }
        "offer_reward" => {
            let i: Offer = parse(input)?;
            let auth = crate::members::context(ctx.db, ctx.household_id, ctx.user_id).await?;
            let user_id = match i.member.as_deref().map(str::trim) {
                Some(m) if m.eq_ignore_ascii_case("anyone") => None,
                m => Some(find(ctx, m).await?),
            };
            let currency = super::currency(ctx.db, ctx.household_id).await?;
            let reward = Prize {
                amount_minor: i.amount.map(|a| crate::money::from_major(a, &currency)),
                prize: i.prize,
            };
            let new = NewReward {
                kind: "challenge".into(),
                title: i.title.clone(),
                user_id,
                reward,
                target: i.times,
                chore_id: None,
                ends_on: i.until,
            };
            let id = create(ctx.db, &auth, new, ctx.today()).await?;
            Ok(json!({"offered": i.title, "id": id}))
        }
        other => Err(Error::validation(format!("unknown tool: {other}"))),
    }
}

/// A member whose page this one opens, by first name; themselves without one.
async fn find(ctx: &ToolCtx<'_>, name: Option<&str>) -> Result<Uuid> {
    let Some(name) = name.filter(|n| !n.is_empty() && !n.eq_ignore_ascii_case("me")) else {
        return Ok(ctx.user_id);
    };
    let auth = crate::members::context(ctx.db, ctx.household_id, ctx.user_id).await?;
    let people = pocket::members(ctx.db, &auth).await?;
    let wanted = name.to_lowercase();
    let is = |n: &str| {
        let n = n.to_lowercase();
        n == wanted || n.split_whitespace().next() == Some(wanted.as_str())
    };
    let found = people.iter().find(|(_, n)| is(n)).map(|(id, _)| *id);
    found.ok_or_else(|| {
        let names: Vec<&str> = people.iter().map(|(_, n)| n.as_str()).collect();
        Error::validation(format!("no page for {name}; there is {}", names.join(", ")))
    })
}

pub async fn overview(ctx: &ToolCtx<'_>) -> Result<Value> {
    show(ctx, None).await
}

async fn show(ctx: &ToolCtx<'_>, member: Option<&str>) -> Result<Value> {
    let auth = crate::members::context(ctx.db, ctx.household_id, ctx.user_id).await?;
    let id = find(ctx, member).await?;
    let p = page(ctx.db, &auth, Some(id), ctx.today()).await?;
    let currency = p.pocket.currency.as_str();
    let prize = |money: Option<i64>, words: &Option<String>| {
        words
            .clone()
            .or_else(|| money.map(|m| amount(m, currency)))
            .unwrap_or_default()
    };
    let offer = |o: &RewardOffer| {
        json!({
            "id": o.id, "kind": o.source, "title": o.title,
            "prize": prize(o.amount_minor, &o.prize),
            "progress": o.target.filter(|t| *t > 1).map(|t| format!("{} of {t}", o.progress)),
            "until": o.ends_on,
            "status": match o.state {
                State::Open => "to do",
                State::Waiting => "waiting for a parent",
                State::Rejected => "not accepted yet",
            },
        })
    };
    let win = |w: &RewardWin| {
        json!({
            "id": w.id, "who": w.user_name, "for": w.title, "prize": prize(w.amount_minor, &w.prize),
            "on": w.won_on, "to_give": w.prize.is_some() && w.given_at.is_none(),
        })
    };
    let mut out = json!({
        "member": p.member.name,
        "pocket_money": amount(p.pocket.balance_minor, currency),
        "allowance": p.pocket.allowance.as_ref()
            .map(|a| format!("{} every {}", amount(a.amount_minor, currency), a.every)),
        "can_win": p.to_win.iter().map(offer).collect::<Vec<_>>(),
        "won": p.won.iter().take(MAX_LISTED).map(win).collect::<Vec<_>>(),
    });
    if guardian(&auth) {
        out["waiting_for_ok"] = json!(p.to_approve.iter().map(win).collect::<Vec<_>>());
        out["children"] = json!(
            p.people
                .iter()
                .filter(|p| p.is_child)
                .map(|p| &p.name)
                .collect::<Vec<_>>()
        );
    }
    if !p.to_give.is_empty() {
        out["to_give"] = json!(p.to_give.iter().map(win).collect::<Vec<_>>());
    }
    Ok(out)
}
