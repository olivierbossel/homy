//! Assistant tools of the Shopping app.

use crate::assistant::{ToolCtx, obj, parse, spec};
use crate::error::{Error, Result};
use crate::shopping;
use homy_ai::ToolSpec;
use serde::Deserialize;
use serde_json::{Value, json};

/// Tools that create or change data (left out for read-only members).
pub const WRITES: &[&str] = &["add_shopping_items"];

pub fn tools() -> Vec<ToolSpec> {
    vec![
        spec(
            "shopping_list",
            "The items still to buy on a shopping list, by aisle, and the names of the other lists.",
            obj(
                json!({"list": {"type": "string", "description": "List name; default the first list"}}),
                &[],
            ),
        ),
        spec(
            "add_shopping_items",
            "Add items to a shopping list from free text, e.g. \"milk, 2 kg apples, eggs x6\". \
             Items already on the list are skipped.",
            obj(
                json!({"text": {"type": "string"}, "list": {"type": "string", "description": "List name; default the first list"}}),
                &["text"],
            ),
        ),
    ]
}

#[derive(Deserialize)]
struct ListInput {
    list: Option<String>,
    #[serde(default)]
    text: String,
}

async fn pick_list(
    ctx: &ToolCtx<'_>,
    name: Option<&str>,
) -> Result<(shopping::ShoppingList, Vec<shopping::ShoppingList>)> {
    let lists = shopping::lists(ctx.db, &ctx.viewer, "Groceries").await?;
    let wanted = name
        .map(|n| n.trim().to_lowercase())
        .filter(|n| !n.is_empty());
    let chosen = match &wanted {
        Some(w) => lists
            .iter()
            .find(|l| l.name.to_lowercase() == *w)
            .or_else(|| {
                lists
                    .iter()
                    .find(|l| l.name.to_lowercase().contains(w.as_str()))
            })
            .ok_or_else(|| {
                Error::validation(format!(
                    "no list named \"{w}\"; lists: {}",
                    lists
                        .iter()
                        .map(|l| l.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            })?,
        None => lists
            .first()
            .ok_or_else(|| Error::not_found("shopping list"))?,
    };
    Ok((chosen.clone(), lists))
}

pub async fn call(ctx: &ToolCtx<'_>, name: &str, input: Value) -> Result<Value> {
    match name {
        "shopping_list" => {
            let i: ListInput = parse(input)?;
            let (list, all) = pick_list(ctx, i.list.as_deref()).await?;
            let items = shopping::items(ctx.db, &ctx.viewer, list.id).await?;
            Ok(json!({
                "list": list.name,
                "list_id": list.id,
                "to_buy": items.iter().filter(|i| !i.checked).map(|i| json!({"name": i.name, "quantity": i.quantity, "aisle": i.aisle})).collect::<Vec<_>>(),
                "in_basket": items.iter().filter(|i| i.checked).count(),
                "other_lists": all.iter().filter(|l| l.id != list.id).map(|l| json!({"name": l.name, "to_buy": l.open_count})).collect::<Vec<_>>(),
            }))
        }
        "add_shopping_items" => {
            let i: ListInput = parse(input)?;
            let (list, _) = pick_list(ctx, i.list.as_deref()).await?;
            let r = shopping::add(
                ctx.db,
                &ctx.viewer,
                list.id,
                shopping::AddItems { text: i.text },
            )
            .await?;
            Ok(json!({
                "list": list.name,
                "list_id": list.id,
                "added": r.added.iter().map(|i| if i.quantity.is_empty() { i.name.clone() } else { format!("{} ({})", i.name, i.quantity) }).collect::<Vec<_>>(),
                "already_on_list": r.skipped,
            }))
        }
        other => Err(Error::validation(format!("unknown tool: {other}"))),
    }
}

/// Items left to buy, for the assistant's overview.
pub async fn overview(ctx: &ToolCtx<'_>) -> Result<Value> {
    Ok(json!(shopping::open_count(ctx.db, &ctx.viewer).await?))
}
