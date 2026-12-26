//! Photos settings for the whole household, chosen by the owner and admins.

use super::analysis::PhotoTask;
use crate::app_settings::{self, AppSettings};
use crate::apps::AppId;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

/// Who can name, hide and merge people, and fix faces.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum PeopleManagers {
    #[default]
    Members,
    Admins,
}

/// Where new photos go when the member hasn't chosen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum PhotoSpace {
    #[default]
    Family,
    Mine,
}

/// How photos taken together are grouped into events.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct EventSettings {
    pub on: bool,
    /// Fewest photos in an event (2 to 50).
    pub min_photos: u32,
    /// Longest gap between two photos of an event, in hours (1 to 72).
    pub max_gap_hours: u32,
}

impl Default for EventSettings {
    fn default() -> Self {
        Self {
            on: true,
            min_photos: 3,
            max_gap_hours: 8,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct PhotoSettings {
    /// Analyse photos at all. Off, every analysis below is off.
    pub analysis: bool,
    /// Find faces and group them into people.
    pub people: bool,
    /// Tag things and animals.
    pub tags: bool,
    /// Tell documents and receipts apart from photos.
    pub documents: bool,
    /// Describe each photo in a sentence.
    pub descriptions: bool,
    /// Search photos by what they show.
    pub content_search: bool,
    /// Name the town and country photos were taken in.
    pub places: bool,
    pub events: EventSettings,
    /// Suggest photos to sort out: those that look the same, and blurry ones.
    pub duplicates: bool,
    /// Phone photos of documents and receipts may go to the Inbox (each phone still chooses).
    pub documents_to_inbox: bool,
    pub people_managers: PeopleManagers,
    pub default_space: PhotoSpace,
    /// Sub-albums offered when filing into an album, such as `%year/%month`.
    pub album_nesting: Option<String>,
    /// Convert videos browsers can't play (HEVC) into H.264 copies.
    pub video_conversion: bool,
    /// Store photos and videos as uploaded, or compressed.
    pub compression: crate::compress::Compression,
}

impl Default for PhotoSettings {
    fn default() -> Self {
        Self {
            analysis: true,
            people: true,
            tags: true,
            documents: true,
            descriptions: true,
            content_search: true,
            places: true,
            events: EventSettings::default(),
            duplicates: true,
            documents_to_inbox: true,
            people_managers: PeopleManagers::Members,
            default_space: PhotoSpace::Family,
            album_nesting: None,
            video_conversion: true,
            compression: crate::compress::Compression::default(),
        }
    }
}

impl AppSettings for PhotoSettings {
    const APP: AppId = AppId::Photos;

    fn validate(&self) -> Result<()> {
        if !(2..=50).contains(&self.events.min_photos) {
            return Err(Error::validation("an event has 2 to 50 photos at least"));
        }
        if !(1..=72).contains(&self.events.max_gap_hours) {
            return Err(Error::validation("the gap in an event is 1 to 72 hours"));
        }
        if let Some(p) = &self.album_nesting {
            super::albums::check_pattern(p)?;
        }
        self.compression.validate().map_err(Error::validation)
    }
}

impl PhotoSettings {
    /// Whether the household lets analysis do this.
    pub fn allows(&self, cap: PhotoTask) -> bool {
        self.analysis
            && match cap {
                PhotoTask::Faces => self.people,
                PhotoTask::PhotoTags => self.tags,
                PhotoTask::PhotoCaptions => self.descriptions,
                PhotoTask::PhotoSearch => self.content_search,
                PhotoTask::PhotoDocuments => self.documents,
            }
    }
}

pub async fn get(db: &PgPool, household_id: Uuid) -> Result<PhotoSettings> {
    app_settings::household(db, household_id).await
}

/// Save new settings and catch up with what they turned on: analysis of photos not yet analysed
/// with the new choices, and town names for photos with a position.
pub async fn set(db: &PgPool, household_id: Uuid, new: PhotoSettings) -> Result<PhotoSettings> {
    let old = get(db, household_id).await?;
    app_settings::set_household(db, household_id, &new).await?;
    if PhotoTask::ALL
        .iter()
        .any(|&c| new.allows(c) && !old.allows(c))
    {
        super::analysis::backfill(db, household_id).await?;
    }
    if new.places != old.places {
        name_places(db, household_id, new.places).await?;
    }
    Ok(new)
}

/// Name every positioned photo's place, or forget the names (positions stay).
async fn name_places(db: &PgPool, household_id: Uuid, on: bool) -> Result<()> {
    if !on {
        sqlx::query(
            "UPDATE photos SET place_city = NULL, place_country = NULL WHERE household_id = $1",
        )
        .bind(household_id)
        .execute(db)
        .await?;
        return Ok(());
    }
    let rows: Vec<(Uuid, f64, f64)> = sqlx::query_as(
        "SELECT id, lat, lon FROM photos
         WHERE household_id = $1 AND lat IS NOT NULL AND lon IS NOT NULL",
    )
    .bind(household_id)
    .fetch_all(db)
    .await?;
    let (mut ids, mut cities, mut countries) = (Vec::new(), Vec::new(), Vec::new());
    for (id, lat, lon) in rows {
        if let Some(p) = crate::places::nearest(lat, lon) {
            ids.push(id);
            cities.push(p.city);
            countries.push(p.country);
        }
    }
    sqlx::query(
        "UPDATE photos p SET place_city = n.city, place_country = n.country
         FROM unnest($1::uuid[], $2::text[], $3::text[]) AS n(id, city, country)
         WHERE p.id = n.id",
    )
    .bind(&ids)
    .bind(&cities)
    .bind(&countries)
    .execute(db)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_settings_take_their_default() {
        let s: PhotoSettings =
            serde_json::from_value(serde_json::json!({"people": false, "events": {"on": false}}))
                .unwrap();
        assert!(!s.people && !s.events.on);
        assert!(s.analysis && s.tags && s.places && s.video_conversion);
        assert_eq!(s.events.min_photos, 3);
        assert!(s.validate().is_ok());
    }

    #[test]
    fn out_of_range_values_are_refused() {
        let mut s = PhotoSettings::default();
        s.events.min_photos = 1;
        assert!(s.validate().is_err());
        s.events.min_photos = 3;
        s.events.max_gap_hours = 100;
        assert!(s.validate().is_err());
        s.events.max_gap_hours = 8;
        s.album_nesting = Some("%nope".into());
        assert!(s.validate().is_err());
        s.album_nesting = Some("%year/%month".into());
        assert!(s.validate().is_ok());
    }

    #[test]
    fn the_main_switch_turns_every_analysis_off() {
        let s = PhotoSettings {
            analysis: false,
            ..Default::default()
        };
        assert!(PhotoTask::ALL.iter().all(|&c| !s.allows(c)));
        let s = PhotoSettings {
            people: false,
            ..Default::default()
        };
        assert!(!s.allows(PhotoTask::Faces) && s.allows(PhotoTask::PhotoTags));
    }
}
