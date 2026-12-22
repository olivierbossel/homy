//! Assistant tools of the Documents app.

use crate::assistant::{ToolCtx, obj, parse, spec};
use crate::documents;
use crate::error::{Error, Result};
use homy_ai::ToolSpec;
use serde::Deserialize;
use serde_json::{Value, json};

/// Tools that create or change data (left out for read-only members).
pub const WRITES: &[&str] = &[];

pub fn tools() -> Vec<ToolSpec> {
    vec![spec(
        "search_documents",
        "Search the household's documents (contracts, letters, receipts, manuals) by words or meaning.",
        obj(
            json!({"query": {"type": "string"}, "limit": {"type": "integer", "minimum": 1, "maximum": 20}}),
            &["query"],
        ),
    )]
}

#[derive(Deserialize)]
struct QueryInput {
    query: String,
    limit: Option<i64>,
}

pub async fn call(ctx: &ToolCtx<'_>, name: &str, input: Value) -> Result<Value> {
    match name {
        "search_documents" => {
            let i: QueryInput = parse(input)?;
            let page = documents::list(
                ctx.db,
                &ctx.viewer,
                documents::DocumentQuery {
                    q: Some(i.query),
                    limit: Some(i.limit.unwrap_or(8).clamp(1, 20)),
                    ..Default::default()
                },
                ctx.ai,
            )
            .await?;
            Ok(json!({"documents": page.items.iter().map(|d| json!({
                "id": d.id, "title": d.title, "kind": d.kind, "date": d.doc_date, "tags": d.tags,
                "private": d.owner_id.is_some(),
            })).collect::<Vec<_>>()}))
        }
        other => Err(Error::validation(format!("unknown tool: {other}"))),
    }
}
