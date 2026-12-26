//! Each member's own Photos preferences: how the timeline looks, how media plays and downloads,
//! where their uploads go, and what they want to be reminded of. Also who they are in the photos,
//! and whether they keep out of face recognition.

use super::settings::{self, PhotoSpace};
use crate::app_settings::{self, AppSettings};
use crate::apps::AppId;
use crate::spaces::{self, Space, Viewer};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum GridSize {
    Small,
    #[default]
    Medium,
    Large,
}

/// How the timeline is split into sections.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Grouping {
    Day,
    #[default]
    Month,
    Year,
}

/// Which photos the page opens on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum StartView {
    #[default]
    All,
    Mine,
    Family,
}

/// When a Live Photo plays its motion.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum LivePlay {
    /// On hover, or while pressed on a touch screen.
    #[default]
    Hover,
    /// Only while pressed (or with the Live button).
    Press,
    /// Only with the Live button.
    Never,
}

/// What Download gives.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum DownloadFormat {
    /// The file as it was uploaded.
    #[default]
    Original,
    /// A JPEG for HEIC photos and an MP4 for converted videos.
    Compatible,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default)]
#[schema(as = PhotoPreferences)]
pub struct PhotoPreferences {
    pub grid: GridSize,
    pub grouping: Grouping,
    pub oldest_first: bool,
    pub start_view: StartView,
    /// Leave screenshots and photos of documents out of the timeline.
    pub hide_documents: bool,
    /// Show the details under a photo in the viewer (else behind a button).
    pub details: bool,
    pub live: LivePlay,
    /// Videos start with sound (else muted).
    pub video_sound: bool,
    pub download: DownloadFormat,
    /// Seconds each photo stays in a slideshow (2 to 30).
    pub slideshow_seconds: u32,
    /// Play videos in a slideshow (else skip them).
    pub slideshow_videos: bool,
    /// Where my uploads go; `None` follows the household's Photos settings.
    pub default_space: Option<PhotoSpace>,
    /// The album my uploads are filed in when no album is open.
    pub default_album: Option<Uuid>,
    /// Show "On this day" on Today and in my digest.
    pub on_this_day: bool,
    /// Tell me in my digest when others add Family photos.
    pub new_photos: bool,
    /// People left out of my On this day and event covers.
    pub hidden_people: Vec<Uuid>,
}

impl Default for PhotoPreferences {
    fn default() -> Self {
        Self {
            grid: GridSize::Medium,
            grouping: Grouping::Month,
            oldest_first: false,
            start_view: StartView::All,
            hide_documents: false,
            details: true,
            live: LivePlay::Hover,
            video_sound: false,
            download: DownloadFormat::Original,
            slideshow_seconds: 5,
            slideshow_videos: true,
            default_space: None,
            default_album: None,
            on_this_day: true,
            new_photos: false,
            hidden_people: Vec::new(),
        }
    }
}

impl AppSettings for PhotoPreferences {
    const APP: AppId = AppId::Photos;

    fn validate(&self) -> Result<()> {
        if !(2..=30).contains(&self.slideshow_seconds) {
            return Err(Error::validation(
                "a slideshow shows each photo 2 to 30 seconds",
            ));
        }
        if self.hidden_people.len() > 200 {
            return Err(Error::validation("at most 200 hidden people"));
        }
        Ok(())
    }
}

/// A member's Photos preferences, with what follows from them.
#[derive(Debug, Serialize, ToSchema)]
pub struct MyPhotos {
    pub preferences: PhotoPreferences,
    /// Where an upload goes when it names no space: my choice, else the household's.
    pub upload_space: Space,
    /// The person who is me in the photos.
    pub me: Option<Uuid>,
    /// I keep out of face recognition.
    pub keep_out: bool,
}

/// Who I am in the photos, and whether I keep out of face recognition.
#[derive(Debug, Deserialize, ToSchema)]
pub struct SetMe {
    /// The person who is me; `null` unlinks me.
    pub person_id: Option<Uuid>,
    #[serde(default)]
    pub keep_out: bool,
}

/// The member's preferences (the defaults for a viewer without a member, such as a device).
pub async fn get(db: &PgPool, v: &Viewer) -> Result<PhotoPreferences> {
    match v.user_id {
        Some(u) => app_settings::member(db, v.household_id, u).await,
        None => Ok(PhotoPreferences::default()),
    }
}

pub async fn mine(db: &PgPool, v: &Viewer) -> Result<MyPhotos> {
    let user = v
        .user_id
        .ok_or(Error::Forbidden("photos preferences are a member's".into()))?;
    let preferences = get(db, v).await?;
    let upload_space = upload_space(db, v, &preferences).await?;
    let me: Option<(Uuid, bool)> =
        sqlx::query_as("SELECT id, opted_out FROM people WHERE household_id = $1 AND user_id = $2")
            .bind(v.household_id)
            .bind(user)
            .fetch_optional(db)
            .await?;
    Ok(MyPhotos {
        preferences,
        upload_space,
        me: me.map(|m| m.0),
        keep_out: me.is_some_and(|m| m.1),
    })
}

pub async fn set(db: &PgPool, v: &Viewer, mut new: PhotoPreferences) -> Result<MyPhotos> {
    let user = v
        .user_id
        .ok_or(Error::Forbidden("photos preferences are a member's".into()))?;
    if let Some(album) = new.default_album {
        spaces::editable_space(db, v, "albums", album).await?;
    }
    new.hidden_people.sort();
    new.hidden_people.dedup();
    app_settings::set_member(db, v.household_id, user, &new).await?;
    mine(db, v).await
}

/// Where a new photo goes: the member's Photos choice, then their general default space, then
/// the household's Photos default.
pub async fn upload_space(db: &PgPool, v: &Viewer, p: &PhotoPreferences) -> Result<Space> {
    let Some(user) = v.user_id else {
        return Ok(Space::Family);
    };
    let chosen = match p.default_space {
        Some(s) => Some(s),
        None => crate::members::preferences(db, user)
            .await?
            .default_space
            .map(|s| {
                if s == "mine" {
                    PhotoSpace::Mine
                } else {
                    PhotoSpace::Family
                }
            }),
    };
    let s = match chosen {
        Some(s) => s,
        None => settings::get(db, v.household_id).await?.default_space,
    };
    Ok(match s {
        PhotoSpace::Mine => Space::Mine,
        PhotoSpace::Family => Space::Family,
    })
}

/// Link the member to a person (or unlink them), and keep them out of face recognition or let
/// them back in. Keeping out deletes their faces and keeps one averaged signature, so new faces
/// of them are dropped as they are found. Letting them back in finds their faces again in the
/// background, with that signature.
pub async fn set_me(db: &PgPool, v: &Viewer, input: SetMe) -> Result<MyPhotos> {
    let user = v
        .user_id
        .ok_or(Error::Forbidden("photos preferences are a member's".into()))?;
    if input.keep_out && input.person_id.is_none() {
        return Err(Error::validation(
            "choose which person you are to keep out of face recognition",
        ));
    }
    let mut tx = db.begin().await?;
    super::people::lock(&mut tx, v.household_id).await?;
    let current: Option<(Uuid, bool)> =
        sqlx::query_as("SELECT id, opted_out FROM people WHERE household_id = $1 AND user_id = $2")
            .bind(v.household_id)
            .bind(user)
            .fetch_optional(&mut *tx)
            .await?;
    if let Some(person) = input.person_id {
        let other: Option<Option<Uuid>> =
            sqlx::query_scalar("SELECT user_id FROM people WHERE id = $1 AND household_id = $2")
                .bind(person)
                .bind(v.household_id)
                .fetch_optional(&mut *tx)
                .await?;
        match other {
            None => return Err(Error::not_found("person")),
            Some(Some(u)) if u != user => {
                return Err(Error::Conflict("this person is another member".into()));
            }
            _ => {}
        }
    }
    // People let back in: their faces are found again (see `analysis::faces_back_batch`).
    let mut back: Vec<Uuid> = Vec::new();
    // Another person was me: they stop being me, and an opted-out one is let back in.
    if let Some((old, was_out)) = current.filter(|c| Some(c.0) != input.person_id) {
        sqlx::query(
            "UPDATE people SET user_id = NULL, opted_out = false, hidden = false WHERE id = $1",
        )
        .bind(old)
        .execute(&mut *tx)
        .await?;
        if was_out {
            back.push(old);
        }
    }
    if let Some(person) = input.person_id {
        sqlx::query("UPDATE people SET user_id = $2 WHERE id = $1")
            .bind(person)
            .bind(user)
            .execute(&mut *tx)
            .await?;
        let was_out = current.is_some_and(|c| c.0 == person && c.1);
        if input.keep_out && !was_out {
            keep_out(&mut tx, person).await?;
        } else if !input.keep_out && was_out {
            sqlx::query("UPDATE people SET opted_out = false, hidden = false WHERE id = $1")
                .bind(person)
                .execute(&mut *tx)
                .await?;
            back.push(person);
        }
    }
    tx.commit().await?;
    for person in back {
        homy_jobs::enqueue(
            db,
            homy_jobs::NewJob::new(
                super::analysis::FACES_BACK_JOB,
                serde_json::json!({ "person_id": person }),
            )
            .household(v.household_id),
        )
        .await?;
    }
    mine(db, v).await
}

/// Average the person's faces of their most used model into a signature, then delete the faces.
async fn keep_out(tx: &mut sqlx::PgConnection, person: Uuid) -> Result<()> {
    sqlx::query(
        "UPDATE people pe SET opted_out = true, hidden = true,
                signature = s.signature, signature_model = s.model
         FROM (SELECT model, avg(embedding) AS signature FROM photo_faces
               WHERE person_id = $1 AND embedding IS NOT NULL GROUP BY model ORDER BY count(*) DESC LIMIT 1) s
         WHERE pe.id = $1",
    )
    .bind(person)
    .execute(&mut *tx)
    .await?;
    // No faces yet: still out, with no signature to match until faces of them are dropped.
    sqlx::query("UPDATE people SET opted_out = true, hidden = true WHERE id = $1")
        .bind(person)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM photo_faces WHERE person_id = $1")
        .bind(person)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_fill_missing_fields() {
        let p: PhotoPreferences =
            serde_json::from_value(serde_json::json!({ "grid": "large" })).unwrap();
        assert_eq!(p.grid, GridSize::Large);
        assert_eq!(p.slideshow_seconds, 5);
        assert!(p.on_this_day);
    }

    #[test]
    fn slideshow_bounds() {
        let mut p = PhotoPreferences::default();
        assert!(p.validate().is_ok());
        p.slideshow_seconds = 1;
        assert!(p.validate().is_err());
        p.slideshow_seconds = 31;
        assert!(p.validate().is_err());
    }
}
