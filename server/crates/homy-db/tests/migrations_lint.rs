//! Every migration must run inside one transaction, so a failure always rolls back completely.

use std::path::Path;

#[test]
fn migrations_run_in_a_transaction() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    let mut problems = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "sql") {
            continue;
        }
        let sql = std::fs::read_to_string(&path).unwrap();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if sql
            .lines()
            .next()
            .is_some_and(|l| l.trim() == "-- no-transaction")
        {
            problems.push(format!("{name}: marked -- no-transaction"));
        }
        let code: String = sql
            .lines()
            .map(|l| l.split("--").next().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n")
            .to_uppercase();
        for banned in ["CONCURRENTLY", "VACUUM", "ALTER SYSTEM", "CREATE DATABASE"] {
            if code.contains(banned) {
                problems.push(format!(
                    "{name}: uses {banned}, which can't run in a transaction"
                ));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn migration_names_are_numbered() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    let mut versions = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        let (num, rest) = name
            .split_once('_')
            .unwrap_or_else(|| panic!("{name}: no number"));
        assert!(rest.ends_with(".sql"), "{name}");
        assert_eq!(num.len(), 4, "{name}: use a 4-digit number");
        versions.push(num.parse::<i64>().unwrap());
    }
    let n = versions.len();
    versions.sort_unstable();
    versions.dedup();
    assert_eq!(versions.len(), n, "two migrations share a number");
}
