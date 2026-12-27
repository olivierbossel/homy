//! Photo analysis, in the background after the thumbnail: a perceptual hash for near-duplicates,
//! then what the household chose for each photo capability (Settings → AI): an image embedding
//! for search, tags, a caption, document detection, and faces. Each photo records what analysed
//! it, so choosing another model or provider re-analyses the library (see [`BACKFILL_JOB`]).

use super::people::{self, Alone};
use super::signatures::{self, Others, SAME_FACE, Whose};
use super::vocabulary::{self, DOCUMENT_PROMPTS, TAGS};
use crate::ai::{self, AiDefaults, Capability, Choice, UsageKind};
use crate::error::{Error, Result};
use crate::files;
use crate::models::Models;
use crate::new_id;
use crate::spaces::Viewer;
use crate::storage::Stores;
use homy_ai::{Attachment, ExtractRequest};
use homy_jobs::Outcome;
use homy_models::{ModelSpec, paper, vision};
use image::DynamicImage;
use pgvector::Vector;
use serde_json::{Map, Value, json};
use sqlx::{FromRow, PgConnection, PgPool};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use uuid::Uuid;

/// Job kind that analyses one photo.
pub const ANALYZE_JOB: &str = "photo.analyze";
/// Job kind that analyses a household's photos not yet analysed with its current choices, a
/// batch at a time.
pub const BACKFILL_JOB: &str = "photos.analyze";
/// Job kind that finds a member's faces again after they let face recognition back in.
pub const FACES_BACK_JOB: &str = "photos.faces_back";
const BATCH: i64 = 20;
/// Longest side of the image the models read.
const ANALYZE_SIZE: u32 = 1280;
/// Longest side of the image sent to a provider.
const PROVIDER_SIZE: u32 = 1024;
pub(super) const FACE_MIN_SCORE: f32 = 0.6;
/// Smaller faces (in pixels of the analysed image) are too blurry to recognise.
const FACE_MIN_PX: f32 = 20.0;
/// A tag is kept when the model gives it at least this share (or the model's own `tag_min`).
const TAG_MIN: f32 = 0.2;
const TAG_MAX: usize = 3;
/// CLIP logit scale.
const CLIP_SCALE: f32 = 100.0;

/// One thing analysis does to a photo. A photo records what did each of them, so several can come
/// from one setting (see [`Capability`]) and still be turned off apart in the Photos settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PhotoTask {
    /// An embedding, to search photos by description.
    PhotoSearch,
    /// Things and animals.
    PhotoTags,
    /// A sentence.
    PhotoCaptions,
    /// Telling documents and receipts apart from photos.
    PhotoDocuments,
    Faces,
}

impl PhotoTask {
    pub const ALL: [PhotoTask; 5] = [
        Self::PhotoSearch,
        Self::PhotoTags,
        Self::PhotoCaptions,
        Self::PhotoDocuments,
        Self::Faces,
    ];

    /// How a photo records it (`photos.analysis`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PhotoSearch => "photo_search",
            Self::PhotoTags => "photo_tags",
            Self::PhotoCaptions => "photo_captions",
            Self::PhotoDocuments => "photo_documents",
            Self::Faces => "faces",
        }
    }

    /// The setting that says what does it.
    pub fn capability(self) -> Capability {
        match self {
            Self::PhotoSearch | Self::PhotoTags | Self::PhotoDocuments => Capability::PhotoVision,
            Self::PhotoCaptions => Capability::PhotoCaptions,
            Self::Faces => Capability::Faces,
        }
    }

    /// What a local model must be able to do for it.
    fn local(self) -> Option<homy_models::Capability> {
        match self {
            Self::PhotoSearch => Some(homy_models::Capability::ImageSearch),
            Self::PhotoTags => Some(homy_models::Capability::Tags),
            Self::PhotoDocuments => Some(homy_models::Capability::Documents),
            Self::Faces => Some(homy_models::Capability::Faces),
            Self::PhotoCaptions => None,
        }
    }

    /// Without AI: names, places and dates to search, and photos that look like paper. Things
    /// and animals take a model.
    fn simple(self) -> Choice {
        match self {
            Self::PhotoTags | Self::Faces => Choice::Off,
            _ => Choice::Simple,
        }
    }
}

/// The capabilities photo analysis uses.
pub const CAPABILITIES: [Capability; 4] = [
    Capability::PhotoVision,
    Capability::PhotoCaptions,
    Capability::PhotoQuality,
    Capability::Faces,
];

/// What does `task` for the household now.
pub async fn choice(
    db: &PgPool,
    household_id: Uuid,
    d: &AiDefaults,
    m: &Models,
    task: PhotoTask,
) -> Result<Choice> {
    let choice = ai::choice(db, household_id, d, m, task.capability()).await?;
    Ok(match choice {
        Choice::Simple => task.simple(),
        // A model that does only part of it leaves the rest to the simple way.
        Choice::Local(id) => {
            let able = m
                .catalog
                .get(&id)
                .is_some_and(|spec| task.local().is_some_and(|c| spec.can(c)));
            if able {
                Choice::Local(id)
            } else {
                task.simple()
            }
        }
        // A service tags photos but can't index them: the model on this server still does.
        Choice::Provider(_) if task == PhotoTask::PhotoSearch => {
            match ai::default_ready(db, m, Capability::PhotoVision).await? {
                Some(id) => Choice::Local(id),
                None => Choice::Simple,
            }
        }
        c => c,
    })
}

/// What a household uses for each photo task now.
#[derive(Clone)]
pub struct Plan {
    choices: Vec<(PhotoTask, Choice)>,
}

/// How a photo records that its hash and sharpness were measured (`photos.analysis`): a better
/// measure looks at the library again.
const QUALITY: (&str, &str) = ("quality", "1");

/// Version of the simple document check: a better one looks at the library again.
const SIMPLE_DOCUMENTS: &str = "simple:1";

/// What a photo records once `cap` is done with this choice; `None` when there is nothing to do
/// to the photo: simple search and descriptions only use what is already known about it.
fn signature(cap: PhotoTask, c: &Choice) -> Option<String> {
    match c {
        Choice::Off => None,
        Choice::Simple => (cap == PhotoTask::PhotoDocuments).then(|| SIMPLE_DOCUMENTS.to_string()),
        Choice::Local(id) => Some(format!("local:{id}")),
        Choice::Provider(p) => Some(format!("provider:{}:{}", p.name(), p.model())),
    }
}

impl Plan {
    pub async fn of(db: &PgPool, household_id: Uuid, d: &AiDefaults, m: &Models) -> Result<Self> {
        let settings = super::settings::get(db, household_id).await?;
        let mut choices = Vec::new();
        for cap in PhotoTask::ALL {
            let choice = if settings.allows(cap) {
                choice(db, household_id, d, m, cap).await?
            } else {
                Choice::Off
            };
            choices.push((cap, choice));
        }
        // Finding shots that are almost the same compares what search indexes: when nothing on
        // this server indexes photos for search, it is done for that.
        if settings.analysis
            && settings.duplicates
            && let Some((_, search)) = choices.iter_mut().find(|c| c.0 == PhotoTask::PhotoSearch)
            && !matches!(search, Choice::Local(_))
            && let c @ Choice::Local(_) =
                ai::choice(db, household_id, d, m, Capability::PhotoQuality).await?
        {
            *search = c;
        }
        Ok(Plan { choices })
    }

    fn get(&self, cap: PhotoTask) -> &Choice {
        self.choices
            .iter()
            .find(|(c, _)| *c == cap)
            .map(|(_, c)| c)
            .unwrap_or(&Choice::Off)
    }

    /// What analyses each capability that is on, as a photo records it, and the measures every
    /// photo gets.
    pub fn signatures(&self) -> Map<String, Value> {
        self.choices
            .iter()
            .filter_map(|(cap, c)| signature(*cap, c).map(|s| (cap.as_str().to_string(), json!(s))))
            .chain([(QUALITY.0.to_string(), json!(QUALITY.1))])
            .collect()
    }
}

#[derive(FromRow)]
struct Row {
    household_id: Uuid,
    status: String,
    kind: String,
    file_id: Uuid,
    preview_file_id: Option<Uuid>,
    analysis: Value,
    created_by: Option<Uuid>,
}

/// Queue the analysis of one photo.
pub async fn enqueue<'e>(
    db: impl sqlx::PgExecutor<'e>,
    household_id: Uuid,
    id: Uuid,
) -> Result<()> {
    homy_jobs::enqueue(
        db,
        homy_jobs::NewJob::new(ANALYZE_JOB, json!({ "photo_id": id })).household(household_id),
    )
    .await?;
    Ok(())
}

/// Queue the analysis of a household's library, unless it is already queued. One that is running
/// may have read the choices before they changed, so it doesn't count.
pub async fn backfill(db: &PgPool, household_id: Uuid) -> Result<()> {
    let queued: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM jobs WHERE kind = $1 AND household_id = $2
                          AND status = 'queued')",
    )
    .bind(BACKFILL_JOB)
    .bind(household_id)
    .fetch_one(db)
    .await?;
    if !queued {
        homy_jobs::enqueue(
            db,
            homy_jobs::NewJob::new(BACKFILL_JOB, json!({})).household(household_id),
        )
        .await?;
    }
    Ok(())
}

/// Queue the analysis of every library that has photos to catch up with (at the start of the
/// server: a new version may measure something new).
pub async fn backfill_all(db: &PgPool) -> Result<()> {
    let households: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT household_id FROM photos
         WHERE status = 'ready' AND NOT analysis @> $1",
    )
    .bind(json!({ QUALITY.0: QUALITY.1 }))
    .fetch_all(db)
    .await?;
    for h in households {
        backfill(db, h).await?;
    }
    Ok(())
}

/// Analyse the next photos of a household that its current choices haven't analysed; the job goes
/// on with the rest at its next turn.
pub async fn backfill_batch(
    db: &PgPool,
    storage: &Stores,
    d: &AiDefaults,
    m: &Models,
    household_id: Uuid,
) -> Result<Outcome> {
    let plan = Plan::of(db, household_id, d, m).await?;
    let job = homy_jobs::current();
    let left: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM photos
         WHERE household_id = $1 AND status = 'ready' AND NOT analysis @> $2",
    )
    .bind(household_id)
    .bind(Value::Object(plan.signatures()))
    .fetch_one(db)
    .await?;
    job.left(left);
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM photos
         WHERE household_id = $1 AND status = 'ready'
           AND NOT analysis @> $2
         ORDER BY created_at DESC LIMIT $3",
    )
    .bind(household_id)
    .bind(Value::Object(plan.signatures()))
    .bind(BATCH)
    .fetch_all(db)
    .await?;
    for &id in &ids {
        if job.should_stop() {
            return Ok(Outcome::Again(json!({})));
        }
        analyze_with(db, storage, m, &plan, id).await?;
        job.step(1);
    }
    if ids.len() as i64 == BATCH {
        return Ok(Outcome::Again(json!({})));
    }
    if let Choice::Local(model) = plan.get(PhotoTask::Faces) {
        people::group_waiting(db, household_id, model).await?;
    }
    Ok(Outcome::Done)
}

/// Analyse one photo with the household's current choices.
pub async fn analyze(
    db: &PgPool,
    storage: &Stores,
    d: &AiDefaults,
    m: &Models,
    id: Uuid,
) -> Result<()> {
    let household_id: Option<Uuid> =
        sqlx::query_scalar("SELECT household_id FROM photos WHERE id = $1")
            .bind(id)
            .fetch_optional(db)
            .await?;
    let Some(household_id) = household_id else {
        return Ok(());
    };
    let plan = Plan::of(db, household_id, d, m).await?;
    analyze_with(db, storage, m, &plan, id).await
}

async fn analyze_with(
    db: &PgPool,
    storage: &Stores,
    m: &Models,
    plan: &Plan,
    id: Uuid,
) -> Result<()> {
    let row: Option<Row> = sqlx::query_as(
        "SELECT household_id, status, kind, file_id, preview_file_id, analysis, created_by
         FROM photos WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    let Some(row) = row else {
        return Ok(());
    };
    if row.status != "ready" {
        return Ok(());
    }
    let wanted = plan.signatures();
    let todo: Vec<PhotoTask> = PhotoTask::ALL
        .into_iter()
        .filter(|c| {
            wanted
                .get(c.as_str())
                .is_some_and(|s| row.analysis.get(c.as_str()) != Some(s))
        })
        .collect();
    let measured = row.analysis.get(QUALITY.0) == wanted.get(QUALITY.0);
    if todo.is_empty() && measured {
        return Ok(());
    }
    let img = image(db, storage, &row).await?;
    let mut done = Map::new();
    let Some(img) = img else {
        // Nothing to look at: don't try again with these choices.
        return save(db, id, &wanted).await;
    };
    let img = Arc::new(img);
    if !measured {
        measure(db, id, img.clone(), row.kind != "video").await?;
        done.insert(QUALITY.0.into(), json!(QUALITY.1));
    }

    let mut clip: HashMap<String, Vec<f32>> = HashMap::new();
    let mut provider_caps: Vec<PhotoTask> = Vec::new();
    for &cap in &todo {
        let choice = plan.get(cap);
        let sig = wanted[cap.as_str()].clone();
        match choice {
            Choice::Off => {}
            Choice::Simple => {
                let img = img.clone();
                let found = tokio::task::spawn_blocking(move || paper::looks_like_document(&img))
                    .await
                    .map_err(Error::internal)?;
                super::documents::suggest(db, id, found).await?;
                done.insert(cap.as_str().into(), sig);
            }
            Choice::Provider(_) => provider_caps.push(cap),
            Choice::Local(model) => {
                let Some(spec) = m.ready(model) else { continue };
                let result = match cap {
                    PhotoTask::Faces => faces(db, m, spec, row.household_id, id, &img).await,
                    _ => local_clip(db, m, spec, cap, id, &img, &mut clip).await,
                };
                match result {
                    Ok(()) => {}
                    // A model that can't read this photo won't next time either.
                    Err(Error::Unavailable(e)) => {
                        tracing::warn!(photo = %id, model, "photo analysis: {e}")
                    }
                    Err(e) => {
                        save(db, id, &done).await?;
                        return Err(e);
                    }
                }
                done.insert(cap.as_str().into(), sig);
            }
        }
    }
    if !provider_caps.is_empty() {
        // One call per provider, for all it does.
        let mut by_provider: Vec<(String, Vec<PhotoTask>)> = Vec::new();
        for cap in provider_caps {
            let sig = wanted[cap.as_str()]
                .as_str()
                .unwrap_or_default()
                .to_string();
            match by_provider.iter_mut().find(|(s, _)| *s == sig) {
                Some((_, caps)) => caps.push(cap),
                None => by_provider.push((sig, vec![cap])),
            }
        }
        for (_, caps) in by_provider {
            let Choice::Provider(p) = plan.get(caps[0]).clone() else {
                continue;
            };
            if let Err(e) = describe(db, p, &row, id, &img, &caps).await {
                save(db, id, &done).await?;
                return Err(e);
            }
            for cap in caps {
                done.insert(cap.as_str().into(), wanted[cap.as_str()].clone());
            }
        }
    }
    save(db, id, &done).await?;
    super::smart_sort::after_analysis(db, storage, id).await
}

/// Measure a photo's hash, to find others that look the same, and how sharp it is (not for a
/// video, where one frame says little).
async fn measure(db: &PgPool, id: Uuid, img: Arc<DynamicImage>, sharp: bool) -> Result<()> {
    let (phash, sharpness) = tokio::task::spawn_blocking(move || {
        let sharpness = sharp.then(|| vision::sharpness(&img)).flatten();
        (vision::phash(&img) as i64, sharpness)
    })
    .await
    .map_err(Error::internal)?;
    sqlx::query("UPDATE photos SET phash = $2, sharpness = $3 WHERE id = $1")
        .bind(id)
        .bind(phash)
        .bind(sharpness)
        .execute(db)
        .await?;
    Ok(())
}

/// Record what analysed a photo (merged into what did before).
async fn save(db: &PgPool, id: Uuid, done: &Map<String, Value>) -> Result<()> {
    sqlx::query("UPDATE photos SET analysis = analysis || $2 WHERE id = $1")
        .bind(id)
        .bind(Value::Object(done.clone()))
        .execute(db)
        .await?;
    Ok(())
}

fn model_err(e: homy_models::ModelError) -> Error {
    match e {
        homy_models::ModelError::Io(e) => Error::internal(e),
        e => Error::Unavailable(e.to_string()),
    }
}

/// The CLIP text embeddings of a list of prompts, computed once per model.
async fn prompts(
    m: &Models,
    spec: &ModelSpec,
    key: &str,
    texts: &[String],
) -> Result<Arc<Vec<Vec<f32>>>> {
    type Cache = Mutex<HashMap<String, Arc<Vec<Vec<f32>>>>>;
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let k = format!("{}:{key}", spec.id);
    if let Some(v) = cache.lock().unwrap().get(&k) {
        return Ok(v.clone());
    }
    let mut out = Vec::with_capacity(texts.len());
    for t in texts {
        out.push(m.runtime.clip_text(spec, t).await.map_err(model_err)?);
    }
    let out = Arc::new(out);
    cache.lock().unwrap().insert(k, out.clone());
    Ok(out)
}

/// Embedding, tags or document detection with a local CLIP model.
async fn local_clip(
    db: &PgPool,
    m: &Models,
    spec: &ModelSpec,
    cap: PhotoTask,
    id: Uuid,
    img: &DynamicImage,
    cache: &mut HashMap<String, Vec<f32>>,
) -> Result<()> {
    let image = match cache.get(&spec.id) {
        Some(v) => v.clone(),
        None => {
            let v = m.runtime.clip_image(spec, img).await.map_err(model_err)?;
            cache.insert(spec.id.clone(), v.clone());
            v
        }
    };
    match cap {
        PhotoTask::PhotoSearch => {
            sqlx::query("UPDATE photos SET embedding = $2, embed_model = $3 WHERE id = $1")
                .bind(id)
                .bind(Vector::from(image))
                .bind(&spec.id)
                .execute(db)
                .await?;
        }
        PhotoTask::PhotoTags => {
            let texts: Vec<String> = TAGS.iter().map(|t| vocabulary::prompt(t.1)).collect();
            let text = prompts(m, spec, "tags", &texts).await?;
            let logits: Vec<f32> = text.iter().map(|t| vision::dot(&image, t)).collect();
            let probs = vision::softmax(&logits, CLIP_SCALE);
            let mut ranked: Vec<(usize, f32)> = probs.into_iter().enumerate().collect();
            ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
            let tags: Vec<(&str, f32)> = ranked
                .into_iter()
                .take(TAG_MAX)
                .filter(|(_, p)| *p >= spec.tag_min.unwrap_or(TAG_MIN))
                .map(|(i, p)| (TAGS[i].0, p))
                .collect();
            set_tags(db, id, &tags, "local").await?;
        }
        PhotoTask::PhotoDocuments => {
            let texts: Vec<String> = DOCUMENT_PROMPTS.iter().map(|d| d.1.to_string()).collect();
            let text = prompts(m, spec, "documents", &texts).await?;
            let logits: Vec<f32> = text.iter().map(|t| vision::dot(&image, t)).collect();
            let probs = vision::softmax(&logits, CLIP_SCALE);
            let mut kinds: HashMap<&str, f32> = HashMap::new();
            for (p, (kind, _)) in probs.iter().zip(DOCUMENT_PROMPTS) {
                if let Some(k) = kind {
                    *kinds.entry(k).or_default() += p;
                }
            }
            let total: f32 = kinds.values().sum();
            let kind = (total >= 0.6)
                .then(|| {
                    kinds
                        .into_iter()
                        .max_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|k| k.0)
                })
                .flatten();
            set_document(db, id, kind).await?;
        }
        _ => {}
    }
    Ok(())
}

async fn set_tags(db: &PgPool, id: Uuid, tags: &[(&str, f32)], source: &str) -> Result<()> {
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM photo_tags WHERE photo_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    for (label, confidence) in tags {
        sqlx::query(
            "INSERT INTO photo_tags (photo_id, label, confidence, source) VALUES ($1, $2, $3, $4)
             ON CONFLICT DO NOTHING",
        )
        .bind(id)
        .bind(label)
        .bind(confidence)
        .bind(source)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Record what kind of document a photo shows. One a member kept as a photo stays one.
async fn set_document(db: &PgPool, id: Uuid, kind: Option<&str>) -> Result<()> {
    sqlx::query(
        "UPDATE photos SET document_kind = CASE WHEN document_guess IS DISTINCT FROM 'kept'
                                                THEN $2 END
         WHERE id = $1",
    )
    .bind(id)
    .bind(kind)
    .execute(db)
    .await?;
    Ok(())
}

/// A face a model found in a photo.
pub(super) struct Found {
    /// x, y, width, height as fractions of the photo.
    pub bbox: Vec<f32>,
    pub score: f32,
    pub embedding: Vec<f32>,
}

impl Found {
    /// The faces large enough to recognise.
    pub fn all(found: Vec<homy_models::faces::Face>, width: u32, height: u32) -> Vec<Found> {
        let (w, h) = (width as f32, height as f32);
        found
            .into_iter()
            .filter_map(|f| {
                let [x1, y1, x2, y2] = f.detection.bbox;
                let (x1, y1, x2, y2) = (x1.max(0.0), y1.max(0.0), x2.min(w), y2.min(h));
                (x2 - x1 >= FACE_MIN_PX && y2 - y1 >= FACE_MIN_PX).then(|| Found {
                    bbox: vec![x1 / w, y1 / h, (x2 - x1) / w, (y2 - y1) / h],
                    score: f.detection.score,
                    embedding: f.embedding,
                })
            })
            .collect()
    }
}

/// A face already on the photo, found by the same or another model.
#[derive(FromRow)]
struct Known {
    id: Uuid,
    person_id: Option<Uuid>,
    #[sqlx(rename = "box")]
    bbox: Vec<f32>,
    hidden: bool,
    unassigned: bool,
    /// Its person has a name, or is a member or a contact.
    named: bool,
}

/// For each face found, the known one at the same place: the best overlaps first, each used once.
fn same_faces(found: &[Found], known: &[Known]) -> Vec<Option<usize>> {
    let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
    for (i, f) in found.iter().enumerate() {
        for (j, k) in known.iter().enumerate() {
            let o = overlap(&f.bbox, &k.bbox);
            if o >= SAME_FACE {
                pairs.push((o, i, j));
            }
        }
    }
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut same = vec![None; found.len()];
    let mut used = vec![false; known.len()];
    for (_, i, j) in pairs {
        if same[i].is_none() && !used[j] {
            same[i] = Some(j);
            used[j] = true;
        }
    }
    same
}

/// Find the faces in a photo with a local model and recognise who they are. A face another model
/// found before at the same place keeps its person and what members said of it.
async fn faces(
    db: &PgPool,
    m: &Models,
    spec: &ModelSpec,
    household_id: Uuid,
    id: Uuid,
    img: &DynamicImage,
) -> Result<()> {
    let found = m
        .runtime
        .faces(spec, img, FACE_MIN_SCORE)
        .await
        .map_err(model_err)?;
    let found = Found::all(found, img.width(), img.height());
    let mut others = Others::default();
    let (mut tx, sigs) = loop {
        let sigs = signatures::load(&mut *db.acquire().await?, household_id).await?;
        others.read(m, &sigs, &spec.id, img).await;
        let mut tx = db.begin().await?;
        people::lock(&mut tx, household_id).await?;
        // Someone may have opted out while the models read, known to a model that didn't.
        let now = signatures::load(&mut tx, household_id).await?;
        if now.iter().all(|n| {
            sigs.iter()
                .any(|s| s.person_id == n.person_id && s.model == n.model)
        }) {
            break (tx, now);
        }
    };
    let known: Vec<Known> = sqlx::query_as(
        "SELECT f.id, f.person_id, f.box, f.hidden, f.unassigned,
                coalesce(pe.name IS NOT NULL OR pe.user_id IS NOT NULL
                         OR pe.contact_id IS NOT NULL, false) AS named
         FROM photo_faces f LEFT JOIN people pe ON pe.id = f.person_id
         WHERE f.photo_id = $1 AND f.model <> $2 AND f.box IS NOT NULL",
    )
    .bind(id)
    .bind(people::BY_HAND)
    .fetch_all(&mut *tx)
    .await?;
    let same = same_faces(&found, &known);
    // Replaced by the ones found now. What this model misses goes too, unless members said
    // something of it. People named by hand stay.
    let gone: Vec<Uuid> = known
        .iter()
        .enumerate()
        .filter(|(j, k)| same.contains(&Some(*j)) || !(k.named || k.hidden || k.unassigned))
        .map(|(_, k)| k.id)
        .collect();
    sqlx::query("DELETE FROM photo_faces WHERE id = ANY($1)")
        .bind(&gone)
        .execute(&mut *tx)
        .await?;
    // People of photos this model hasn't read yet can't be recognised: nobody new is made of a
    // face that may be theirs.
    let reading: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM photo_faces f JOIN photos p ON p.id = f.photo_id
                        WHERE f.household_id = $1 AND f.photo_id <> $2 AND f.person_id IS NOT NULL
                          AND f.model NOT IN ($3, $4) AND p.status = 'ready'
                          AND p.analysis->>'faces' IS DISTINCT FROM $5)",
    )
    .bind(household_id)
    .bind(id)
    .bind(&spec.id)
    .bind(people::BY_HAND)
    .bind(format!("local:{}", spec.id))
    .fetch_one(&mut *tx)
    .await?;
    for (f, same) in found.into_iter().zip(same) {
        let before = same.map(|j| &known[j]);
        let mut person = before.and_then(|k| k.person_id);
        let mut alone = if reading { Alone::Wait } else { Alone::Group };
        if person.is_none() {
            match signatures::whose(&sigs, &others, &spec.id, &f) {
                Whose::Theirs {
                    person: p,
                    opted_out: true,
                } => {
                    signatures::learn(&mut tx, p, &spec.id, &f.embedding).await?;
                    continue;
                }
                Whose::Theirs { person: p, .. } => {
                    if before.is_none_or(|k| !k.unassigned) {
                        person = Some(p);
                    }
                }
                // One already there before the change was not theirs.
                Whose::Unsure if before.is_none() => alone = Alone::Drop,
                Whose::Unsure | Whose::NoOnes => {}
            }
        }
        let (hidden, unassigned) = before.map_or((false, false), |k| (k.hidden, k.unassigned));
        let face = insert_face(&mut tx, household_id, id, &spec.id, f, person).await?;
        if hidden || unassigned {
            sqlx::query("UPDATE photo_faces SET hidden = $2, unassigned = $3 WHERE id = $1")
                .bind(face)
                .bind(hidden)
                .bind(unassigned)
                .execute(&mut *tx)
                .await?;
        } else if person.is_none() {
            people::recognise(&mut tx, face, alone).await?;
        }
    }
    // Someone nobody named, whose only faces this model doesn't find.
    let was: Vec<Uuid> = known.iter().filter_map(|k| k.person_id).collect();
    sqlx::query(
        "DELETE FROM people pe WHERE pe.id = ANY($1) AND pe.name IS NULL AND pe.user_id IS NULL
           AND pe.contact_id IS NULL AND NOT pe.opted_out
           AND NOT EXISTS (SELECT 1 FROM photo_faces f WHERE f.person_id = pe.id)",
    )
    .bind(&was)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

async fn insert_face(
    tx: &mut PgConnection,
    household_id: Uuid,
    photo: Uuid,
    model: &str,
    f: Found,
    person: Option<Uuid>,
) -> Result<Uuid> {
    let face = new_id();
    sqlx::query(
        "INSERT INTO photo_faces (id, household_id, photo_id, model, box, score, embedding, person_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(face)
    .bind(household_id)
    .bind(photo)
    .bind(model)
    .bind(f.bbox)
    .bind(f.score)
    .bind(Vector::from(f.embedding))
    .bind(person)
    .execute(tx)
    .await?;
    Ok(face)
}

/// The image the models read: a HEIC's JPEG preview, a video's poster, else the original, upright
/// and at most [`ANALYZE_SIZE`]. `None` when there is nothing to look at.
async fn image(db: &PgPool, storage: &Stores, row: &Row) -> Result<Option<DynamicImage>> {
    let source = match (row.kind.as_str(), row.preview_file_id) {
        (_, Some(p)) => p,
        ("video", None) => return Ok(None),
        _ => row.file_id,
    };
    let f = files::content(db, storage, row.household_id, source).await?;
    Ok(tokio::task::spawn_blocking(move || {
        let exif = super::read_exif(&f.bytes);
        super::upright(&f.bytes, &f.mime, exif.as_ref()).map(|i| {
            if i.width().max(i.height()) > ANALYZE_SIZE {
                i.thumbnail(ANALYZE_SIZE, ANALYZE_SIZE)
            } else {
                i
            }
        })
    })
    .await
    .map_err(Error::internal)?
    .ok())
}

/// Queue [`FACES_BACK_JOB`] for every member of the household whose faces are still to be found
/// again: their signature is kept until they are.
pub async fn faces_back_all(db: &PgPool, household_id: Uuid) -> Result<()> {
    let people: Vec<Uuid> = sqlx::query_scalar(
        "SELECT p.id FROM people p
         WHERE p.household_id = $1 AND NOT p.opted_out
           AND EXISTS (SELECT 1 FROM people_signatures s WHERE s.person_id = p.id)
           AND NOT EXISTS (SELECT 1 FROM jobs j WHERE j.household_id = $1 AND j.kind = $2
                             AND j.status IN ('queued', 'running')
                             AND j.payload->>'person_id' = p.id::text)",
    )
    .bind(household_id)
    .bind(FACES_BACK_JOB)
    .fetch_all(db)
    .await?;
    for person in people {
        homy_jobs::enqueue(
            db,
            homy_jobs::NewJob::new(FACES_BACK_JOB, json!({ "person_id": person }))
                .household(household_id),
        )
        .await?;
    }
    Ok(())
}

/// Find a member's faces again once they let face recognition back in: the faces that matched
/// their signatures were dropped while they kept out, so the photos analysed for faces are read
/// again, a batch at a time, each with the model it was analysed with, and the faces like the
/// signatures are added to their person. Faces of others are left as they are. The signatures are
/// deleted at the end.
pub async fn faces_back_batch(
    db: &PgPool,
    storage: &Stores,
    m: &Models,
    person: Uuid,
    after: Option<Uuid>,
) -> Result<Outcome> {
    let me: Option<(Uuid, bool)> =
        sqlx::query_as("SELECT household_id, opted_out FROM people WHERE id = $1")
            .bind(person)
            .fetch_optional(db)
            .await?;
    // Gone, or out again.
    let Some((household_id, false)) = me else {
        return Ok(Outcome::Done);
    };
    let mut sigs = signatures::load(&mut *db.acquire().await?, household_id).await?;
    sigs.retain(|s| s.person_id == person);
    // Nothing to look for, or no model left to look with.
    if !sigs.iter().any(|s| m.ready(&s.model).is_some()) {
        return signatures::clear(db, person).await.map(Outcome::from);
    }
    let job = homy_jobs::current();
    let left: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM photos
         WHERE household_id = $1 AND status = 'ready' AND analysis->>'faces' LIKE 'local:%'
           AND ($2::uuid IS NULL OR id > $2)",
    )
    .bind(household_id)
    .bind(after)
    .fetch_one(db)
    .await?;
    job.left(left);
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM photos
         WHERE household_id = $1 AND status = 'ready' AND analysis->>'faces' LIKE 'local:%'
           AND ($2::uuid IS NULL OR id > $2)
         ORDER BY id LIMIT $3",
    )
    .bind(household_id)
    .bind(after)
    .bind(BATCH)
    .fetch_all(db)
    .await?;
    let mut last = after;
    for &id in &ids {
        if job.should_stop() {
            return Ok(Outcome::Again(
                json!({ "person_id": person, "after": last }),
            ));
        }
        // Counted first: a photo that can't be read is skipped, and done with too.
        last = Some(id);
        job.step(1);
        let row: Option<Row> = sqlx::query_as(
            "SELECT household_id, status, kind, file_id, preview_file_id, analysis, created_by
             FROM photos WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(db)
        .await?;
        let Some(row) = row else { continue };
        let Some(spec) = row.analysis["faces"]
            .as_str()
            .and_then(|s| s.strip_prefix("local:"))
            .and_then(|model| m.ready(model))
        else {
            continue;
        };
        let Some(img) = image(db, storage, &row).await? else {
            continue;
        };
        let found = match m.runtime.faces(spec, &img, FACE_MIN_SCORE).await {
            Ok(f) => Found::all(f, img.width(), img.height()),
            Err(e) => {
                tracing::warn!(photo = %id, model = spec.id, "finding faces again: {e}");
                continue;
            }
        };
        let mut others = Others::default();
        others.read(m, &sigs, &spec.id, &img).await;
        let mut tx = db.begin().await?;
        people::lock(&mut tx, household_id).await?;
        // Out again while the photo was read: nothing of them is kept.
        let out: Option<bool> = sqlx::query_scalar("SELECT opted_out FROM people WHERE id = $1")
            .bind(person)
            .fetch_optional(&mut *tx)
            .await?;
        if out != Some(false) {
            return Ok(Outcome::Done);
        }
        let kept: Vec<(Uuid, Vec<f32>, bool)> = sqlx::query_as(
            "SELECT id, box, person_id IS NULL AND NOT hidden AND NOT unassigned
             FROM photo_faces WHERE photo_id = $1 AND box IS NOT NULL",
        )
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
        for f in found {
            if !matches!(
                signatures::whose(&sigs, &others, &spec.id, &f),
                Whose::Theirs { .. }
            ) {
                continue;
            }
            match kept.iter().find(|k| overlap(&k.1, &f.bbox) >= SAME_FACE) {
                None => {
                    insert_face(&mut tx, household_id, id, &spec.id, f, Some(person)).await?;
                }
                // Found again meanwhile, and no one's yet.
                Some((face, _, true)) => {
                    sqlx::query("UPDATE photo_faces SET person_id = $2 WHERE id = $1")
                        .bind(face)
                        .bind(person)
                        .execute(&mut *tx)
                        .await?;
                }
                Some(_) => {}
            }
        }
        tx.commit().await?;
    }
    if ids.len() as i64 == BATCH {
        return Ok(Outcome::Again(
            json!({ "person_id": person, "after": last }),
        ));
    }
    signatures::clear(db, person).await.map(Outcome::from)
}

pub(super) fn cosine_distance(a: &[f32], b: &[f32]) -> f64 {
    let (mut dot, mut na, mut nb) = (0f64, 0f64, 0f64);
    for (x, y) in a.iter().zip(b) {
        let (x, y) = (*x as f64, *y as f64);
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    if na == 0.0 || nb == 0.0 {
        return 1.0;
    }
    1.0 - dot / (na.sqrt() * nb.sqrt())
}

/// How much two `[x, y, w, h]` boxes overlap: intersection over union.
pub(super) fn overlap(a: &[f32], b: &[f32]) -> f32 {
    let (ax2, ay2, bx2, by2) = (a[0] + a[2], a[1] + a[3], b[0] + b[2], b[1] + b[3]);
    let iw = (ax2.min(bx2) - a[0].max(b[0])).max(0.0);
    let ih = (ay2.min(by2) - a[1].max(b[1])).max(0.0);
    let inter = iw * ih;
    let union = a[2] * a[3] + b[2] * b[3] - inter;
    if union <= 0.0 { 0.0 } else { inter / union }
}

/// Tags, a caption and document detection from a provider, in one call.
async fn describe(
    db: &PgPool,
    p: Arc<dyn homy_ai::AiProvider>,
    row: &Row,
    id: Uuid,
    img: &DynamicImage,
    caps: &[PhotoTask],
) -> Result<()> {
    let language = match row.created_by {
        Some(u) => crate::members::preferences(db, u).await?.language,
        None => None,
    };
    let language = if language.as_deref() == Some("fr") {
        "French"
    } else {
        "English"
    };
    let jpeg = {
        let small = if img.width().max(img.height()) > PROVIDER_SIZE {
            img.thumbnail(PROVIDER_SIZE, PROVIDER_SIZE)
        } else {
            img.clone()
        };
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85)
            .encode_image(&small.to_rgb8())
            .map_err(Error::internal)?;
        out
    };
    let mut properties = Map::new();
    let mut asks = Vec::new();
    if caps.contains(&PhotoTask::PhotoTags) {
        let labels: Vec<&str> = TAGS.iter().map(|t| t.0).collect();
        properties.insert(
            "tags".into(),
            json!({ "type": "array", "items": { "type": "string", "enum": labels } }),
        );
        asks.push("tags: up to five labels from the list for things and animals clearly visible");
    }
    if caps.contains(&PhotoTask::PhotoCaptions) {
        properties.insert("caption".into(), json!({ "type": "string" }));
        asks.push("caption: one short sentence that describes the photo");
    }
    if caps.contains(&PhotoTask::PhotoDocuments) {
        properties.insert(
            "document".into(),
            json!({ "type": "string", "enum": ["none", "document", "receipt", "screenshot"] }),
        );
        asks.push(
            "document: `document` for a photo of a paper or letter, `receipt` for a receipt or \
             an invoice, `screenshot` for a screenshot, else `none`",
        );
    }
    let required: Vec<&String> = properties.keys().collect();
    let schema = json!({
        "type": "object",
        "additionalProperties": false,
        "required": required,
        "properties": properties,
    });
    let req = ExtractRequest {
        system: format!(
            "You describe photos from a family's photo library so they can find them later. \
             Write in {language}. Never guess who people are."
        ),
        instructions: format!("Describe this photo. Give:\n- {}", asks.join("\n- ")),
        schema,
        attachments: vec![Attachment::new(jpeg, "image/jpeg")],
    };
    let out = p.extract(&req).await.map_err(ai::ai_error)?;
    ai::record(db, row.household_id, None, UsageKind::Photos, 1, out.usage).await?;
    let v = out.value;
    if caps.contains(&PhotoTask::PhotoTags) {
        let tags: Vec<(&str, f32)> = v["tags"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| t.as_str())
            .filter_map(|t| TAGS.iter().find(|x| x.0 == t).map(|x| (x.0, 1.0)))
            .take(5)
            .collect();
        set_tags(db, id, &tags, "provider").await?;
    }
    if caps.contains(&PhotoTask::PhotoCaptions) {
        let caption = v["caption"]
            .as_str()
            .map(|c| c.trim().chars().take(300).collect::<String>())
            .filter(|c| !c.is_empty());
        sqlx::query("UPDATE photos SET caption = $2 WHERE id = $1")
            .bind(id)
            .bind(caption)
            .execute(db)
            .await?;
    }
    if caps.contains(&PhotoTask::PhotoDocuments) {
        let kind = match v["document"].as_str() {
            Some(k @ ("document" | "receipt" | "screenshot")) => Some(k),
            _ => None,
        };
        set_document(db, id, kind).await?;
    }
    Ok(())
}

/// How far analysis of a household's library has come.
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct AnalysisStatus {
    /// Photo tasks turned on that look at each photo.
    pub on: Vec<PhotoTask>,
    /// Photos in the library, including those still being processed.
    pub total: i64,
    /// Photos analysed with the current choices.
    pub analysed: i64,
    /// Faces found.
    pub faces: i64,
    /// People recognised.
    pub people: i64,
}

pub async fn status(db: &PgPool, d: &AiDefaults, m: &Models, v: &Viewer) -> Result<AnalysisStatus> {
    let plan = Plan::of(db, v.household_id, d, m).await?;
    let on: Vec<PhotoTask> = plan
        .choices
        .iter()
        .filter(|(cap, c)| signature(*cap, c).is_some())
        .map(|(c, _)| *c)
        .collect();
    let (total, analysed): (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE analysis @> $2)
         FROM photos WHERE household_id = $1 AND status <> 'failed'",
    )
    .bind(v.household_id)
    .bind(Value::Object(plan.signatures()))
    .fetch_one(db)
    .await?;
    let (faces, people): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM photo_faces WHERE household_id = $1 AND box IS NOT NULL),
                (SELECT count(*) FROM people WHERE household_id = $1)",
    )
    .bind(v.household_id)
    .fetch_one(db)
    .await?;
    Ok(AnalysisStatus {
        on,
        total,
        analysed,
        faces,
        people,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cosine_distance_of_same_and_opposite() {
        assert!(cosine_distance(&[1.0, 2.0], &[2.0, 4.0]).abs() < 1e-9);
        assert!((cosine_distance(&[1.0, 0.0], &[-1.0, 0.0]) - 2.0).abs() < 1e-9);
        assert_eq!(cosine_distance(&[0.0, 0.0], &[1.0, 0.0]), 1.0);
    }

    #[test]
    fn faces_match_the_known_one_they_overlap_most() {
        let found = |x: f32| Found {
            bbox: vec![x, 0.1, 0.2, 0.2],
            score: 1.0,
            embedding: vec![1.0],
        };
        let known = |x: f32| Known {
            id: Uuid::new_v4(),
            person_id: None,
            bbox: vec![x, 0.1, 0.2, 0.2],
            hidden: false,
            unassigned: false,
            named: false,
        };
        // Two faces side by side, found in another order, and one nobody found before.
        assert_eq!(
            same_faces(
                &[found(0.32), found(0.21), found(0.7)],
                &[known(0.2), known(0.3)]
            ),
            [Some(1), Some(0), None]
        );
        // One known face is one found face at most.
        assert_eq!(
            same_faces(&[found(0.22), found(0.2)], &[known(0.2)]),
            [None, Some(0)]
        );
    }

    #[test]
    fn overlap_of_boxes() {
        let a = [0.1, 0.1, 0.2, 0.2];
        assert!((overlap(&a, &a) - 1.0).abs() < 1e-6);
        assert_eq!(overlap(&a, &[0.5, 0.5, 0.1, 0.1]), 0.0);
        let half = overlap(&a, &[0.2, 0.1, 0.2, 0.2]);
        assert!((half - 1.0 / 3.0).abs() < 1e-6);
    }
}
