//! Automatic filing. Once read, a document goes into the folder its kind calls for, filled in
//! with its year, the member it is about and who issued it (`Finance/Taxes/2026`,
//! `Health/Ana`, `Insurance/Assura`). Missing folders are created in the document's space. A
//! document whose folder a member chose is never moved, and an automatic move can be undone.

use super::settings::{self, DocumentSettings, FolderLanguage, Preset};
use crate::error::Result;
use crate::new_id;
use crate::reader::Extraction;
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use sqlx::types::Json;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

/// The Standard preset: where each kind goes, in English and French. `other` goes into an
/// existing folder the reader picked, if any.
fn standard(kind: &str, lang: FolderLanguage) -> Option<&'static str> {
    let fr = lang == FolderLanguage::Fr;
    Some(match kind {
        "invoice" | "receipt" => {
            if fr {
                "Factures/{year}"
            } else {
                "Bills/{year}"
            }
        }
        "statement" => {
            if fr {
                "Finances/Banque/{year}"
            } else {
                "Finance/Bank/{year}"
            }
        }
        "tax" => {
            if fr {
                "Finances/Impôts/{year}"
            } else {
                "Finance/Taxes/{year}"
            }
        }
        "payslip" => {
            if fr {
                "Finances/Salaires/{person}"
            } else {
                "Finance/Payslips/{person}"
            }
        }
        "contract" => {
            if fr {
                "Contrats/{issuer}"
            } else {
                "Contracts/{issuer}"
            }
        }
        "insurance" => {
            if fr {
                "Assurances/{issuer}"
            } else {
                "Insurance/{issuer}"
            }
        }
        "id" => {
            if fr {
                "Identité/{person}"
            } else {
                "Identity/{person}"
            }
        }
        "certificate" => {
            if fr {
                "Identité/{person}/Certificats"
            } else {
                "Identity/{person}/Certificates"
            }
        }
        "medical" => {
            if fr {
                "Santé/{person}"
            } else {
                "Health/{person}"
            }
        }
        "prescription" => {
            if fr {
                "Santé/{person}/Ordonnances"
            } else {
                "Health/{person}/Prescriptions"
            }
        }
        "warranty" => {
            if fr {
                "Achats/Garanties"
            } else {
                "Purchases/Warranties"
            }
        }
        "manual" => {
            if fr {
                "Achats/Modes d’emploi"
            } else {
                "Purchases/Manuals"
            }
        }
        "letter" => {
            if fr {
                "Courrier/{year}"
            } else {
                "Letters/{year}"
            }
        }
        "vehicle" => {
            if fr {
                "Véhicules"
            } else {
                "Vehicles"
            }
        }
        "school" => {
            if fr {
                "Travail et école/{person}"
            } else {
                "Work & school/{person}"
            }
        }
        "travel" => {
            if fr {
                "Voyages/{year}"
            } else {
                "Travel/{year}"
            }
        }
        "recipe" => {
            if fr {
                "Recettes"
            } else {
                "Recipes"
            }
        }
        _ => return None,
    })
}

/// The rule for a kind under the household's settings: a path template, or `None` to leave
/// documents of that kind where they are.
pub fn rule(s: &DocumentSettings, kind: &str) -> Option<String> {
    if s.filing.preset == Preset::Off {
        return None;
    }
    if let Some(r) = s.filing.rules.get(kind) {
        return Some(r.clone()).filter(|r| !r.trim().is_empty());
    }
    match s.filing.preset {
        Preset::Standard => standard(kind, s.filing.language).map(str::to_string),
        Preset::Minimal => Some("{year}".into()),
        Preset::Off => None,
    }
}

/// What fills a rule's placeholders.
#[derive(Debug, Default)]
pub struct Context {
    pub year: i32,
    pub person: Option<String>,
    pub issuer: Option<String>,
}

/// A name fit for a folder: trimmed, no slashes, at most 60 characters.
fn folder_part(s: &str) -> Option<String> {
    let s: String = s
        .replace(['/', '\\'], "-")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let s: String = s.chars().take(60).collect();
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// The folders a rule names for this document. A folder whose placeholder has nothing to fill
/// it is left out (`Health/{person}` without a person is `Health`).
pub fn render(template: &str, ctx: &Context) -> Vec<String> {
    template
        .split('/')
        .filter_map(|part| {
            let mut out = part.trim().to_string();
            for (ph, value) in [
                ("{year}", Some(ctx.year.to_string())),
                ("{person}", ctx.person.clone()),
                ("{issuer}", ctx.issuer.clone()),
            ] {
                if out.contains(ph) {
                    out = out.replace(ph, &value?);
                }
            }
            folder_part(&out)
        })
        .collect()
}

/// Every folder of a space as a path (`Finance/Taxes/2026`), with its id.
pub async fn paths(db: &PgPool, household_id: Uuid, owner: Uuid) -> Result<Vec<(Uuid, String)>> {
    Ok(sqlx::query_as(
        "WITH RECURSIVE tree AS (
            SELECT id, name::text AS path FROM folders
             WHERE household_id = $1 AND parent_id IS NULL AND space_id = $2
            UNION ALL
            SELECT f.id, t.path || '/' || f.name FROM folders f JOIN tree t ON f.parent_id = t.id
         ) SELECT id, path FROM tree ORDER BY lower(path)",
    )
    .bind(household_id)
    .bind(owner)
    .fetch_all(db)
    .await?)
}

/// The folder at this path in a space, created when missing (if allowed).
pub async fn ensure(
    db: &PgPool,
    household_id: Uuid,
    owner: Uuid,
    path: &[String],
    create: bool,
) -> Result<Option<Uuid>> {
    let mut parent: Option<Uuid> = None;
    for name in path {
        let found: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM folders
             WHERE household_id = $1 AND parent_id IS NOT DISTINCT FROM $2
               AND space_id = $3 AND lower(name) = lower($4)
             ORDER BY created_at LIMIT 1",
        )
        .bind(household_id)
        .bind(parent)
        .bind(owner)
        .bind(name)
        .fetch_optional(db)
        .await?;
        parent = Some(match found {
            Some(id) => id,
            None if create => {
                let id = new_id();
                sqlx::query(
                    "INSERT INTO folders (id, household_id, parent_id, name, space_id)
                     VALUES ($1, $2, $3, $4, $5)",
                )
                .bind(id)
                .bind(household_id)
                .bind(parent)
                .bind(name)
                .bind(owner)
                .execute(db)
                .await?;
                id
            }
            None => return Ok(None),
        });
    }
    Ok(parent)
}

#[derive(FromRow)]
struct Doc {
    household_id: Uuid,
    kind: String,
    doc_date: Option<NaiveDate>,
    created_at: DateTime<Utc>,
    folder_id: Option<Uuid>,
    folder_set_by_member: bool,
    space_id: Uuid,
    created_by: Option<Uuid>,
    reading: Option<Json<Extraction>>,
}

/// The household members' names (for `{person}`), the creator's first.
async fn member_names(db: &PgPool, household_id: Uuid, first: Option<Uuid>) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT u.name FROM household_members m JOIN users u ON u.id = m.user_id
         WHERE m.household_id = $1 ORDER BY (u.id = $2) DESC NULLS LAST, m.joined_at",
    )
    .bind(household_id)
    .bind(first)
    .fetch_all(db)
    .await?)
}

/// The member a document is about: one the reader named, else whoever added it.
fn person(names: &[String], named: &[String], creator: Option<&String>) -> Option<String> {
    named
        .iter()
        .find_map(|n| {
            let n = n.trim().to_lowercase();
            names.iter().find(|m| {
                let m = m.to_lowercase();
                !n.is_empty() && (m == n || m.split_whitespace().next() == Some(n.as_str()))
            })
        })
        .or(creator)
        .and_then(|n| n.split_whitespace().next().map(str::to_string))
}

/// File a document by the household's rules, unless a member chose its folder or it is already
/// in one. Returns the folder it went into.
pub async fn file(db: &PgPool, document_id: Uuid) -> Result<Option<Uuid>> {
    let doc: Option<Doc> = sqlx::query_as(
        "SELECT household_id, kind, doc_date, created_at, folder_id, folder_set_by_member,
                space_id, created_by, reading
         FROM documents WHERE id = $1",
    )
    .bind(document_id)
    .fetch_optional(db)
    .await?;
    let Some(doc) = doc else { return Ok(None) };
    if doc.folder_set_by_member || doc.folder_id.is_some() {
        return Ok(None);
    }
    let s = settings::get(db, doc.household_id).await?;
    // A sender that rules guessed names no folder.
    let x = doc
        .reading
        .map(|j| j.0)
        .filter(|x| !x.guessed)
        .unwrap_or_default();

    let (path, create) = match rule(&s, &doc.kind) {
        Some(template) => {
            let names = member_names(db, doc.household_id, doc.created_by).await?;
            let creator = doc.created_by.and(names.first());
            let ctx = Context {
                year: doc
                    .doc_date
                    .or_else(|| x.date())
                    .map(|d| d.year())
                    .unwrap_or_else(|| doc.created_at.year()),
                person: person(&names, &x.people, creator),
                issuer: folder_part(&x.issuer),
            };
            (render(&template, &ctx), s.filing.create_folders)
        }
        // Anything else: the existing folder the reader picked, if it still exists.
        None if doc.kind == "other" && s.filing.preset != Preset::Off => {
            let wanted = x.folder.trim().trim_matches('/').to_lowercase();
            let known = paths(db, doc.household_id, doc.space_id).await?;
            match known
                .iter()
                .find(|(_, p)| !wanted.is_empty() && p.to_lowercase() == wanted)
            {
                Some((_, p)) => (p.split('/').map(str::to_string).collect(), false),
                None => return Ok(None),
            }
        }
        None => return Ok(None),
    };
    if path.is_empty() {
        return Ok(None);
    }
    let Some(folder) = ensure(db, doc.household_id, doc.space_id, &path, create).await? else {
        return Ok(None);
    };
    let moved = sqlx::query(
        "UPDATE documents SET folder_id = $2, auto_filed = true
         WHERE id = $1 AND folder_id IS NULL AND NOT folder_set_by_member",
    )
    .bind(document_id)
    .bind(folder)
    .execute(db)
    .await?
    .rows_affected();
    Ok((moved > 0).then_some(folder))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Context {
        Context {
            year: 2026,
            person: Some("Ana".into()),
            issuer: Some("Assura".into()),
        }
    }

    #[test]
    fn rules_follow_the_preset_and_overrides() {
        let mut s = DocumentSettings::default();
        assert_eq!(rule(&s, "tax").as_deref(), Some("Finance/Taxes/{year}"));
        assert_eq!(rule(&s, "other"), None);
        s.filing.language = FolderLanguage::Fr;
        assert_eq!(rule(&s, "invoice").as_deref(), Some("Factures/{year}"));
        s.filing
            .rules
            .insert("invoice".into(), "Papiers/{issuer}".into());
        s.filing.rules.insert("letter".into(), String::new());
        assert_eq!(rule(&s, "invoice").as_deref(), Some("Papiers/{issuer}"));
        assert_eq!(rule(&s, "letter"), None);
        s.filing.preset = Preset::Minimal;
        assert_eq!(rule(&s, "tax").as_deref(), Some("{year}"));
        assert_eq!(rule(&s, "other").as_deref(), Some("{year}"));
        s.filing.preset = Preset::Off;
        assert_eq!(rule(&s, "invoice"), None);
    }

    #[test]
    fn renders_placeholders_and_drops_empty_ones() {
        assert_eq!(
            render("Finance/Taxes/{year}", &ctx()),
            ["Finance", "Taxes", "2026"]
        );
        assert_eq!(
            render("Health/{person}/Prescriptions", &ctx()),
            ["Health", "Ana", "Prescriptions"]
        );
        let none = Context {
            year: 2025,
            ..Default::default()
        };
        assert_eq!(render("Insurance/{issuer}", &none), ["Insurance"]);
        assert_eq!(render("{issuer} {year}", &ctx()), ["Assura 2026"]);
        let slash = Context {
            issuer: Some(" A/B  SA ".into()),
            ..ctx()
        };
        assert_eq!(
            render("Contracts/{issuer}", &slash),
            ["Contracts", "A-B SA"]
        );
    }

    #[test]
    fn the_person_is_a_member_the_reader_named_or_the_creator() {
        let names = vec!["Olivier Bossel".to_string(), "Ana Bossel".to_string()];
        assert_eq!(
            person(&names, &["ana".into()], names.first()).as_deref(),
            Some("Ana")
        );
        assert_eq!(
            person(&names, &["Zoé".into()], names.first()).as_deref(),
            Some("Olivier")
        );
        assert_eq!(person(&names, &[], None), None);
    }
}
