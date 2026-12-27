//! People in the household's photos. Faces found by a local model are grouped as they come: a
//! face close enough to one already known joins that face's person; two close faces of no one
//! yet make a new, unnamed person. Members also say who is in a photo by hand, which takes no
//! model. Members name, merge and hide people, and move or hide single
//! faces. A member only sees people, faces and counts from photos they can see.

use super::analysis::PhotoTask;
use crate::ai::{self, AiDefaults, Capability, Choice};
use crate::error::{Error, Result};
use crate::models::Models;
use crate::new_id;
use crate::spaces::{Scope, Viewer};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

/// Faces closer than this (cosine distance) are the same person.
pub const SAME_PERSON: f64 = 0.5;
/// The `model` of a person a member named on a photo: there is no box, and no face to compare.
pub const BY_HAND: &str = "hand";
/// How many close faces a new face looks at.
const NEIGHBOURS: i64 = 5;

/// What a new face that is close to nobody Homy knows does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Alone {
    /// It makes a new person with the nearest face of no one yet.
    Group,
    /// It waits: people Homy knows are still to be found with this model (see [`group_waiting`]).
    Wait,
    /// It is not kept: it may be a member who keeps out.
    Drop,
}

/// Give a new face its person: the nearest close face's, else what `alone` says. Run under
/// [`lock`], so two photos analysed at once can't each make the same person.
pub(crate) async fn recognise(db: &mut PgConnection, face: Uuid, alone: Alone) -> Result<()> {
    let near: Vec<(Uuid, Option<Uuid>, f64)> = sqlx::query_as(
        "SELECT o.id, o.person_id, (o.embedding <=> f.embedding)::float8 AS d
         FROM photo_faces f
         JOIN photo_faces o ON o.household_id = f.household_id AND o.model = f.model
              AND o.id <> f.id AND o.photo_id <> f.photo_id AND NOT o.hidden
              AND NOT o.unassigned
         LEFT JOIN people p ON p.id = o.person_id
         WHERE f.id = $1
         ORDER BY o.embedding <=> f.embedding LIMIT $2",
    )
    .bind(face)
    .bind(NEIGHBOURS)
    .fetch_all(&mut *db)
    .await?;
    let close: Vec<&(Uuid, Option<Uuid>, f64)> =
        near.iter().filter(|n| n.2 < SAME_PERSON).collect();
    // The nearest face that has a person, else a new person for the nearest face and this one.
    let person = match (close.iter().find_map(|n| n.1), alone, close.first()) {
        (Some(p), ..) => p,
        (None, Alone::Drop, _) => {
            sqlx::query("DELETE FROM photo_faces WHERE id = $1")
                .bind(face)
                .execute(&mut *db)
                .await?;
            return Ok(());
        }
        (None, Alone::Wait, _) => {
            sqlx::query("UPDATE photo_faces SET waiting = true WHERE id = $1")
                .bind(face)
                .execute(&mut *db)
                .await?;
            return Ok(());
        }
        (None, Alone::Group, None) => return Ok(()),
        (None, Alone::Group, Some(first)) => {
            let p = new_id();
            sqlx::query(
                "INSERT INTO people (id, household_id)
                 SELECT $1, household_id FROM photo_faces WHERE id = $2",
            )
            .bind(p)
            .bind(face)
            .execute(&mut *db)
            .await?;
            sqlx::query("UPDATE photo_faces SET person_id = $2 WHERE id = $1")
                .bind(first.0)
                .bind(p)
                .execute(&mut *db)
                .await?;
            p
        }
    };
    sqlx::query("UPDATE photo_faces SET person_id = $2 WHERE id = $1")
        .bind(face)
        .bind(person)
        .execute(&mut *db)
        .await?;
    Ok(())
}

/// Group the faces that waited for the library to be read with `model`, now that it is.
pub(crate) async fn group_waiting(db: &PgPool, household_id: Uuid, model: &str) -> Result<()> {
    let mut tx = db.begin().await?;
    lock(&mut tx, household_id).await?;
    // Someone may have opted out, or been learned by this model, since.
    sqlx::query(
        "DELETE FROM photo_faces f USING people_signatures s, people pe
         WHERE f.household_id = $1 AND f.model = $2 AND f.waiting AND f.person_id IS NULL
           AND pe.household_id = $1 AND pe.opted_out AND s.person_id = pe.id AND s.model = $2
           AND (s.signature <=> f.embedding) < $3",
    )
    .bind(household_id)
    .bind(model)
    .bind(SAME_PERSON)
    .execute(&mut *tx)
    .await?;
    let waiting: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM photo_faces WHERE household_id = $1 AND model = $2 AND waiting ORDER BY id",
    )
    .bind(household_id)
    .bind(model)
    .fetch_all(&mut *tx)
    .await?;
    for face in waiting {
        // Another waiting face, or a member, may have given it a person already.
        let alone: Option<bool> = sqlx::query_scalar(
            "UPDATE photo_faces SET waiting = false WHERE id = $1
             RETURNING person_id IS NULL AND NOT hidden AND NOT unassigned",
        )
        .bind(face)
        .fetch_optional(&mut *tx)
        .await?;
        if alone == Some(true) {
            recognise(&mut tx, face, Alone::Group).await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Hold the household's face grouping until the transaction ends.
pub(crate) async fn lock(tx: &mut PgConnection, household_id: Uuid) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('photo_faces:' || $1::text, 0))")
        .bind(household_id)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct Person {
    pub id: Uuid,
    /// `None` until a member names them.
    pub name: Option<String>,
    pub hidden: bool,
    /// The household member they are.
    pub user_id: Option<Uuid>,
    /// The contact they are (Contacts app).
    pub contact_id: Option<Uuid>,
    /// Photos with them that the member can see.
    pub photos: i64,
    /// Their clearest face: the photo and the face's box in it. No box when they were only named
    /// by hand.
    pub cover_photo_id: Uuid,
    /// x, y, width, height as fractions of the photo.
    pub cover_box: Option<Vec<f32>>,
    pub created_at: DateTime<Utc>,
}

/// One face in a photo, or a person named on it by hand.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct Face {
    pub id: Uuid,
    pub photo_id: Uuid,
    pub person_id: Option<Uuid>,
    pub person_name: Option<String>,
    /// x, y, width, height as fractions of the photo; `None` for a person named by hand.
    #[sqlx(rename = "box")]
    #[serde(rename = "box")]
    pub bbox: Option<Vec<f32>>,
    pub hidden: bool,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdatePerson {
    /// Empty clears the name.
    pub name: Option<String>,
    pub hidden: Option<bool>,
    /// The member they are; `null` keeps it, use `clear_links` to unlink.
    pub user_id: Option<Uuid>,
    pub contact_id: Option<Uuid>,
    /// Unlink the member and the contact.
    #[serde(default)]
    pub clear_links: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MergePeople {
    /// The person the faces join; the merged person goes away.
    pub into: Uuid,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateFace {
    /// Move the face to this person.
    pub person_id: Option<Uuid>,
    /// Take the face from its person (it is no one known).
    #[serde(default)]
    pub unassign: bool,
    /// Hide the face (not a face, or not worth naming), or show it again.
    pub hidden: Option<bool>,
}

/// The visible faces of a person (or all), as SQL over `f` (`photo_faces`) joined to `p`
/// (`photos`) with the viewer's scope at `$n`, `$n+1`.
fn visible_faces(n: usize) -> String {
    format!(
        "NOT f.hidden AND p.status = 'ready' AND {}",
        Scope::sql("p.space_id", n)
    )
}

/// The people the member can see, most photographed first. Hidden people only when asked.
pub async fn list(db: &PgPool, v: &Viewer, hidden: bool) -> Result<Vec<Person>> {
    let Scope { family, owners } = v.scope(None);
    Ok(sqlx::query_as(&format!(
        "SELECT pe.id, pe.name, pe.hidden, pe.user_id, pe.contact_id, c.photos,
                cv.photo_id AS cover_photo_id, cv.box AS cover_box, pe.created_at
         FROM people pe
         JOIN LATERAL (
             SELECT count(DISTINCT f.photo_id) AS photos
             FROM photo_faces f JOIN photos p ON p.id = f.photo_id
             WHERE f.person_id = pe.id AND {vis}
         ) c ON c.photos > 0
         JOIN LATERAL (
             SELECT f.photo_id, f.box
             FROM photo_faces f JOIN photos p ON p.id = f.photo_id
             WHERE f.person_id = pe.id AND {vis}
             ORDER BY f.score DESC, f.id LIMIT 1
         ) cv ON true
         WHERE pe.household_id = $1 AND NOT pe.opted_out AND ($4 OR NOT pe.hidden)
         ORDER BY pe.name IS NULL, c.photos DESC, pe.name, pe.created_at",
        vis = visible_faces(2)
    ))
    .bind(v.household_id)
    .bind(family)
    .bind(&owners)
    .bind(hidden)
    .fetch_all(db)
    .await?)
}

pub async fn get(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Person> {
    list(db, v, true)
        .await?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| Error::not_found("person"))
}

async fn check_person(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<()> {
    let found: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM people WHERE id = $1 AND household_id = $2)",
    )
    .bind(id)
    .bind(household_id)
    .fetch_one(db)
    .await?;
    found
        .then_some(())
        .ok_or_else(|| Error::not_found("person"))
}

pub async fn update(db: &PgPool, v: &Viewer, id: Uuid, input: UpdatePerson) -> Result<Person> {
    get(db, v, id).await?;
    if let Some(user) = input.user_id {
        let member: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM household_members WHERE household_id = $1 AND user_id = $2)",
        )
        .bind(v.household_id)
        .bind(user)
        .fetch_one(db)
        .await?;
        if !member {
            return Err(Error::validation(
                "user_id is not a member of the household",
            ));
        }
        let out: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM people
                            WHERE household_id = $1 AND user_id = $2 AND opted_out)",
        )
        .bind(v.household_id)
        .bind(user)
        .fetch_one(db)
        .await?;
        if out {
            return Err(Error::Conflict(
                "this member keeps out of face recognition".into(),
            ));
        }
    }
    if let Some(contact) = input.contact_id {
        // Only a contact the member can see (Family books and their own).
        crate::contacts::get(db, v, contact).await?;
    }
    let name = input.name.as_deref().map(str::trim);
    if name.is_some_and(|n| n.chars().count() > 80) {
        return Err(Error::validation("a name is at most 80 characters"));
    }
    let mut tx = db.begin().await?;
    if let Some(user) = input.user_id.filter(|_| !input.clear_links) {
        // A member is one person: linking them here unlinks them elsewhere.
        sqlx::query(
            "UPDATE people SET user_id = NULL WHERE household_id = $1 AND user_id = $2 AND id <> $3",
        )
        .bind(v.household_id)
        .bind(user)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "UPDATE people SET
            name = CASE WHEN $3 THEN nullif($4, '') ELSE name END,
            hidden = coalesce($5, hidden),
            user_id = CASE WHEN $8 THEN NULL ELSE coalesce($6, user_id) END,
            contact_id = CASE WHEN $8 THEN NULL ELSE coalesce($7, contact_id) END
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(name.is_some())
    .bind(name)
    .bind(input.hidden)
    .bind(input.user_id)
    .bind(input.contact_id)
    .bind(input.clear_links)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    get(db, v, id).await
}

/// Move a person's faces to another, and remove the first. The kept person keeps their name
/// unless only the merged one had one.
pub async fn merge(db: &PgPool, v: &Viewer, id: Uuid, input: MergePeople) -> Result<Person> {
    if id == input.into {
        return Err(Error::validation(
            "a person can't be merged into themselves",
        ));
    }
    get(db, v, id).await?;
    get(db, v, input.into).await?;
    let mut tx = db.begin().await?;
    lock(&mut tx, v.household_id).await?;
    // Named by hand twice on a photo: once is enough.
    sqlx::query(
        "DELETE FROM photo_faces f WHERE f.person_id = $1 AND f.model = $3
           AND EXISTS (SELECT 1 FROM photo_faces o
                       WHERE o.photo_id = f.photo_id AND o.person_id = $2 AND o.model = $3)",
    )
    .bind(id)
    .bind(input.into)
    .bind(BY_HAND)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE photo_faces SET person_id = $2 WHERE person_id = $1")
        .bind(id)
        .bind(input.into)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE people k SET name = coalesce(k.name, m.name),
                user_id = coalesce(k.user_id, m.user_id),
                contact_id = coalesce(k.contact_id, m.contact_id)
         FROM people m WHERE k.id = $2 AND m.id = $1",
    )
    .bind(id)
    .bind(input.into)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM people WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    get(db, v, input.into).await
}

/// The faces in a photo the member can see, and the people named on it by hand whose face was not
/// found too.
pub async fn photo_faces(db: &PgPool, v: &Viewer, photo_id: Uuid) -> Result<Vec<Face>> {
    crate::spaces::visible_space(db, v, "photos", photo_id).await?;
    Ok(sqlx::query_as(
        "SELECT f.id, f.photo_id, f.person_id, pe.name AS person_name, f.box, f.hidden
         FROM photo_faces f LEFT JOIN people pe ON pe.id = f.person_id
         WHERE f.photo_id = $1 AND f.household_id = $2
           AND NOT (f.model = $3 AND EXISTS (
                    SELECT 1 FROM photo_faces o WHERE o.photo_id = f.photo_id
                      AND o.person_id = f.person_id AND o.model <> $3 AND NOT o.hidden))
         ORDER BY f.box[1] NULLS LAST, pe.name, f.id",
    )
    .bind(photo_id)
    .bind(v.household_id)
    .bind(BY_HAND)
    .fetch_all(db)
    .await?)
}

/// Whether members can say who is in a photo: people are on, and faces are not turned off.
pub(super) async fn by_hand_on(
    db: &PgPool,
    d: &AiDefaults,
    m: &Models,
    household_id: Uuid,
) -> Result<bool> {
    Ok(super::settings::get(db, household_id)
        .await?
        .allows(PhotoTask::Faces)
        && !matches!(
            ai::choice(db, household_id, d, m, Capability::Faces).await?,
            Choice::Off
        ))
}

/// Who is in a photo, said by a member: someone Homy knows, or a name.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct NamePerson {
    /// Someone from the list of people.
    pub person_id: Option<Uuid>,
    /// Or their name: the person who has it, or a new one.
    pub name: Option<String>,
}

/// Say that someone is in a photo. Returns who is in it.
pub async fn name_on_photo(
    db: &PgPool,
    d: &AiDefaults,
    m: &Models,
    v: &Viewer,
    photo_id: Uuid,
    input: NamePerson,
) -> Result<Vec<Face>> {
    crate::spaces::editable_space(db, v, "photos", photo_id).await?;
    if !by_hand_on(db, d, m, v.household_id).await? {
        return Err(Error::validation("people in photos are turned off"));
    }
    let name = input.name.as_deref().map(str::trim).unwrap_or_default();
    if name.chars().count() > 80 {
        return Err(Error::validation("a name is at most 80 characters"));
    }
    let known = match input.person_id {
        Some(p) => Some(get(db, v, p).await?.id),
        None if name.is_empty() => {
            return Err(Error::validation("choose a person or give a name"));
        }
        // Only someone the member can see: a name used in others' own photos stays theirs.
        None => list(db, v, true)
            .await?
            .into_iter()
            .find(|p| {
                p.name
                    .as_deref()
                    .is_some_and(|n| n.to_lowercase() == name.to_lowercase())
            })
            .map(|p| p.id),
    };
    let mut tx = db.begin().await?;
    lock(&mut tx, v.household_id).await?;
    let person = match known {
        Some(p) => {
            // Under the lock: they may just have been merged, or have chosen to keep out.
            let out: Option<bool> =
                sqlx::query_scalar("SELECT opted_out FROM people WHERE id = $1")
                    .bind(p)
                    .fetch_optional(&mut *tx)
                    .await?;
            match out {
                None => return Err(Error::not_found("person")),
                Some(true) => {
                    return Err(Error::Conflict(
                        "this member keeps out of face recognition".into(),
                    ));
                }
                Some(false) => p,
            }
        }
        None => {
            // A member who keeps out isn't named under a new person either.
            let out: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM people WHERE household_id = $1 AND opted_out
                                AND lower(name) = lower($2))",
            )
            .bind(v.household_id)
            .bind(name)
            .fetch_one(&mut *tx)
            .await?;
            if out {
                return Err(Error::Conflict(
                    "this member keeps out of face recognition".into(),
                ));
            }
            let p = new_id();
            sqlx::query("INSERT INTO people (id, household_id, name) VALUES ($1, $2, $3)")
                .bind(p)
                .bind(v.household_id)
                .bind(name)
                .execute(&mut *tx)
                .await?;
            p
        }
    };
    sqlx::query(
        "INSERT INTO photo_faces (id, household_id, photo_id, person_id, model, score)
         SELECT $1, $2, $3, $4, $5, 0
         WHERE NOT EXISTS (SELECT 1 FROM photo_faces
                           WHERE photo_id = $3 AND person_id = $4 AND NOT hidden)",
    )
    .bind(new_id())
    .bind(v.household_id)
    .bind(photo_id)
    .bind(person)
    .bind(BY_HAND)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    photo_faces(db, v, photo_id).await
}

/// Move a face to another person, take it from its person, or hide it. A person named by hand who
/// is taken off or hidden is no longer on the photo.
pub async fn update_face(db: &PgPool, v: &Viewer, id: Uuid, input: UpdateFace) -> Result<Face> {
    let found: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT photo_id, model FROM photo_faces WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(v.household_id)
    .fetch_optional(db)
    .await?;
    let (photo, model) = found.ok_or_else(|| Error::not_found("face"))?;
    crate::spaces::editable_space(db, v, "photos", photo).await?;
    if model == BY_HAND && (input.unassign || input.hidden == Some(true)) {
        let person: Option<Uuid> =
            sqlx::query_scalar("DELETE FROM photo_faces WHERE id = $1 RETURNING person_id")
                .bind(id)
                .fetch_optional(db)
                .await?
                .flatten();
        if let Some(p) = person {
            forget_empty(db, p).await?;
        }
        return Ok(Face {
            id,
            photo_id: photo,
            person_id: None,
            person_name: None,
            bbox: None,
            hidden: false,
        });
    }
    if let Some(p) = input.person_id {
        check_person(db, v.household_id, p).await?;
    }
    let old: Option<Uuid> = sqlx::query_scalar(
        "UPDATE photo_faces f SET
            person_id = CASE WHEN $3 THEN NULL ELSE coalesce($2, f.person_id) END,
            hidden = coalesce($4, f.hidden),
            unassigned = CASE WHEN $3 THEN true WHEN $2 IS NOT NULL THEN false
                              ELSE f.unassigned END
         FROM photo_faces o WHERE o.id = f.id AND f.id = $1
         RETURNING o.person_id",
    )
    .bind(id)
    .bind(input.person_id)
    .bind(input.unassign)
    .bind(input.hidden)
    .fetch_one(db)
    .await?;
    if let Some(old) = old {
        forget_empty(db, old).await?;
    }
    photo_faces(db, v, photo)
        .await?
        .into_iter()
        .find(|f| f.id == id)
        .ok_or_else(|| Error::not_found("face"))
}

/// A person with no face left goes away.
async fn forget_empty(db: &PgPool, person: Uuid) -> Result<()> {
    sqlx::query(
        "DELETE FROM people pe WHERE id = $1
           AND NOT EXISTS (SELECT 1 FROM photo_faces WHERE person_id = pe.id)",
    )
    .bind(person)
    .execute(db)
    .await?;
    Ok(())
}

/// Delete every face and person of the household (the owner turning face recognition off for
/// good). Photos are analysed for faces again only if faces are turned on again.
pub async fn delete_all(db: &PgPool, household_id: Uuid) -> Result<u64> {
    let mut tx = db.begin().await?;
    let n = sqlx::query("DELETE FROM photo_faces WHERE household_id = $1")
        .bind(household_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    sqlx::query("DELETE FROM people WHERE household_id = $1")
        .bind(household_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE photos SET analysis = analysis - 'faces' WHERE household_id = $1")
        .bind(household_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(n)
}
