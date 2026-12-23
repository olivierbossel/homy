//! The generated TS client keys operations by id: duplicates silently merge their types.

use std::collections::BTreeMap;

#[test]
fn operation_ids_are_unique() {
    let doc = serde_json::to_value(homy_api::openapi()).unwrap();
    let mut seen: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (path, ops) in doc["paths"].as_object().unwrap() {
        for (method, op) in ops.as_object().unwrap() {
            if let Some(id) = op.get("operationId").and_then(|v| v.as_str()) {
                seen.entry(id.to_owned())
                    .or_default()
                    .push(format!("{method} {path}"));
            }
        }
    }
    let dupes: Vec<_> = seen.into_iter().filter(|(_, v)| v.len() > 1).collect();
    assert!(dupes.is_empty(), "duplicate operationIds: {dupes:?}");
}
