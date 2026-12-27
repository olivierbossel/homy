//! What is kept of the face of a member who keeps out of face recognition: one averaged signature
//! per face model, so faces like theirs are dropped as they are found. Faces of different models
//! don't compare: after a change of model, the former one reads each photo too, until the new one
//! has seen enough of the member to know them by itself.

use super::analysis::{FACE_MIN_SCORE, Found, cosine_distance, overlap};
use super::people::{BY_HAND, SAME_PERSON};
use crate::Result;
use crate::models::Models;
use image::DynamicImage;
use pgvector::Vector;
use sqlx::{FromRow, PgConnection};
use std::collections::{BTreeSet, HashMap};
use uuid::Uuid;

/// Boxes that overlap at least this much are the same face, found by two models.
pub(super) const SAME_FACE: f32 = 0.4;
/// A signature of this many faces is good enough for its model to do without the others.
const ENOUGH: i32 = 10;

#[derive(FromRow)]
pub(super) struct Signature {
    pub person_id: Uuid,
    /// Out now; else back in, and their faces are still being found again.
    pub opted_out: bool,
    pub model: String,
    signature: Vector,
    faces: i32,
}

impl Signature {
    fn is(&self, embedding: &[f32]) -> bool {
        cosine_distance(embedding, self.signature.as_slice()) < SAME_PERSON
    }
}

pub(super) async fn load(db: &mut PgConnection, household_id: Uuid) -> Result<Vec<Signature>> {
    Ok(sqlx::query_as(
        "SELECT s.person_id, pe.opted_out, s.model, s.signature, s.faces
         FROM people_signatures s JOIN people pe ON pe.id = s.person_id
         WHERE pe.household_id = $1",
    )
    .bind(household_id)
    .fetch_all(db)
    .await?)
}

/// The faces other models found in a photo, by model.
#[derive(Default)]
pub(super) struct Others(HashMap<String, Vec<Found>>);

impl Others {
    /// Read a photo with the models that know a member `model` doesn't know well enough yet.
    pub async fn read(
        &mut self,
        m: &Models,
        signatures: &[Signature],
        model: &str,
        img: &DynamicImage,
    ) {
        let known: BTreeSet<Uuid> = signatures
            .iter()
            .filter(|s| s.model == model && s.faces >= ENOUGH)
            .map(|s| s.person_id)
            .collect();
        for s in signatures {
            if s.model == model || known.contains(&s.person_id) || self.0.contains_key(&s.model) {
                continue;
            }
            // Not on this server anymore: whose face it is stays unknown (see `Whose::Unsure`).
            let Some(spec) = m.ready(&s.model) else {
                continue;
            };
            match m.runtime.faces(spec, img, FACE_MIN_SCORE).await {
                Ok(found) => {
                    self.0.insert(
                        s.model.clone(),
                        Found::all(found, img.width(), img.height()),
                    );
                }
                Err(e) => {
                    tracing::warn!(model = s.model, "reading faces with the former model: {e}")
                }
            }
        }
    }

    /// The face another model found at the same place.
    fn at(&self, model: &str, bx: &[f32]) -> Option<&Found> {
        self.0
            .get(model)?
            .iter()
            .map(|f| (overlap(&f.bbox, bx), f))
            .filter(|(o, _)| *o >= SAME_FACE)
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, f)| f)
    }
}

/// Whose face it is, among the members with a signature.
pub(super) enum Whose {
    /// This person's. `opted_out`: it is not kept.
    Theirs {
        person: Uuid,
        opted_out: bool,
    },
    /// It may be a member who keeps out: nothing on this server can tell.
    Unsure,
    NoOnes,
}

pub(super) fn whose(signatures: &[Signature], others: &Others, model: &str, face: &Found) -> Whose {
    let theirs = |s: &&Signature| {
        if s.model == model {
            s.is(&face.embedding)
        } else {
            others
                .at(&s.model, &face.bbox)
                .is_some_and(|f| s.is(&f.embedding))
        }
    };
    // Someone out goes first: better drop a face too many than keep one of theirs.
    let mut found: Vec<&Signature> = signatures.iter().filter(theirs).collect();
    found.sort_by_key(|s| !s.opted_out);
    if let Some(s) = found.first() {
        return Whose::Theirs {
            person: s.person_id,
            opted_out: s.opted_out,
        };
    }
    let told = |person: Uuid| {
        signatures
            .iter()
            .filter(|s| s.person_id == person)
            .any(|s| s.model == model || others.at(&s.model, &face.bbox).is_some())
    };
    if signatures.iter().any(|s| s.opted_out && !told(s.person_id)) {
        Whose::Unsure
    } else {
        Whose::NoOnes
    }
}

/// Add a dropped face to what `model` knows of a member, so it recognises them by itself.
pub(super) async fn learn(
    db: &mut PgConnection,
    person: Uuid,
    model: &str,
    embedding: &[f32],
) -> Result<()> {
    let known: Option<(Vector, i32)> = sqlx::query_as(
        "SELECT signature, faces FROM people_signatures WHERE person_id = $1 AND model = $2",
    )
    .bind(person)
    .bind(model)
    .fetch_optional(&mut *db)
    .await?;
    let (signature, faces) = match known {
        Some((_, n)) if n >= ENOUGH => return Ok(()),
        Some((s, n)) => {
            let k = n as f32;
            let mean = s.as_slice().iter().zip(embedding);
            (mean.map(|(a, b)| (a * k + b) / (k + 1.0)).collect(), n + 1)
        }
        None => (embedding.to_vec(), 1),
    };
    sqlx::query(
        "INSERT INTO people_signatures (person_id, model, signature, faces) VALUES ($1, $2, $3, $4)
         ON CONFLICT (person_id, model) DO UPDATE SET signature = $3, faces = $4",
    )
    .bind(person)
    .bind(model)
    .bind(Vector::from(signature))
    .bind(faces)
    .execute(db)
    .await?;
    Ok(())
}

/// Average the person's faces into a signature per model, then delete the faces, and those of no
/// one yet that are like them.
pub(super) async fn keep_out(tx: &mut PgConnection, person: Uuid) -> Result<()> {
    sqlx::query("UPDATE people SET opted_out = true, hidden = true WHERE id = $1")
        .bind(person)
        .execute(&mut *tx)
        .await?;
    // No faces yet: still out, with no signature to match.
    sqlx::query(
        "INSERT INTO people_signatures (person_id, model, signature, faces)
         SELECT $1, model, avg(embedding), count(*)::int FROM photo_faces
         WHERE person_id = $1 AND embedding IS NOT NULL AND model <> $2 GROUP BY model
         ON CONFLICT (person_id, model) DO UPDATE
             SET signature = excluded.signature, faces = excluded.faces",
    )
    .bind(person)
    .bind(BY_HAND)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "DELETE FROM photo_faces f USING people pe
         WHERE pe.id = $1 AND f.household_id = pe.household_id
           AND (f.person_id = $1 OR (f.person_id IS NULL AND EXISTS (
                    SELECT 1 FROM people_signatures s
                    WHERE s.person_id = $1 AND s.model = f.model
                      AND (s.signature <=> f.embedding) < $2)))",
    )
    .bind(person)
    .bind(SAME_PERSON)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Forget the signatures of a member who let face recognition back in (not one out again).
pub(super) async fn clear(db: &sqlx::PgPool, person: Uuid) -> Result<()> {
    sqlx::query(
        "DELETE FROM people_signatures s USING people pe
         WHERE pe.id = s.person_id AND pe.id = $1 AND NOT pe.opted_out",
    )
    .bind(person)
    .execute(db)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(bbox: [f32; 4], embedding: [f32; 2]) -> Found {
        Found {
            bbox: bbox.to_vec(),
            score: 0.9,
            embedding: embedding.to_vec(),
        }
    }

    #[test]
    fn whose_face_after_a_change_of_model() {
        let person = Uuid::new_v4();
        let old = |opted_out| Signature {
            person_id: person,
            opted_out,
            model: "old".into(),
            signature: Vector::from(vec![1.0, 0.0]),
            faces: 3,
        };
        let (left, right) = ([0.1, 0.1, 0.2, 0.2], [0.6, 0.1, 0.2, 0.2]);
        let others = Others(HashMap::from([(
            "old".to_string(),
            vec![found(left, [1.0, 0.1]), found(right, [0.0, 1.0])],
        )]));
        // The former model says who is where; the new embeddings mean nothing to it.
        let theirs = found([0.11, 0.1, 0.2, 0.2], [0.0, 1.0]);
        let not = found(right, [1.0, 0.0]);
        let sigs = [old(true)];
        assert!(matches!(
            whose(&sigs, &others, "new", &theirs),
            Whose::Theirs {
                opted_out: true,
                ..
            }
        ));
        assert!(matches!(whose(&sigs, &others, "new", &not), Whose::NoOnes));
        // A face only the new model finds, or no former model: nobody can tell.
        let alone = found([0.1, 0.7, 0.2, 0.2], [0.0, 1.0]);
        assert!(matches!(
            whose(&sigs, &others, "new", &alone),
            Whose::Unsure
        ));
        assert!(matches!(
            whose(&sigs, &Others::default(), "new", &not),
            Whose::Unsure
        ));
        // Someone back in keeps nobody's face from being kept.
        assert!(matches!(
            whose(&[old(false)], &Others::default(), "new", &not),
            Whose::NoOnes
        ));
        // Once learned, the new model tells by itself.
        let new = Signature {
            model: "new".into(),
            ..old(true)
        };
        assert!(matches!(
            whose(&[old(true), new], &Others::default(), "new", &not),
            Whose::Theirs { .. }
        ));
    }
}
