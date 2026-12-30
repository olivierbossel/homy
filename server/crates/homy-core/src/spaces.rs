//! Spaces: every item lives in exactly one.
//!
//! A household has one Family space (every member), one personal space per member, and shared
//! spaces of chosen members (`space_members`, with an `edit` or `read` role). Items carry a
//! `space_id`. A member sees Family, their personal space, the shared spaces they belong to, and
//! (owner and admins) the personal spaces of child members. Everything else answers as if it did
//! not exist.

use crate::auth::AuthContext;
use crate::palette::check_space_icon;
use crate::{Error, Result};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

/// The spaces a member reaches, loaded once per request.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Access {
    pub family: Uuid,
    pub personal: Uuid,
    /// Every space the member sees.
    pub visible: Vec<Uuid>,
    /// The spaces the member may add to and change items in.
    pub editable: Vec<Uuid>,
    /// The visible spaces the member selected: what every app shows. Items in the others still
    /// open by id. Empty stands for the default, their own space and Family.
    pub selected: Vec<Uuid>,
}

impl Access {
    /// The spaces lists show: the selected ones, or the member's own and Family.
    pub fn shown(&self) -> Vec<Uuid> {
        if self.selected.is_empty() {
            vec![self.personal, self.family]
        } else {
            self.selected.clone()
        }
    }

    /// How many visible spaces lists leave out.
    pub fn unselected(&self) -> usize {
        let shown = self.shown();
        self.visible.iter().filter(|s| !shown.contains(s)).count()
    }
}

/// Load what a member reaches. `supervised` are the children whose personal spaces they see.
pub async fn access(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
    supervised: &[Uuid],
) -> Result<Access> {
    let rows: Vec<(Uuid, String, Option<Uuid>, Option<String>)> = sqlx::query_as(
        "SELECT s.id, s.kind, s.owner_user_id, m.role
         FROM spaces s
         LEFT JOIN space_members m ON m.space_id = s.id AND m.user_id = $2
         WHERE s.household_id = $1 AND s.archived_at IS NULL
           AND (s.kind = 'family'
                OR (s.kind = 'personal' AND (s.owner_user_id = $2 OR s.owner_user_id = ANY($3)))
                OR m.user_id IS NOT NULL)",
    )
    .bind(household_id)
    .bind(user_id)
    .bind(supervised)
    .fetch_all(db)
    .await?;
    let mut a = Access::default();
    for (id, kind, owner, role) in rows {
        a.visible.push(id);
        match kind.as_str() {
            "family" => a.family = id,
            "personal" if owner == Some(user_id) => a.personal = id,
            _ => {}
        }
        if kind != "shared" || role.as_deref() == Some("edit") {
            a.editable.push(id);
        }
    }
    if a.family.is_nil() || a.personal.is_nil() {
        return Err(Error::internal(format!(
            "member {user_id} has no Family or personal space"
        )));
    }
    let selected: Option<Vec<Uuid>> = sqlx::query_scalar(
        "SELECT selected FROM space_views WHERE household_id = $1 AND user_id = $2",
    )
    .bind(household_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    a.selected = selected.unwrap_or_default();
    a.selected.retain(|s| a.visible.contains(s));
    Ok(a)
}

/// Whose items a request may see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Viewer {
    pub household_id: Uuid,
    /// The member, or `None` for the system (jobs), which sees everything.
    pub user_id: Option<Uuid>,
    /// `None` for the system.
    access: Option<Access>,
}

impl Viewer {
    pub fn of(ctx: &AuthContext) -> Self {
        Viewer {
            household_id: ctx.household_id,
            user_id: Some(ctx.user_id),
            access: Some(ctx.spaces.clone()),
        }
    }

    /// A member acting outside a request (a chat, a job). Someone who is no longer a member is
    /// seen as the system.
    pub async fn member(db: &PgPool, household_id: Uuid, user_id: Option<Uuid>) -> Result<Self> {
        let Some(user_id) = user_id else {
            return Ok(Viewer::system(household_id));
        };
        match crate::members::context(db, household_id, user_id).await {
            Ok(ctx) => Ok(Viewer::of(&ctx)),
            Err(Error::NotFound(_)) => Ok(Viewer::system(household_id)),
            Err(e) => Err(e),
        }
    }

    /// Background work for the household: sees every space.
    pub fn system(household_id: Uuid) -> Self {
        Viewer {
            household_id,
            user_id: None,
            access: None,
        }
    }

    /// SQL that is true when `col` (a `space_id` column) is visible; binds one parameter, `$n`,
    /// with [`Viewer::bind`].
    pub fn sql(col: &str, n: usize) -> String {
        format!("(${n}::uuid[] IS NULL OR {col} = ANY(${n}::uuid[]))")
    }

    /// The value for the parameter of [`Viewer::sql`]: `None` sees everything. Use it to open,
    /// change and count items; lists use [`Viewer::bind_list`].
    pub fn bind(&self) -> Option<Vec<Uuid>> {
        self.access.as_ref().map(|a| a.visible.clone())
    }

    /// [`Viewer::bind`] for lists: the spaces the member selected.
    pub fn bind_list(&self) -> Option<Vec<Uuid>> {
        self.access.as_ref().map(Access::shown)
    }

    /// Whether lists show `space`: the member selected it (the system sees everything).
    pub fn shows(&self, space: Uuid) -> bool {
        self.access
            .as_ref()
            .is_none_or(|a| a.shown().contains(&space))
    }

    /// How many spaces the member sees but didn't select.
    pub fn unselected(&self) -> usize {
        self.access.as_ref().map_or(0, Access::unselected)
    }

    pub fn can_see(&self, space: Uuid) -> bool {
        self.access
            .as_ref()
            .is_none_or(|a| a.visible.contains(&space))
    }

    pub fn can_edit(&self, space: Uuid) -> bool {
        self.access
            .as_ref()
            .is_none_or(|a| a.editable.contains(&space))
    }

    /// Whether `space` is the Family space (always false for the system, which doesn't know).
    pub fn is_family(&self, space: Uuid) -> bool {
        self.access.as_ref().is_some_and(|a| a.family == space)
    }

    /// How the assistant names a space: `family`, `mine`, or `shared` (someone else's or a
    /// shared space).
    pub fn word(&self, space: Uuid) -> &'static str {
        match &self.access {
            Some(a) if a.family == space => "family",
            Some(a) if a.personal == space => "mine",
            _ => "shared",
        }
    }

    /// A space id as the member names it: `family`, `mine`, or the id.
    pub fn space_of(&self, space: Uuid) -> Space {
        match &self.access {
            Some(a) if a.family == space => Space::Family,
            Some(a) if a.personal == space => Space::Mine,
            _ => Space::Id(space),
        }
    }

    /// The member's personal space (`None` for the system).
    pub fn personal(&self) -> Option<Uuid> {
        self.access.as_ref().map(|a| a.personal)
    }

    /// The Family space; the system looks it up.
    pub async fn family(&self, db: &PgPool) -> Result<Uuid> {
        match &self.access {
            Some(a) => Ok(a.family),
            None => family_of(db, self.household_id).await,
        }
    }

    /// What a list shows for `filter`: All is every selected space, Mine the member's own space,
    /// Family the shared space, `Id` one space.
    pub fn scope(&self, filter: Option<SpaceFilter>) -> Scope {
        let spaces = match (filter.unwrap_or_default(), &self.access) {
            (SpaceFilter::All, a) => a.as_ref().map(Access::shown),
            (SpaceFilter::Mine, Some(a)) => Some(vec![a.personal]),
            (SpaceFilter::Mine, None) => None,
            (SpaceFilter::Family, Some(a)) => Some(vec![a.family]),
            (SpaceFilter::Family, None) => None,
            (SpaceFilter::Id(id), a) => Some(
                a.as_ref()
                    .is_none_or(|a| a.visible.contains(&id))
                    .then_some(id)
                    .into_iter()
                    .collect(),
            ),
        };
        Scope {
            family: true,
            owners: spaces,
        }
    }

    /// The space a new item goes to. `Mine` is the member's personal space; another space must
    /// be one the member can edit (403 when they only read it, 404 when they don't see it).
    pub async fn resolve(&self, db: &PgPool, space: Space) -> Result<Uuid> {
        let id = self.resolve_id(db, space).await?;
        homy_logs::set(|d| d.space_id = Some(id));
        Ok(id)
    }

    async fn resolve_id(&self, db: &PgPool, space: Space) -> Result<Uuid> {
        match space {
            Space::Family => self.family(db).await,
            Space::Mine => self
                .personal()
                .ok_or_else(|| Error::validation("the system has no personal space")),
            Space::Id(id) => {
                let found: Option<Uuid> = sqlx::query_scalar(
                    "SELECT id FROM spaces WHERE id = $1 AND household_id = $2 AND archived_at IS NULL",
                )
                .bind(id)
                .bind(self.household_id)
                .fetch_optional(db)
                .await?;
                if found.is_none() || !self.can_see(id) {
                    return Err(Error::not_found("space"));
                }
                if !self.can_edit(id) {
                    return Err(Error::Forbidden("you can only read this space".into()));
                }
                Ok(id)
            }
        }
    }

    /// Check the member may change items in `space` (403 for a read-only member).
    pub fn require_edit(&self, space: Uuid) -> Result<()> {
        homy_logs::set(|d| d.space_id = Some(space));
        if self.can_edit(space) {
            Ok(())
        } else {
            Err(Error::Forbidden("you can only read this space".into()))
        }
    }
}

/// A space's kind (`family`, `personal`, `shared`) and, for a personal space, whose it is.
pub async fn kind_of(db: &PgPool, space: Uuid) -> Result<(String, Option<Uuid>)> {
    sqlx::query_as("SELECT kind, owner_user_id FROM spaces WHERE id = $1")
        .bind(space)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("space"))
}

/// Whose quota a file in `space` uploaded by `uploader` counts against: the Family's (`None`)
/// for Family, the owner's for a personal space, the uploader's for a shared space.
pub async fn quota_bucket(
    db: &PgPool,
    space: Uuid,
    uploader: Option<Uuid>,
) -> Result<Option<Uuid>> {
    let (kind, owner) = kind_of(db, space).await?;
    Ok(match kind.as_str() {
        "family" => None,
        "personal" => owner,
        _ => uploader.or(owner),
    })
}

pub async fn family_of(db: &PgPool, household_id: Uuid) -> Result<Uuid> {
    sqlx::query_scalar("SELECT id FROM spaces WHERE household_id = $1 AND kind = 'family'")
        .bind(household_id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("household"))
}

pub async fn personal_of(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<Uuid> {
    sqlx::query_scalar(
        "SELECT id FROM spaces WHERE household_id = $1 AND kind = 'personal' AND owner_user_id = $2",
    )
    .bind(household_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("member"))
}

/// The rows a list shows: which spaces (`None` = all). `family` is kept so call sites bind two
/// parameters, as they always did; it is always true.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    pub family: bool,
    pub owners: Option<Vec<Uuid>>,
}

impl Scope {
    /// SQL true for rows of `col` (a `space_id`) in scope; binds `$n` ([`Scope::family`]) and
    /// `$n+1` ([`Scope::owners`]).
    pub fn sql(col: &str, n: usize) -> String {
        let m = n + 1;
        format!("(${n}::bool AND (${m}::uuid[] IS NULL OR {col} = ANY(${m}::uuid[])))")
    }
}

/// Where an item goes: the member's personal space, the Family space, or a space by id. Written
/// `"mine"`, `"family"` or the space's id.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Space {
    /// Only the member (and, for a child, the owner and admins).
    Mine,
    /// Everyone in the household.
    #[default]
    Family,
    /// A space by id: a shared space, or a personal or Family space named by id.
    Id(Uuid),
}

impl Space {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "mine" => Some(Space::Mine),
            "family" => Some(Space::Family),
            other => Uuid::parse_str(other).ok().map(Space::Id),
        }
    }
}

impl Serialize for Space {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        match self {
            Space::Mine => s.serialize_str("mine"),
            Space::Family => s.serialize_str("family"),
            Space::Id(id) => s.serialize_str(&id.to_string()),
        }
    }
}

impl<'de> Deserialize<'de> for Space {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Space::parse(&s).ok_or_else(|| {
            serde::de::Error::custom("space must be \"mine\", \"family\" or a space id")
        })
    }
}

impl utoipa::PartialSchema for Space {
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        utoipa::openapi::ObjectBuilder::new()
            .schema_type(utoipa::openapi::schema::Type::String)
            .description(Some("`mine`, `family`, or a space id"))
            .into()
    }
}
impl ToSchema for Space {}

/// Filter of list endpoints: everything visible, my own space, the Family space, or one space.
/// Written `"all"`, `"mine"`, `"family"` or the space's id.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SpaceFilter {
    #[default]
    All,
    Mine,
    Family,
    Id(Uuid),
}

impl<'de> Deserialize<'de> for SpaceFilter {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Ok(match s.as_str() {
            "all" => SpaceFilter::All,
            "mine" => SpaceFilter::Mine,
            "family" => SpaceFilter::Family,
            other => SpaceFilter::Id(Uuid::parse_str(other).map_err(|_| {
                serde::de::Error::custom("space must be all, mine, family or a space id")
            })?),
        })
    }
}

impl Serialize for SpaceFilter {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        match self {
            SpaceFilter::All => s.serialize_str("all"),
            SpaceFilter::Mine => s.serialize_str("mine"),
            SpaceFilter::Family => s.serialize_str("family"),
            SpaceFilter::Id(id) => s.serialize_str(&id.to_string()),
        }
    }
}

impl utoipa::PartialSchema for SpaceFilter {
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        utoipa::openapi::ObjectBuilder::new()
            .schema_type(utoipa::openapi::schema::Type::String)
            .description(Some("`all`, `mine`, `family`, or a space id"))
            .into()
    }
}
impl ToSchema for SpaceFilter {}

/// The space the member chose for new items in their preferences, if they did.
async fn chosen_space(db: &PgPool, user_id: Uuid) -> Result<Option<Space>> {
    let p = crate::members::preferences(db, user_id).await?;
    Ok(match p.default_space.as_deref() {
        Some("mine") => Some(Space::Mine),
        Some("family") => Some(Space::Family),
        _ => None,
    })
}

/// Where a member's new items go when they name no space: their own space, unless they chose
/// Family in their preferences. Sharing is always a choice. An item nobody added (a job, mail
/// from an unknown sender) has no "mine" and goes to Family.
pub async fn default_space(db: &PgPool, user_id: Option<Uuid>) -> Result<Space> {
    match user_id {
        Some(user) => Ok(chosen_space(db, user).await?.unwrap_or(Space::Mine)),
        None => Ok(Space::Family),
    }
}

/// Where an item `viewer` puts in `space` goes: `(space, waiting for)`. A member whose uploads
/// need approval keeps an item meant for another space in their own space until a guardian
/// shares it; the second value is then the space it waits for.
pub async fn place(db: &PgPool, viewer: &Viewer, space: Space) -> Result<(Uuid, Option<Uuid>)> {
    let target = viewer.resolve(db, space).await?;
    let (Some(actor), Some(personal)) = (viewer.user_id, viewer.personal()) else {
        return Ok((target, None));
    };
    if target == personal || !needs_approval(db, viewer.household_id, actor).await? {
        return Ok((target, None));
    }
    Ok((personal, Some(target)))
}

/// [`place`] for an actor known only by id (a chat, a job); `None` is the system.
pub async fn place_as(
    db: &PgPool,
    household_id: Uuid,
    actor: Option<Uuid>,
    space: Space,
) -> Result<(Uuid, Option<Uuid>)> {
    let v = Viewer::member(db, household_id, actor).await?;
    place(db, &v, space).await
}

pub(crate) async fn needs_approval(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<bool> {
    let wait: Option<bool> = sqlx::query_scalar(
        "SELECT uploads_need_approval FROM household_members WHERE household_id = $1 AND user_id = $2",
    )
    .bind(household_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    Ok(wait == Some(true))
}

/// Mark an uploaded document or photo as waiting for a guardian to share it to `space` (or not).
pub(crate) async fn set_awaiting(
    db: &PgPool,
    table: &str,
    id: Uuid,
    space: Option<Uuid>,
) -> Result<()> {
    debug_assert!(matches!(table, "documents" | "photos"));
    sqlx::query(&format!(
        "UPDATE {table} SET family_requested_at = CASE WHEN $2::uuid IS NOT NULL THEN now() END,
                            requested_space_id = $2
         WHERE id = $1"
    ))
    .bind(id)
    .bind(space)
    .execute(db)
    .await?;
    Ok(())
}

fn not_found(table: &str) -> Error {
    Error::not_found(match table {
        "documents" => "document",
        "folders" => "folder",
        "events" => "event",
        "shopping_lists" | "todo_lists" => "list",
        "inbox_items" => "inbox item",
        "photos" => "photo",
        "albums" => "album",
        "accounts" => "account",
        "calendars" => "calendar",
        "address_books" => "address book",
        "contacts" => "contact",
        "invoices" => "invoice",
        "subscriptions" => "subscription",
        "money_goals" => "goal",
        _ => "item",
    })
}

/// The `space_id` of a row, if the row exists in this household and the viewer can see it.
/// `table` is a constant from the caller, never user input.
pub(crate) async fn visible_space(
    db: &PgPool,
    viewer: &Viewer,
    table: &str,
    id: Uuid,
) -> Result<Uuid> {
    let row: Option<Uuid> = sqlx::query_scalar(&format!(
        "SELECT space_id FROM {table} WHERE id = $1 AND household_id = $2"
    ))
    .bind(id)
    .bind(viewer.household_id)
    .fetch_optional(db)
    .await?;
    match row {
        Some(space) if viewer.can_see(space) => Ok(space),
        _ => Err(not_found(table)),
    }
}

/// Like [`visible_space`], and the viewer must be able to change items there.
pub(crate) async fn editable_space(
    db: &PgPool,
    viewer: &Viewer,
    table: &str,
    id: Uuid,
) -> Result<Uuid> {
    let space = visible_space(db, viewer, table, id).await?;
    viewer.require_edit(space)?;
    Ok(space)
}

/// Tables whose rows follow another row's space: (child table, parent column).
fn followers(table: &str) -> &'static [(&'static str, &'static str)] {
    match table {
        "calendars" => &[("events", "calendar_id")],
        "address_books" => &[("contacts", "address_book_id")],
        _ => &[],
    }
}

/// Move an item (and the files behind it, and the rows that follow it) to another space. The
/// viewer must see it, and must have created it or be able to edit its current space; the target
/// must be a space they can edit. A supervisor filing a child's item as "Mine" keeps it the
/// child's. A member who needs approval asks for it instead of sharing documents and photos.
pub(crate) async fn move_item(
    db: &PgPool,
    viewer: &Viewer,
    table: &str,
    id: Uuid,
    space: Space,
) -> Result<Uuid> {
    let current = visible_space(db, viewer, table, id).await?;
    if !viewer.can_edit(current) {
        let creator: Option<Uuid> =
            sqlx::query_scalar(&format!("SELECT created_by FROM {table} WHERE id = $1"))
                .bind(id)
                .fetch_one(db)
                .await
                .unwrap_or(None);
        if creator.is_none() || creator != viewer.user_id {
            return Err(Error::Forbidden("you can only read this space".into()));
        }
    }
    let mut target = match space {
        // A guardian keeps a child's private item in the child's space.
        Space::Mine if is_personal(db, current).await? => current,
        other => viewer.resolve(db, other).await?,
    };
    if matches!(table, "documents" | "photos") {
        let wait = match (viewer.user_id, viewer.personal()) {
            (Some(actor), Some(personal)) if current == personal && target != personal => {
                needs_approval(db, viewer.household_id, actor).await?
            }
            _ => false,
        };
        set_awaiting(db, table, id, wait.then_some(target)).await?;
        if wait {
            target = current;
        }
    }
    set_space(db, viewer.household_id, table, id, target).await?;
    Ok(target)
}

async fn is_personal(db: &PgPool, space: Uuid) -> Result<bool> {
    let kind: Option<String> = sqlx::query_scalar("SELECT kind FROM spaces WHERE id = $1")
        .bind(space)
        .fetch_optional(db)
        .await?;
    Ok(kind.as_deref() == Some("personal"))
}

/// Put a row, its files and the rows that follow it in `space`, and move its files on a
/// connected storage into the space's folder. No checks: callers check.
pub(crate) async fn set_space(
    db: &PgPool,
    household_id: Uuid,
    table: &str,
    id: Uuid,
    space: Uuid,
) -> Result<()> {
    sqlx::query(&format!(
        "UPDATE {table} SET space_id = $3 WHERE id = $1 AND household_id = $2"
    ))
    .bind(id)
    .bind(household_id)
    .bind(space)
    .execute(db)
    .await?;
    for (child, col) in followers(table) {
        sqlx::query(&format!(
            "UPDATE {child} SET space_id = $3 WHERE {col} = $1 AND household_id = $2"
        ))
        .bind(id)
        .bind(household_id)
        .bind(space)
        .execute(db)
        .await?;
    }
    if table == "photos" {
        sqlx::query(
            "UPDATE files f SET space_id = $3 FROM photos p
             WHERE p.id = $1 AND p.household_id = $2 AND f.id IN (p.file_id, p.thumb_file_id, p.preview_file_id, p.motion_file_id, p.video_file_id)",
        )
        .bind(id)
        .bind(household_id)
        .bind(space)
        .execute(db)
        .await?;
    }
    if matches!(table, "documents" | "inbox_items") {
        sqlx::query(&format!(
            "UPDATE files f SET space_id = $3 FROM {table} t
             WHERE t.id = $1 AND t.household_id = $2 AND f.id = t.file_id"
        ))
        .bind(id)
        .bind(household_id)
        .bind(space)
        .execute(db)
        .await?;
    }
    if table == "todo_lists" {
        sqlx::query(
            "UPDATE files f SET space_id = $3 FROM todo_attachments a JOIN todo_tasks t ON t.id = a.task_id
             WHERE t.list_id = $1 AND t.household_id = $2 AND f.id = a.file_id",
        )
        .bind(id)
        .bind(household_id)
        .bind(space)
        .execute(db)
        .await?;
    }
    crate::storage::place::relayout_item(db, household_id, table, id).await?;
    Ok(())
}

// ---------- Managing spaces ----------

/// A space as members see it.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SpaceInfo {
    pub id: Uuid,
    /// `family`, `personal` or `shared`.
    pub kind: String,
    /// Shared spaces only.
    pub name: Option<String>,
    /// Its icon, the same for everyone: `users`, `heart`, `home`… Apps show it on items that aren't in
    /// the member's own space.
    pub icon: String,
    /// Personal spaces: whose.
    pub owner_user_id: Option<Uuid>,
    /// Shared spaces: who is in it.
    pub members: Vec<SpaceMember>,
    /// `edit` or `read`: what the caller may do in it.
    pub role: String,
    /// Items in it, all apps together.
    pub items: i64,
    /// Its folder in Files paths, on connected storages and on a mounted drive: `shared`, `Ana`
    /// or `spaces/Grandparents`. The app shows the space's name instead.
    pub folder: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SpaceMember {
    pub user_id: Uuid,
    pub name: String,
    pub role: String,
}

/// Every item table, for counting and emptying spaces.
pub const ITEM_TABLES: &[&str] = &[
    "documents",
    "folders",
    "events",
    "calendars",
    "shopping_lists",
    "todo_lists",
    "inbox_items",
    "photos",
    "albums",
    "accounts",
    "money_goals",
    "address_books",
    "contacts",
    "invoices",
    "subscriptions",
    "storage_imports",
    "ext_records",
];

async fn item_count(db: &PgPool, space: Uuid) -> Result<i64> {
    let sql = ITEM_TABLES
        .iter()
        .map(|t| format!("(SELECT count(*) FROM {t} WHERE space_id = $1)"))
        .collect::<Vec<_>>()
        .join(" + ");
    Ok(sqlx::query_scalar(&format!("SELECT {sql}"))
        .bind(space)
        .fetch_one(db)
        .await?)
}

/// The spaces the viewer sees.
pub async fn list(db: &PgPool, viewer: &Viewer) -> Result<Vec<SpaceInfo>> {
    type Row = (Uuid, String, Option<String>, String, Option<Uuid>);
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "SELECT id, kind, name, icon, owner_user_id FROM spaces
         WHERE household_id = $1 AND archived_at IS NULL AND {}
         ORDER BY CASE kind WHEN 'family' THEN 0 WHEN 'personal' THEN 1 ELSE 2 END,
                  lower(name), created_at",
        Viewer::sql("id", 2)
    ))
    .bind(viewer.household_id)
    .bind(viewer.bind())
    .fetch_all(db)
    .await?;
    let folders = crate::files_view::space_folders(db, viewer).await?;
    let mut out = Vec::with_capacity(rows.len());
    for (id, kind, name, icon, owner_user_id) in rows {
        let members: Vec<(Uuid, String, String)> = sqlx::query_as(
            "SELECT m.user_id, u.name, m.role FROM space_members m JOIN users u ON u.id = m.user_id
             WHERE m.space_id = $1 ORDER BY lower(u.name)",
        )
        .bind(id)
        .fetch_all(db)
        .await?;
        out.push(SpaceInfo {
            id,
            kind,
            name,
            icon,
            owner_user_id,
            members: members
                .into_iter()
                .map(|(user_id, name, role)| SpaceMember {
                    user_id,
                    name,
                    role,
                })
                .collect(),
            role: if viewer.can_edit(id) { "edit" } else { "read" }.into(),
            items: item_count(db, id).await?,
            folder: folders.get(&id).cloned().unwrap_or_default(),
        });
    }
    Ok(out)
}

pub async fn get(db: &PgPool, viewer: &Viewer, id: Uuid) -> Result<SpaceInfo> {
    list(db, viewer)
        .await?
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| Error::not_found("space"))
}

/// Household members, by id, for checking a member list.
async fn household_users(db: &PgPool, household_id: Uuid) -> Result<Vec<(Uuid, String)>> {
    Ok(sqlx::query_as(
        "SELECT m.user_id, u.name FROM household_members m JOIN users u ON u.id = m.user_id
         WHERE m.household_id = $1",
    )
    .bind(household_id)
    .fetch_all(db)
    .await?)
}

/// The space for exactly `members` (the caller always included): the personal space when alone,
/// Family when everyone, otherwise the active shared space of exactly those people, created on
/// first use and named from their first names.
pub async fn for_members(db: &PgPool, viewer: &Viewer, members: &[Uuid]) -> Result<SpaceInfo> {
    let me = viewer
        .user_id
        .ok_or_else(|| Error::validation("only members share"))?;
    let all = household_users(db, viewer.household_id).await?;
    let mut set: Vec<Uuid> = members.to_vec();
    set.push(me);
    set.sort();
    set.dedup();
    if let Some(stranger) = set.iter().find(|u| !all.iter().any(|(id, _)| id == *u)) {
        return Err(Error::validation(format!("{stranger} is not a member")));
    }
    let id = if set.len() == 1 {
        viewer.personal().unwrap_or_default()
    } else if set.len() == all.len() {
        viewer.family(db).await?
    } else {
        let found: Option<Uuid> = sqlx::query_scalar(
            "SELECT s.id FROM spaces s
             WHERE s.household_id = $1 AND s.kind = 'shared'
               AND (SELECT array_agg(user_id ORDER BY user_id) FROM space_members WHERE space_id = s.id) = $2
             ORDER BY s.created_at LIMIT 1",
        )
        .bind(viewer.household_id)
        .bind(&set)
        .fetch_optional(db)
        .await?;
        match found {
            Some(id) => id,
            None => {
                let mut names: Vec<String> = set
                    .iter()
                    .filter_map(|u| all.iter().find(|(id, _)| id == u))
                    .map(|(_, n)| n.split_whitespace().next().unwrap_or(n).to_string())
                    .collect();
                names.sort();
                let name = join_names(&names);
                let mut tx = db.begin().await?;
                let id: Uuid = sqlx::query_scalar(
                    "INSERT INTO spaces (household_id, kind, name, created_by)
                     VALUES ($1, 'shared', $2, $3) RETURNING id",
                )
                .bind(viewer.household_id)
                .bind(&name)
                .bind(me)
                .fetch_one(&mut *tx)
                .await?;
                sqlx::query(
                    "INSERT INTO space_members (space_id, user_id, role, added_by)
                     SELECT $1, unnest($2::uuid[]), 'edit', $3",
                )
                .bind(id)
                .bind(&set)
                .bind(me)
                .execute(&mut *tx)
                .await?;
                select_new(&mut tx, viewer, id).await?;
                tx.commit().await?;
                id
            }
        }
    };
    let mut v = viewer.clone();
    if let Some(a) = v.access.as_mut()
        && !a.visible.contains(&id)
    {
        a.visible.push(id);
        a.editable.push(id);
    }
    get(db, &v, id).await
}

fn join_names(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} & {last}", rest.join(", ")),
    }
}

/// A shared space the viewer is in, for managing it.
async fn shared(db: &PgPool, viewer: &Viewer, id: Uuid) -> Result<()> {
    let kind: Option<String> = sqlx::query_scalar(
        "SELECT kind FROM spaces WHERE id = $1 AND household_id = $2 AND archived_at IS NULL",
    )
    .bind(id)
    .bind(viewer.household_id)
    .fetch_optional(db)
    .await?;
    match kind.as_deref() {
        Some("shared") if viewer.can_see(id) => Ok(()),
        Some(_) if viewer.can_see(id) => Err(Error::validation(
            "only shared spaces have members and a name",
        )),
        _ => Err(Error::not_found("space")),
    }
}

/// What changes in a space; what is left out stays.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct SpaceChanges {
    /// Shared spaces only.
    pub name: Option<String>,
    /// `users`, `group`, `lock`, `home`, `heart`, `gift`, `baby`, `plane`, `briefcase`, `paw`,
    /// `book` or `star`.
    pub icon: Option<String>,
}

/// Rename a shared space, or change a space's icon. Everyone sees the same one, so it
/// is chosen by the editors of a shared space, the member for their own space, and a `manager`
/// (the owner or an admin) for the Family space.
pub async fn update(
    db: &PgPool,
    viewer: &Viewer,
    manager: bool,
    id: Uuid,
    changes: SpaceChanges,
) -> Result<SpaceInfo> {
    let name = match changes.name.as_deref() {
        Some(name) => {
            shared(db, viewer, id).await?;
            Some(check_name(name)?)
        }
        None => None,
    };
    let icon = changes.icon.as_deref().map(check_space_icon).transpose()?;
    if icon.is_some() {
        let space = get(db, viewer, id).await?;
        let allowed = match space.kind.as_str() {
            "family" => manager,
            "personal" => space.owner_user_id.is_some() && space.owner_user_id == viewer.user_id,
            _ => viewer.can_edit(id),
        };
        if !allowed {
            return Err(Error::Forbidden(
                "only those who manage a space choose its icon".into(),
            ));
        }
    }
    sqlx::query(
        "UPDATE spaces SET name = coalesce($3, name), icon = coalesce($4, icon)
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(viewer.household_id)
    .bind(name)
    .bind(icon)
    .execute(db)
    .await?;
    get(db, viewer, id).await
}

fn check_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(Error::validation("a name has 1 to 80 characters"));
    }
    Ok(name)
}

/// Add a member, or change their role (`edit` or `read`). Editors only.
pub async fn set_member(
    db: &PgPool,
    viewer: &Viewer,
    id: Uuid,
    user_id: Uuid,
    role: &str,
) -> Result<SpaceInfo> {
    shared(db, viewer, id).await?;
    viewer.require_edit(id)?;
    if !matches!(role, "edit" | "read") {
        return Err(Error::validation("role is edit or read"));
    }
    if !household_users(db, viewer.household_id)
        .await?
        .iter()
        .any(|(u, _)| *u == user_id)
    {
        return Err(Error::validation("not a member of this household"));
    }
    let new: bool = sqlx::query_scalar(
        "INSERT INTO space_members (space_id, user_id, role, added_by) VALUES ($1, $2, $3, $4)
         ON CONFLICT (space_id, user_id) DO UPDATE SET role = EXCLUDED.role
         RETURNING xmax = 0",
    )
    .bind(id)
    .bind(user_id)
    .bind(role)
    .bind(viewer.user_id)
    .fetch_one(db)
    .await?;
    if let (true, Some(by)) = (new, viewer.user_id) {
        crate::inbox::notices::added(db, viewer.household_id, by, id, user_id).await;
    }
    get(db, viewer, id).await
}

/// Take a member out of a shared space: editors remove anyone, anyone may leave. The last member
/// leaving an empty space deletes it; a space with items keeps at least one member.
pub async fn remove_member(db: &PgPool, viewer: &Viewer, id: Uuid, user_id: Uuid) -> Result<()> {
    shared(db, viewer, id).await?;
    if viewer.user_id != Some(user_id) {
        viewer.require_edit(id)?;
    }
    let left: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM space_members WHERE space_id = $1 AND user_id <> $2",
    )
    .bind(id)
    .bind(user_id)
    .fetch_one(db)
    .await?;
    if left == 0 {
        if item_count(db, id).await? > 0 {
            return Err(Error::Conflict(
                "move or delete what is in this space before leaving it".into(),
            ));
        }
        sqlx::query("DELETE FROM spaces WHERE id = $1")
            .bind(id)
            .execute(db)
            .await?;
        return Ok(());
    }
    sqlx::query("DELETE FROM space_members WHERE space_id = $1 AND user_id = $2")
        .bind(id)
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Delete an empty shared space. Editors only.
pub async fn delete(db: &PgPool, viewer: &Viewer, id: Uuid) -> Result<()> {
    shared(db, viewer, id).await?;
    viewer.require_edit(id)?;
    if item_count(db, id).await? > 0 {
        return Err(Error::Conflict(
            "move or delete what is in this space first".into(),
        ));
    }
    sqlx::query("DELETE FROM spaces WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// A member leaves: their personal space is kept, archived, and they leave every shared space.
pub async fn archive_member(
    tx: &mut sqlx::PgConnection,
    household_id: Uuid,
    user_id: Uuid,
) -> Result<()> {
    sqlx::query(
        "UPDATE spaces SET archived_at = now()
         WHERE household_id = $1 AND kind = 'personal' AND owner_user_id = $2",
    )
    .bind(household_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "DELETE FROM space_members m USING spaces s
         WHERE m.space_id = s.id AND s.household_id = $1 AND m.user_id = $2",
    )
    .bind(household_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

// ---------- Sharing an item ----------

/// A kind of item that can be shared. `x` is its row in the SQL parts.
pub(crate) struct Shareable {
    /// As the API names it.
    pub kind: &'static str,
    pub table: &'static str,
    /// The app that must be on.
    pub app: Option<crate::apps::AppId>,
    /// SQL: its name.
    pub title: &'static str,
    /// SQL: whether the member's list of shared items shows it (not when it goes with another one).
    pub listed: Option<&'static str>,
    /// SQL: whether it can't move, whoever asks.
    pub locked: Option<&'static str>,
    /// It may wait for a guardian (`requested_space_id`).
    pub waits: bool,
    /// Each space has a default one (`is_default`).
    pub has_default: bool,
}

impl Shareable {
    pub const fn new(
        kind: &'static str,
        table: &'static str,
        app: Option<crate::apps::AppId>,
    ) -> Self {
        Shareable {
            kind,
            table,
            app,
            title: "x.name",
            listed: None,
            locked: None,
            waits: false,
            has_default: false,
        }
    }
}

/// What can be shared. A new kind is here, and the list of shared items has it by itself.
pub(crate) const SHAREABLE: &[Shareable] = {
    use crate::apps::AppId;
    const FILENAME: &str = "(SELECT f.filename FROM files f WHERE f.id = x.file_id)";
    &[
        Shareable {
            title: "x.title",
            waits: true,
            ..Shareable::new("document", "documents", Some(AppId::Documents))
        },
        Shareable::new("folder", "folders", Some(AppId::Documents)),
        Shareable {
            title: FILENAME,
            waits: true,
            ..Shareable::new("photo", "photos", Some(AppId::Photos))
        },
        Shareable::new("album", "albums", Some(AppId::Photos)),
        Shareable::new("shopping_list", "shopping_lists", Some(AppId::Shopping)),
        Shareable::new("todo_list", "todo_lists", Some(AppId::Todo)),
        Shareable {
            has_default: true,
            ..Shareable::new("calendar", "calendars", Some(AppId::Calendar))
        },
        Shareable {
            title: "x.title",
            // A changed occurrence goes with its series, and an event with the member's calendar.
            listed: Some(
                "x.parent_id IS NULL AND NOT EXISTS (SELECT 1 FROM calendars c
                   WHERE c.id = x.calendar_id AND c.created_by = x.created_by)",
            ),
            locked: Some(
                "EXISTS (SELECT 1 FROM calendars c
                   WHERE c.id = x.calendar_id AND (c.read_only OR c.source = 'ics'))",
            ),
            ..Shareable::new("event", "events", Some(AppId::Calendar))
        },
        Shareable {
            has_default: true,
            ..Shareable::new("address_book", "address_books", Some(AppId::Contacts))
        },
        Shareable {
            listed: Some(
                "NOT EXISTS (SELECT 1 FROM address_books b
                   WHERE b.id = x.address_book_id AND b.created_by = x.created_by)",
            ),
            locked: Some(
                "EXISTS (SELECT 1 FROM address_books b
                   WHERE b.id = x.address_book_id AND b.read_only)",
            ),
            ..Shareable::new("contact", "contacts", Some(AppId::Contacts))
        },
        Shareable::new("account", "accounts", Some(AppId::Money)),
        Shareable::new("goal", "money_goals", Some(AppId::Money)),
        Shareable {
            title: "x.payee",
            ..Shareable::new("invoice", "invoices", Some(AppId::Money))
        },
        Shareable::new("subscription", "subscriptions", Some(AppId::Money)),
        Shareable {
            title: FILENAME,
            // Once filed, what it became is the item.
            listed: Some("x.status IN ('processing', 'review', 'failed')"),
            ..Shareable::new("inbox_item", "inbox_items", None)
        },
    ]
};

/// Where an item of `current` goes when it is shared to `space`: the member must be able to change
/// both, and a guardian keeps a child's private item in the child's space.
async fn share_target(db: &PgPool, v: &Viewer, current: Uuid, space: Space) -> Result<Uuid> {
    v.require_edit(current)?;
    match space {
        Space::Mine if is_personal(db, current).await? => Ok(current),
        other => {
            let target = v.resolve(db, other).await?;
            v.require_edit(target)?;
            Ok(target)
        }
    }
}

/// Move the item `kind`/`id` to `space` for `v` ("Share…"), and tell those who see it from now on in
/// their Inbox; `manager` is an owner or admin (who manages the Family's calendars and address books).
pub async fn share(
    db: &PgPool,
    v: &Viewer,
    apps: crate::apps::AppSet,
    manager: bool,
    kind: &str,
    id: Uuid,
    space: Space,
) -> Result<Uuid> {
    let before: Option<Uuid> = match SHAREABLE.iter().find(|s| s.kind == kind) {
        Some(s) => {
            sqlx::query_scalar(&format!(
                "SELECT space_id FROM {} WHERE id = $1 AND household_id = $2",
                s.table
            ))
            .bind(id)
            .bind(v.household_id)
            .fetch_optional(db)
            .await?
        }
        None => None,
    };
    let now = share_quietly(db, v, apps, manager, kind, id, space).await?;
    if let (Some(by), Some(before)) = (v.user_id, before) {
        crate::inbox::notices::shared(db, v.household_id, by, &[], (kind, id), before, now).await;
    }
    Ok(now)
}

/// Calendars and address books keep their own rules (a manager for Family). An event or a contact
/// goes to the default calendar or book of the space.
async fn share_quietly(
    db: &PgPool,
    v: &Viewer,
    apps: crate::apps::AppSet,
    manager: bool,
    kind: &str,
    id: Uuid,
    space: Space,
) -> Result<Uuid> {
    let Some(Shareable { table, app, .. }) = SHAREABLE.iter().find(|s| s.kind == kind) else {
        return Err(Error::validation(format!("{kind} can't be shared")));
    };
    if let Some(app) = app {
        apps.require(*app)?;
    }
    match *table {
        "calendars" => {
            let c = crate::apps::calendar::calendars::update(
                db,
                v,
                manager,
                id,
                crate::apps::calendar::calendars::UpdateCalendar {
                    space: Some(space),
                    ..Default::default()
                },
            )
            .await?;
            Ok(c.space_id)
        }
        "address_books" => {
            let b = crate::apps::contacts::books::update(
                db,
                v,
                manager,
                id,
                crate::apps::contacts::books::UpdateAddressBook {
                    space: Some(space),
                    ..Default::default()
                },
            )
            .await?;
            Ok(b.space_id)
        }
        "events" => {
            // A changed occurrence goes with its series.
            let id = crate::apps::calendar::get(db, v, id)
                .await?
                .parent_id
                .unwrap_or(id);
            let current = crate::apps::calendar::get(db, v, id).await?.space_id;
            let target = share_target(db, v, current, space).await?;
            if target != current {
                let to =
                    crate::apps::calendar::calendars::ensure_default(db, v.household_id, target)
                        .await?;
                crate::apps::calendar::update(
                    db,
                    v,
                    id,
                    crate::apps::calendar::UpdateEvent {
                        calendar_id: Some(to),
                        ..Default::default()
                    },
                )
                .await?;
            }
            Ok(target)
        }
        "contacts" => {
            let current = visible_space(db, v, table, id).await?;
            let target = share_target(db, v, current, space).await?;
            if target != current {
                let to = crate::apps::contacts::books::ensure_default(db, v.household_id, target)
                    .await?;
                crate::apps::contacts::move_to(db, v, id, to).await?;
            }
            Ok(target)
        }
        t => move_item(db, v, t, id, space).await,
    }
}

// ---------- Spaces of members who left ----------

/// A personal space kept after its member left.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct FormerSpace {
    pub id: Uuid,
    /// The member it was, when their account still exists.
    pub user_id: Option<Uuid>,
    pub name: String,
    pub items: i64,
    pub archived_at: chrono::DateTime<chrono::Utc>,
}

fn require_owner(ctx: &AuthContext) -> Result<()> {
    ctx.require(crate::households::Role::Owner)
}

/// The spaces of members who left, for the household owner.
pub async fn former(db: &PgPool, ctx: &AuthContext) -> Result<Vec<FormerSpace>> {
    require_owner(ctx)?;
    type Row = (
        Uuid,
        Option<Uuid>,
        Option<String>,
        chrono::DateTime<chrono::Utc>,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT s.id, s.owner_user_id, u.name, s.archived_at FROM spaces s
             LEFT JOIN users u ON u.id = s.owner_user_id
             WHERE s.household_id = $1 AND s.kind = 'personal' AND s.archived_at IS NOT NULL
             ORDER BY s.archived_at DESC",
    )
    .bind(ctx.household_id)
    .fetch_all(db)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for (id, user_id, name, archived_at) in rows {
        out.push(FormerSpace {
            id,
            user_id,
            name: name.unwrap_or_else(|| "Former member".into()),
            items: item_count(db, id).await?,
            archived_at,
        });
    }
    Ok(out)
}

async fn former_space(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<()> {
    require_owner(ctx)?;
    let found: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM spaces WHERE id = $1 AND household_id = $2 AND kind = 'personal'
           AND archived_at IS NOT NULL",
    )
    .bind(id)
    .bind(ctx.household_id)
    .fetch_optional(db)
    .await?;
    found.map(|_| ()).ok_or_else(|| Error::not_found("space"))
}

/// Move everything a former member left to Family, then drop their space.
pub async fn adopt(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<()> {
    former_space(db, ctx, id).await?;
    let family = family_of(db, ctx.household_id).await?;
    let mut tx = db.begin().await?;
    // Family keeps its own default calendar and address book.
    for t in ["calendars", "address_books"] {
        sqlx::query(&format!(
            "UPDATE {t} SET is_default = false WHERE space_id = $1"
        ))
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    for t in ITEM_TABLES.iter().chain(&["files"]) {
        sqlx::query(&format!(
            "UPDATE {t} SET space_id = $2 WHERE household_id = $1 AND space_id = $3"
        ))
        .bind(ctx.household_id)
        .bind(family)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("DELETE FROM spaces WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    // Files on a connected storage move to the Family folder.
    let files: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM files WHERE household_id = $1 AND space_id = $2 AND location_id IS NOT NULL",
    )
    .bind(ctx.household_id)
    .bind(family)
    .fetch_all(db)
    .await?;
    crate::storage::place::queue(db, ctx.household_id, &files, std::time::Duration::ZERO).await
}

/// Delete everything a former member left, then their space.
pub async fn purge(
    db: &PgPool,
    storage: &crate::storage::Stores,
    ctx: &AuthContext,
    id: Uuid,
) -> Result<()> {
    former_space(db, ctx, id).await?;
    let mut tx = db.begin().await?;
    let files = crate::members::purge_space(&mut tx, ctx.household_id, id).await?;
    tx.commit().await?;
    for f in files {
        crate::files::release(db, storage, f).await?;
    }
    sqlx::query(
        "DELETE FROM spaces WHERE id = $1 AND NOT EXISTS (SELECT 1 FROM files WHERE space_id = $1)",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

// ---------- Totals over spaces, and named spaces ----------

impl Viewer {
    /// The spaces a total (a budget, net worth) adds up: `space` alone when the caller names one,
    /// else the ones the member selected. 404 when the member doesn't see it.
    pub async fn view_spaces(&self, db: &PgPool, space: Option<Space>) -> Result<Vec<Uuid>> {
        let id = match space {
            None => match self.bind_list() {
                Some(selected) => return Ok(selected),
                None => self.family(db).await?,
            },
            Some(Space::Family) => self.family(db).await?,
            Some(Space::Mine) => match self.personal() {
                Some(id) => id,
                None => self.family(db).await?,
            },
            Some(Space::Id(id)) => id,
        };
        if !self.can_see(id) {
            return Err(Error::not_found("space"));
        }
        homy_logs::set(|d| d.space_id = Some(id));
        Ok(vec![id])
    }

    /// The one space a change without an item (a budget) is for: `space`, else the member's default
    /// space. 404 when the member doesn't see it; the change itself checks their role.
    pub async fn edit_space(&self, db: &PgPool, space: Option<Space>) -> Result<Uuid> {
        let space = match space {
            Some(s) => s,
            None => self.new_item_space(db).await?,
        };
        let spaces = self.view_spaces(db, Some(space)).await?;
        spaces
            .first()
            .copied()
            .ok_or_else(|| Error::not_found("space"))
    }

    /// The same member seeing only `spaces`, with the role they have there: queries that filter
    /// with [`Viewer::sql`] then count those spaces alone.
    pub fn narrow(&self, spaces: &[Uuid]) -> Viewer {
        let editable = spaces
            .iter()
            .copied()
            .filter(|s| self.can_edit(*s))
            .collect();
        let mut v = self.clone();
        let a = v.access.get_or_insert_with(Access::default);
        a.visible = spaces.to_vec();
        a.editable = editable;
        a.selected = spaces.to_vec();
        v
    }

    /// Where a new item goes when the caller names no space: the member's default space,
    /// whichever spaces they selected.
    pub async fn new_item_space(&self, db: &PgPool) -> Result<Space> {
        default_space(db, self.user_id).await
    }

    /// The space a new item goes to: `space` when the caller names one, else
    /// [`Viewer::new_item_space`].
    pub async fn resolve_new(&self, db: &PgPool, space: Option<Space>) -> Result<Uuid> {
        let space = match space {
            Some(s) => s,
            None => self.new_item_space(db).await?,
        };
        self.resolve(db, space).await
    }
}

// ---------- The selected spaces ----------

/// The spaces a member selected: every app shows what is in them.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, PartialEq, Eq)]
pub struct SpaceView {
    pub selected: Vec<Uuid>,
}

/// The member's selection (their own space and Family when never set).
pub fn get_view(viewer: &Viewer) -> SpaceView {
    SpaceView {
        selected: viewer.bind_list().unwrap_or_default(),
    }
}

/// Save the member's selection. Spaces they don't see are dropped; selecting none goes back to
/// their own space and Family.
pub async fn set_view(db: &PgPool, viewer: &Viewer, view: SpaceView) -> Result<SpaceView> {
    let user_id = viewer
        .user_id
        .ok_or_else(|| Error::validation("only members select spaces"))?;
    let mut v = viewer.clone();
    if let Some(a) = v.access.as_mut() {
        a.selected = a
            .visible
            .iter()
            .filter(|s| view.selected.contains(s))
            .copied()
            .collect();
    }
    let view = get_view(&v);
    let mut conn = db.acquire().await?;
    save_selection(&mut conn, viewer.household_id, user_id, &view.selected).await?;
    Ok(view)
}

async fn save_selection(
    conn: &mut sqlx::PgConnection,
    household_id: Uuid,
    user_id: Uuid,
    selected: &[Uuid],
) -> Result<()> {
    sqlx::query(
        "INSERT INTO space_views (household_id, user_id, selected) VALUES ($1, $2, $3)
         ON CONFLICT (household_id, user_id)
         DO UPDATE SET selected = $3, updated_at = now()",
    )
    .bind(household_id)
    .bind(user_id)
    .bind(selected)
    .execute(conn)
    .await?;
    Ok(())
}

/// A space a member just made is selected for them; the others in it select it themselves.
pub(crate) async fn select_new(
    conn: &mut sqlx::PgConnection,
    viewer: &Viewer,
    id: Uuid,
) -> Result<()> {
    let Some(user_id) = viewer.user_id else {
        return Ok(());
    };
    let mut selected = viewer.bind_list().unwrap_or_default();
    selected.push(id);
    save_selection(conn, viewer.household_id, user_id, &selected).await
}

/// A member of a space being created.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct NewSpaceMember {
    pub user_id: Uuid,
    /// `edit` (default) or `read`.
    #[serde(default = "edit_role")]
    pub role: String,
}

fn edit_role() -> String {
    "edit".into()
}

/// Create a named shared space up front ("Parents"), before anything is in it. The caller is
/// always in it, with `edit`. Several named spaces may have the same people; sharing an item with
/// a set of members ([`for_members`]) keeps finding the oldest one.
pub async fn create(
    db: &PgPool,
    viewer: &Viewer,
    name: &str,
    members: &[NewSpaceMember],
    icon: Option<&str>,
) -> Result<SpaceInfo> {
    let me = viewer
        .user_id
        .ok_or_else(|| Error::validation("only members create spaces"))?;
    let name = check_name(name)?;
    let icon = icon.map(check_space_icon).transpose()?;
    let all = household_users(db, viewer.household_id).await?;
    let mut rows: Vec<(Uuid, &str)> = vec![(me, "edit")];
    for m in members {
        if !matches!(m.role.as_str(), "edit" | "read") {
            return Err(Error::validation("role is edit or read"));
        }
        if !all.iter().any(|(id, _)| *id == m.user_id) {
            return Err(Error::validation(format!("{} is not a member", m.user_id)));
        }
        if !rows.iter().any(|(u, _)| *u == m.user_id) {
            rows.push((m.user_id, m.role.as_str()));
        }
    }
    if rows.len() < 2 {
        return Err(Error::validation(
            "a shared space needs at least one other member",
        ));
    }
    let mut tx = db.begin().await?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO spaces (household_id, kind, name, created_by, icon)
         VALUES ($1, 'shared', $2, $3, $4) RETURNING id",
    )
    .bind(viewer.household_id)
    .bind(name)
    .bind(me)
    .bind(icon)
    .fetch_one(&mut *tx)
    .await?;
    for (user_id, role) in &rows {
        sqlx::query(
            "INSERT INTO space_members (space_id, user_id, role, added_by) VALUES ($1, $2, $3, $4)",
        )
        .bind(id)
        .bind(user_id)
        .bind(role)
        .bind(me)
        .execute(&mut *tx)
        .await?;
    }
    select_new(&mut tx, viewer, id).await?;
    tx.commit().await?;
    for (user_id, _) in &rows {
        crate::inbox::notices::added(db, viewer.household_id, me, id, *user_id).await;
    }
    let mut v = viewer.clone();
    if let Some(a) = v.access.as_mut() {
        a.visible.push(id);
        a.editable.push(id);
    }
    get(db, &v, id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn viewer() -> (Viewer, Uuid, Uuid, Uuid, Uuid) {
        let (fam, me, kid, shared_ro) = (
            Uuid::now_v7(),
            Uuid::now_v7(),
            Uuid::now_v7(),
            Uuid::now_v7(),
        );
        let v = Viewer {
            household_id: Uuid::nil(),
            user_id: Some(Uuid::now_v7()),
            access: Some(Access {
                family: fam,
                personal: me,
                visible: vec![fam, me, kid, shared_ro],
                editable: vec![fam, me, kid],
                ..Access::default()
            }),
        };
        (v, fam, me, kid, shared_ro)
    }

    #[test]
    fn visibility() {
        let (v, fam, me, kid, ro) = viewer();
        let other = Uuid::now_v7();
        assert!(v.can_see(fam) && v.can_see(me) && v.can_see(kid) && v.can_see(ro));
        assert!(!v.can_see(other));
        assert!(v.can_edit(me) && !v.can_edit(ro));
        assert!(v.require_edit(ro).is_err());
        assert!(Viewer::system(Uuid::nil()).can_see(other));
        assert_eq!(Viewer::system(Uuid::nil()).bind(), None);
        let mine = v.scope(Some(SpaceFilter::Mine));
        assert_eq!(mine.owners, Some(vec![me]));
        let fam_scope = v.scope(Some(SpaceFilter::Family));
        assert_eq!(fam_scope.owners, Some(vec![fam]));
        assert_eq!(v.scope(Some(SpaceFilter::Id(ro))).owners, Some(vec![ro]));
        assert_eq!(v.scope(Some(SpaceFilter::Id(other))).owners, Some(vec![]));
    }

    #[test]
    fn selection() {
        let (mut v, fam, me, kid, ro) = viewer();
        // Their own space and Family until they choose.
        assert_eq!(v.bind_list(), Some(vec![me, fam]));
        assert_eq!(v.unselected(), 2);
        v.access.as_mut().unwrap().selected = vec![me, kid];
        // Lists leave the other spaces out; opening by id still sees them.
        assert_eq!(v.bind_list(), Some(vec![me, kid]));
        assert_eq!(v.scope(None).owners, Some(vec![me, kid]));
        assert_eq!(v.scope(Some(SpaceFilter::Family)).owners, Some(vec![fam]));
        assert!(v.can_see(fam));
        assert_eq!(v.bind().unwrap().len(), 4);
        // A narrowed viewer sees those spaces, selected or not, with their role there.
        let n = v.narrow(&[fam, ro]);
        assert_eq!(n.bind_list(), Some(vec![fam, ro]));
        assert!(n.can_edit(fam) && !n.can_edit(ro) && !n.can_see(me));
    }

    #[test]
    fn space_refs() {
        let id = Uuid::now_v7();
        for (s, want) in [
            ("\"mine\"", Space::Mine),
            ("\"family\"", Space::Family),
            (&format!("\"{id}\""), Space::Id(id)),
        ] {
            let got: Space = serde_json::from_str(s).unwrap();
            assert_eq!(got, want);
            assert_eq!(serde_json::to_string(&got).unwrap(), *s);
        }
        assert!(serde_json::from_str::<Space>("\"nope\"").is_err());
        let f: SpaceFilter = serde_json::from_str(&format!("\"{id}\"")).unwrap();
        assert_eq!(f, SpaceFilter::Id(id));
    }

    #[test]
    fn names() {
        let n = |v: &[&str]| join_names(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(n(&["Anna", "Léa"]), "Anna & Léa");
        assert_eq!(n(&["Anna", "Léa", "Tom"]), "Anna, Léa & Tom");
    }
}
