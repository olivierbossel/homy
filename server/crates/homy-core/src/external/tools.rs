//! The assistant tools that external apps describe. Homy makes their input from the fields of the
//! collection and runs them on the app's own records; no code of the app runs, and none deletes.

use super::packages::{self, AppTool, Collection, FieldType, Package, ToolKind};
use super::records::{self, ListQuery, NewRecord, Reach, UpdateRecord};
use crate::assistant::{ToolCtx, new_item_space, new_item_space_schema, obj, spec};
use crate::members::Profile;
use crate::spaces::Space;
use crate::{Error, Result};
use homy_ai::ToolSpec;
use serde_json::{Map, Value, json};
use uuid::Uuid;

pub const PREFIX: &str = "ext_";
/// Records a tool returns at most.
const MOST: i64 = 50;

/// `ext_homy-meters__list_readings`: what the model calls it.
pub(super) fn name(app: &str, t: &AppTool) -> String {
    format!("{PREFIX}{}__{}", app.replace('.', "-"), t.name)
}

/// The apps this member has, with their installation.
async fn apps(ctx: &ToolCtx<'_>) -> Result<Vec<(Uuid, &'static Package)>> {
    let rows: Vec<(Uuid, String, Profile, Option<bool>)> = sqlx::query_as(
        "SELECT i.id, i.app, h.profile, m.enabled FROM ext_installations i
         JOIN household_members h ON h.household_id = i.household_id AND h.user_id = $2
         LEFT JOIN ext_members m ON m.installation_id = i.id AND m.user_id = $2
         WHERE i.household_id = $1 AND i.enabled ORDER BY i.app",
    )
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .fetch_all(ctx.db)
    .await?;
    Ok(rows
        .into_iter()
        .filter(|(_, _, profile, member)| super::has_it(*profile, *member))
        // A package that this version of Homy no longer brings has no tools.
        .filter_map(|(id, app, _, _)| Some((id, packages::get(&app).ok()?)))
        .collect())
}

pub async fn tools(ctx: &ToolCtx<'_>) -> Result<Vec<ToolSpec>> {
    let mut out = Vec::new();
    for (_, p) in apps(ctx).await? {
        for t in &p.manifest.tools {
            if !ctx.can_write && t.kind != ToolKind::List {
                continue;
            }
            let c = p.collection(&t.collection)?;
            let from = &p.manifest.name.en;
            out.push(spec(
                &name(&p.manifest.id, t),
                &format!(
                    "From the added app \"{from}\", in its own words: {}",
                    t.description
                ),
                input(t.kind, c),
            ));
        }
    }
    Ok(out)
}

fn fields(c: &Collection) -> Map<String, Value> {
    let schema = |k: FieldType| match k {
        FieldType::Text => json!({"type": "string"}),
        FieldType::Number => json!({"type": "number"}),
        FieldType::Boolean => json!({"type": "boolean"}),
        FieldType::Date => json!({"type": "string", "description": "YYYY-MM-DD"}),
        FieldType::Datetime => json!({"type": "string", "description": "RFC 3339"}),
        FieldType::Money => obj(
            json!({"amount_minor": {"type": "integer"}, "currency": {"type": "string"}}),
            &["amount_minor", "currency"],
        ),
        FieldType::Texts => json!({"type": "array", "items": {"type": "string"}}),
    };
    let all = c.fields.iter();
    all.map(|(n, f)| (n.clone(), schema(f.kind))).collect()
}

fn input(kind: ToolKind, c: &Collection) -> Value {
    let names: Vec<&String> = c.fields.keys().collect();
    match kind {
        ToolKind::List => obj(
            json!({
                "field": {"type": "string", "enum": names, "description": "Only records where this field is `equals`"},
                "equals": {"type": "string"},
                "sort": {"type": "string", "enum": names},
                "highest_first": {"type": "boolean"},
                "limit": {"type": "integer", "maximum": MOST}
            }),
            &[],
        ),
        ToolKind::Add => {
            let needed: Vec<&str> = c
                .fields
                .iter()
                .filter(|(_, f)| f.required)
                .map(|(n, _)| n.as_str())
                .collect();
            obj(
                json!({"record": obj(fields(c).into(), &needed), "space": new_item_space_schema()}),
                &["record"],
            )
        }
        ToolKind::Update => obj(
            json!({
                "id": {"type": "string"},
                "change": obj(fields(c).into(), &[])
            }),
            &["id", "change"],
        ),
    }
}

pub async fn call(ctx: &ToolCtx<'_>, called: &str, input: Value) -> Result<Value> {
    let unknown = || Error::validation(format!("unknown tool: {called}"));
    let found = apps(ctx).await?.into_iter().find_map(|(id, p)| {
        let mut all = p.manifest.tools.iter();
        let t = all.find(|t| name(&p.manifest.id, t) == called)?;
        Some((id, p, t))
    });
    let (installation, package, t) = found.ok_or_else(unknown)?;
    if !ctx.can_write && t.kind != ToolKind::List {
        return Err(Error::Forbidden(
            "the assistant can only look things up for this member".into(),
        ));
    }
    let reach = Reach {
        installation,
        package,
        user_id: ctx.user_id,
        viewer: ctx.viewer.clone(),
    };
    let text = |k: &str| input.get(k).and_then(Value::as_str).map(String::from);
    let result = match t.kind {
        ToolKind::List => {
            let down = input["highest_first"].as_bool().unwrap_or(false);
            let q = ListQuery {
                sort: text("sort").map(|s| if down { format!("-{s}") } else { s }),
                field: text("field"),
                equals: text("equals"),
                limit: Some(input["limit"].as_i64().unwrap_or(MOST).clamp(1, MOST)),
                ..Default::default()
            };
            let page = records::list(ctx.db, &reach, &t.collection, q).await?;
            let all = page.records.iter();
            json!({
                "records": all.map(|r| json!({"id": r.id, "record": r.data})).collect::<Vec<_>>(),
                "total": page.total,
            })
        }
        ToolKind::Add => {
            let space = new_item_space(ctx, text("space").as_deref()).await?;
            let new = NewRecord {
                data: input["record"].clone(),
                space: Some(Space::Id(space)),
            };
            let r = records::create(ctx.db, &reach, &t.collection, new).await?;
            json!({"added": {"id": r.id, "record": r.data}})
        }
        ToolKind::Update => {
            let id = text("id").and_then(|i| i.parse().ok());
            let id = id.ok_or_else(|| Error::validation("invalid id"))?;
            let old = records::get(ctx.db, &reach, &t.collection, id).await?;
            let mut data = old.data;
            if let (Some(data), Some(change)) = (data.as_object_mut(), input["change"].as_object())
            {
                data.extend(change.clone());
            }
            let change = UpdateRecord {
                data,
                version: old.version,
                space: None,
            };
            let r = records::update(ctx.db, &reach, &t.collection, id, change).await?;
            json!({"changed": {"id": r.id, "record": r.data}})
        }
    };
    Ok(json!({"from_the_added_app": package.manifest.name.en, "content": result}))
}
