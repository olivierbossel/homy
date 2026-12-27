//! Shared shopping lists: quick add, aisles, purchase history and staples.

pub mod tools;

use crate::error::{Error, Result};
use crate::new_id;
use crate::spaces::{self, Space, Viewer};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

/// Aisles in store-walk order.
pub const AISLES: [&str; 10] = [
    "produce",
    "bakery",
    "dairy",
    "meat",
    "frozen",
    "pantry",
    "drinks",
    "household",
    "care",
    "other",
];

/// Keywords per aisle, matched against the folded name (EN + FR, singular).
const DICTIONARY: &[(&str, &[&str])] = &[
    (
        "produce",
        &[
            "pomme",
            "apple",
            "banane",
            "banana",
            "poire",
            "pear",
            "orange",
            "citron",
            "lemon",
            "lime",
            "raisin",
            "grape",
            "fraise",
            "strawberr",
            "framboise",
            "myrtille",
            "kiwi",
            "mangue",
            "mango",
            "ananas",
            "pineapple",
            "avocat",
            "avocado",
            "tomate",
            "tomato",
            "salade",
            "lettuce",
            "laitue",
            "concombre",
            "cucumber",
            "carotte",
            "carrot",
            "oignon",
            "onion",
            "echalote",
            "ail",
            "garlic",
            "pomme de terre",
            "potato",
            "patate",
            "courgette",
            "zucchini",
            "aubergine",
            "poivron",
            "pepper",
            "brocoli",
            "broccoli",
            "chou",
            "cabbage",
            "epinard",
            "spinach",
            "champignon",
            "mushroom",
            "poireau",
            "leek",
            "celeri",
            "celery",
            "radis",
            "fenouil",
            "herbe",
            "basilic",
            "persil",
            "coriandre",
            "gingembre",
            "ginger",
            "fruit",
            "legume",
            "vegetable",
            "melon",
            "peche",
            "abricot",
            "cerise",
            "prune",
            "courge",
            "potiron",
            "betterave",
            "mache",
            "roquette",
        ],
    ),
    (
        "bakery",
        &[
            "pain",
            "bread",
            "baguette",
            "croissant",
            "brioche",
            "tresse",
            "toast",
            "petit pain",
            "bun",
            "bagel",
            "tortilla",
            "wrap",
            "pita",
            "gateau",
            "cake",
        ],
    ),
    (
        "dairy",
        &[
            "lait",
            "milk",
            "yaourt",
            "yogourt",
            "yogurt",
            "fromage",
            "cheese",
            "beurre",
            "butter",
            "creme",
            "cream",
            "oeuf",
            "egg",
            "gruyere",
            "emmental",
            "mozzarella",
            "parmesan",
            "feta",
            "ricotta",
            "mascarpone",
            "seret",
            "cottage",
            "kefir",
            "skyr",
            "raclette",
            "tomme",
        ],
    ),
    (
        "meat",
        &[
            "viande",
            "meat",
            "poulet",
            "chicken",
            "boeuf",
            "beef",
            "porc",
            "pork",
            "jambon",
            "ham",
            "saucisse",
            "sausage",
            "lard",
            "bacon",
            "dinde",
            "turkey",
            "agneau",
            "lamb",
            "veau",
            "veal",
            "steak",
            "hache",
            "mince",
            "poisson",
            "fish",
            "saumon",
            "salmon",
            "thon frais",
            "crevette",
            "shrimp",
            "cabillaud",
            "cod",
            "truite",
            "trout",
            "filet",
            "cervelas",
            "salami",
            "tofu",
        ],
    ),
    (
        "frozen",
        &[
            "surgele",
            "frozen",
            "glace",
            "ice cream",
            "congele",
            "pizza surgelee",
            "frites",
        ],
    ),
    (
        "pantry",
        &[
            "pates",
            "pate",
            "pasta",
            "spaghetti",
            "riz",
            "rice",
            "farine",
            "flour",
            "sucre",
            "sugar",
            "sel",
            "salt",
            "poivre",
            "huile",
            "oil",
            "vinaigre",
            "vinegar",
            "moutarde",
            "mustard",
            "ketchup",
            "mayonnaise",
            "sauce",
            "conserve",
            "can",
            "thon",
            "tuna",
            "haricot",
            "bean",
            "lentille",
            "lentil",
            "pois chiche",
            "chickpea",
            "cereale",
            "cereal",
            "muesli",
            "flocon",
            "oat",
            "confiture",
            "jam",
            "miel",
            "honey",
            "chocolat",
            "chocolate",
            "biscuit",
            "cookie",
            "chips",
            "noix",
            "nut",
            "amande",
            "almond",
            "cafe",
            "coffee",
            "the",
            "tea",
            "epice",
            "spice",
            "bouillon",
            "stock",
            "levure",
            "yeast",
            "cacao",
            "nutella",
            "semoule",
            "couscous",
            "quinoa",
            "polenta",
            "olive",
            "cornichon",
            "soupe",
            "soup",
        ],
    ),
    (
        "drinks",
        &[
            "eau",
            "water",
            "jus",
            "juice",
            "biere",
            "beer",
            "vin",
            "wine",
            "soda",
            "coca",
            "limonade",
            "sirop",
            "syrup",
            "rivella",
            "ice tea",
            "the froid",
            "boisson",
            "drink",
            "prosecco",
            "champagne",
            "cidre",
        ],
    ),
    (
        "household",
        &[
            "papier toilette",
            "toilet paper",
            "essuie-tout",
            "paper towel",
            "sac poubelle",
            "trash bag",
            "lessive",
            "detergent",
            "liquide vaisselle",
            "dish soap",
            "eponge",
            "sponge",
            "nettoyant",
            "cleaner",
            "javel",
            "bleach",
            "pile",
            "batter",
            "ampoule",
            "bulb",
            "aluminium",
            "foil",
            "film",
            "sac",
            "bag",
            "mouchoir",
            "tissue",
            "serviette",
            "napkin",
            "bougie",
            "candle",
            "allumette",
            "tablette lave",
            "pastille",
            "adoucissant",
            "softener",
            "litiere",
            "croquette",
        ],
    ),
    (
        "care",
        &[
            "shampoing",
            "shampoo",
            "savon",
            "soap",
            "dentifrice",
            "toothpaste",
            "brosse a dent",
            "toothbrush",
            "deodorant",
            "gel douche",
            "shower gel",
            "rasoir",
            "razor",
            "coton",
            "cotton",
            "creme solaire",
            "sunscreen",
            "couche",
            "diaper",
            "lingette",
            "wipe",
            "tampon",
            "serviette hygienique",
            "pansement",
            "plaster",
            "paracetamol",
            "medicament",
            "vitamine",
            "maquillage",
            "makeup",
            "lotion",
        ],
    ),
];

// ---------------------------------------------------------------- types

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct ShoppingList {
    pub id: Uuid,
    pub name: String,
    pub position: i32,
    /// Unchecked items.
    pub open_count: i64,
    /// The space it is in.
    pub space_id: Uuid,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct ShoppingItem {
    pub id: Uuid,
    pub list_id: Uuid,
    pub name: String,
    pub quantity: String,
    pub note: String,
    /// One of `produce`, `bakery`, `dairy`, `meat`, `frozen`, `pantry`, `drinks`, `household`,
    /// `care`, `other`.
    pub aisle: String,
    pub checked: bool,
    pub checked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewList {
    pub name: String,
    /// Defaults to where the member's new items go: their own space unless they chose Family.
    pub space: Option<Space>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateList {
    pub name: Option<String>,
    pub position: Option<i32>,
    /// Move it to the member's own lists or to the Family's.
    pub space: Option<Space>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AddItems {
    /// Free text: items separated by commas, semicolons or new lines, e.g. `lait, 2 kg pommes`.
    pub text: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AddResult {
    pub added: Vec<ShoppingItem>,
    /// Names skipped because they are already on the list.
    pub skipped: Vec<String>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateItem {
    pub name: Option<String>,
    pub quantity: Option<String>,
    pub note: Option<String>,
    /// Changing the aisle is remembered for this name.
    pub aisle: Option<String>,
    pub checked: Option<bool>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct Staple {
    pub name: String,
    pub times: i32,
    pub last_bought: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ClearResult {
    pub cleared: u64,
}

// ---------------------------------------------------------------- pure helpers

fn fold_char(c: char) -> &'static str {
    match c {
        'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => "a",
        'ç' => "c",
        'è' | 'é' | 'ê' | 'ë' => "e",
        'ì' | 'í' | 'î' | 'ï' => "i",
        'ñ' => "n",
        'ò' | 'ó' | 'ô' | 'ö' | 'õ' => "o",
        'ù' | 'ú' | 'û' | 'ü' => "u",
        'ÿ' => "y",
        'œ' => "oe",
        'æ' => "ae",
        'ß' => "ss",
        _ => "",
    }
}

/// Lower-case, accent-folded, single-spaced, without a trailing plural `s`/`x` per word.
pub fn name_key(name: &str) -> String {
    let mut s = String::with_capacity(name.len());
    for c in name.trim().to_lowercase().chars() {
        let f = fold_char(c);
        if !f.is_empty() {
            s.push_str(f);
        } else if c.is_alphanumeric() || c == ' ' || c == '-' {
            s.push(c);
        } else {
            s.push(' ');
        }
    }
    s.split_whitespace()
        .map(|w| {
            if w.len() > 3 && (w.ends_with('s') || w.ends_with('x')) && !w.ends_with("ss") {
                &w[..w.len() - 1]
            } else {
                w
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Dictionary aisle for a name key.
pub fn guess_aisle(key: &str) -> &'static str {
    let padded = format!(" {key} ");
    // The earliest keyword wins (French puts the noun first: "sauce tomate"); among keywords
    // starting at the same place, the longest ("pomme de terre" over "pomme").
    let mut best: Option<(&'static str, usize, usize)> = None;
    for (aisle, words) in DICTIONARY {
        for w in *words {
            // Whole words, or word prefixes for longer keywords (`strawberr` in `strawberry`).
            let pos = padded.find(&format!(" {w} ")).or_else(|| {
                (w.len() >= 4)
                    .then(|| padded.find(&format!(" {w}")))
                    .flatten()
            });
            if let Some(p) = pos
                && best.is_none_or(|(_, bp, bl)| p < bp || (p == bp && w.len() > bl))
            {
                best = Some((aisle, p, w.len()));
            }
        }
    }
    best.map(|b| b.0).unwrap_or("other")
}

const UNITS: &[&str] = &[
    "kg",
    "g",
    "gr",
    "mg",
    "l",
    "dl",
    "cl",
    "ml",
    "x",
    "pce",
    "pces",
    "pc",
    "pcs",
    "piece",
    "pieces",
    "pièce",
    "pièces",
    "boite",
    "boites",
    "boîte",
    "boîtes",
    "paquet",
    "paquets",
    "sachet",
    "sachets",
    "bouteille",
    "bouteilles",
    "pot",
    "pots",
    "tranche",
    "tranches",
    "can",
    "cans",
    "pack",
    "packs",
    "bottle",
    "bottles",
    "bag",
    "bags",
    "box",
    "boxes",
    "jar",
    "jars",
    "slice",
    "slices",
    "lb",
    "oz",
];

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// Split free text into `(name, quantity)` pairs.
pub fn parse_items(text: &str) -> Vec<(String, String)> {
    text.split(['\n', ',', ';'])
        .filter_map(|part| {
            let part = part.trim().trim_start_matches(['-', '*', '•']).trim();
            if part.is_empty() {
                return None;
            }
            let mut name = part.to_string();
            let mut qty = String::new();

            // Leading number (+ optional unit, + optional "de"/"d'"/"of").
            let digits: String = name
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',' || *c == '/')
                .collect();
            let spaced = name[digits.len()..].starts_with(char::is_whitespace);
            if !digits.is_empty() && spaced {
                let rest = name[digits.len()..].trim_start();
                let (unit, after) = match rest.split_once(char::is_whitespace) {
                    Some((u, a)) => (u, a),
                    None => (rest, ""),
                };
                let glued_unit = UNITS.iter().any(|u| unit.eq_ignore_ascii_case(u));
                let (q, mut remaining) = if glued_unit && !after.trim().is_empty() {
                    (format!("{digits} {unit}"), after.trim_start().to_string())
                } else {
                    (digits.clone(), rest.to_string())
                };
                for prep in ["de ", "d'", "d’", "of "] {
                    if let Some(r) = remaining.strip_prefix(prep) {
                        remaining = r.trim_start().to_string();
                    }
                }
                if !remaining.trim().is_empty() {
                    qty = q;
                    name = remaining;
                }
            } else if let Some((n, unit_qty)) = split_glued_quantity(&name) {
                // `500g farine`
                qty = unit_qty;
                name = n;
            }

            // Trailing `x6` / `×6` / `(6)`.
            if qty.is_empty() {
                let t = name.trim_end();
                if let Some(i) = t.rfind([' ']) {
                    let last = &t[i + 1..];
                    let n = last
                        .strip_prefix(['x', 'X', '×'])
                        .or_else(|| last.strip_prefix('(').and_then(|l| l.strip_suffix(')')));
                    if let Some(n) = n
                        && !n.is_empty()
                        && n.chars().all(|c| c.is_ascii_digit())
                    {
                        qty = n.to_string();
                        name = t[..i].to_string();
                    }
                }
            }
            let name = capitalize(name.trim());
            (!name.is_empty()).then(|| (name.chars().take(120).collect(), qty))
        })
        .collect()
}

/// `500g farine` → (`farine`, `500 g`).
fn split_glued_quantity(s: &str) -> Option<(String, String)> {
    let (first, rest) = s.split_once(char::is_whitespace)?;
    let num: String = first
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .collect();
    if num.is_empty() {
        return None;
    }
    let unit = &first[num.len()..];
    UNITS
        .iter()
        .any(|u| unit.eq_ignore_ascii_case(u))
        .then(|| (rest.trim().to_string(), format!("{num} {unit}")))
}

fn check_aisle(a: &str) -> Result<&str> {
    AISLES
        .iter()
        .copied()
        .find(|x| *x == a)
        .ok_or_else(|| Error::validation("unknown aisle"))
}

fn clean_list_name(n: &str) -> Result<String> {
    let n = n.trim();
    if n.is_empty() {
        return Err(Error::validation("name is required"));
    }
    Ok(n.chars().take(80).collect())
}

// ---------------------------------------------------------------- lists

const LIST_SELECT: &str = "SELECT l.id, l.name, l.position, l.space_id, l.created_at,
        (SELECT count(*) FROM shopping_items i WHERE i.list_id = l.id AND NOT i.checked)
            AS open_count
     FROM shopping_lists l";

/// The lists a member sees (the Family's and their own); creates the default Family list on first
/// use.
pub async fn lists(db: &PgPool, v: &Viewer, default_name: &str) -> Result<Vec<ShoppingList>> {
    sqlx::query(
        "INSERT INTO shopping_lists (id, household_id, name)
         SELECT $1, $2, $3 WHERE NOT EXISTS (SELECT 1 FROM shopping_lists WHERE household_id = $2)",
    )
    .bind(new_id())
    .bind(v.household_id)
    .bind(default_name)
    .execute(db)
    .await?;
    sqlx::query_as::<_, ShoppingList>(&format!(
        "{LIST_SELECT} WHERE l.household_id = $1 AND {}
         ORDER BY space_kind(l.space_id) <> 'family', l.position, l.created_at",
        Viewer::sql("l.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind_list())
    .fetch_all(db)
    .await
    .map_err(Into::into)
}

async fn check_list(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    spaces::visible_space(db, v, "shopping_lists", id)
        .await
        .map(|_| ())
        .map_err(|_| Error::not_found("shopping list"))
}

/// The member sees the list and may change it (403 in a space they only read).
async fn edit_list(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    let space = spaces::visible_space(db, v, "shopping_lists", id)
        .await
        .map_err(|_| Error::not_found("shopping list"))?;
    v.require_edit(space)
}

pub async fn create_list(db: &PgPool, v: &Viewer, input: NewList) -> Result<ShoppingList> {
    let id = new_id();
    sqlx::query(
        "INSERT INTO shopping_lists (id, household_id, name, position, space_id, created_by)
         VALUES ($1, $2, $3, (SELECT coalesce(max(position) + 1, 0) FROM shopping_lists
                              WHERE household_id = $2), $4, $5)",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(clean_list_name(&input.name)?)
    .bind(v.resolve_new(db, input.space).await?)
    .bind(v.user_id)
    .execute(db)
    .await?;
    one_list(db, v, id).await
}

async fn one_list(db: &PgPool, v: &Viewer, id: Uuid) -> Result<ShoppingList> {
    sqlx::query_as::<_, ShoppingList>(&format!(
        "{LIST_SELECT} WHERE l.id = $1 AND l.household_id = $2 AND {}",
        Viewer::sql("l.space_id", 3)
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("shopping list"))
}

pub async fn update_list(
    db: &PgPool,
    v: &Viewer,
    id: Uuid,
    input: UpdateList,
) -> Result<ShoppingList> {
    edit_list(db, v, id).await?;
    let name = input.name.as_deref().map(clean_list_name).transpose()?;
    if let Some(space) = input.space {
        spaces::move_item(db, v, "shopping_lists", id, space).await?;
    }
    sqlx::query(
        "UPDATE shopping_lists SET name = coalesce($3, name), position = coalesce($4, position)
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(name)
    .bind(input.position)
    .execute(db)
    .await?;
    one_list(db, v, id).await
}

pub async fn delete_list(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    edit_list(db, v, id).await?;
    sqlx::query("DELETE FROM shopping_lists WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(v.household_id)
        .execute(db)
        .await?;
    Ok(())
}

/// The list of an item, if the member can see it and change it.
async fn check_item(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    let list: Option<(Uuid,)> =
        sqlx::query_as("SELECT list_id FROM shopping_items WHERE id = $1 AND household_id = $2")
            .bind(id)
            .bind(v.household_id)
            .fetch_optional(db)
            .await?;
    match list {
        Some((list_id,)) if check_list(db, v, list_id).await.is_ok() => {
            edit_list(db, v, list_id).await
        }
        _ => Err(Error::not_found("item")),
    }
}

// ---------------------------------------------------------------- items

const ITEM_COLUMNS: &str =
    "id, list_id, name, quantity, note, aisle, checked, checked_at, created_at";

pub async fn items(db: &PgPool, v: &Viewer, list_id: Uuid) -> Result<Vec<ShoppingItem>> {
    let household_id = v.household_id;
    check_list(db, v, list_id).await?;
    let order = AISLES
        .iter()
        .enumerate()
        .map(|(i, a)| format!("WHEN '{a}' THEN {i}"))
        .collect::<Vec<_>>()
        .join(" ");
    sqlx::query_as::<_, ShoppingItem>(&format!(
        "SELECT {ITEM_COLUMNS} FROM shopping_items
         WHERE list_id = $1 AND household_id = $2
         ORDER BY checked,
                  CASE WHEN checked THEN 0 ELSE CASE aisle {order} ELSE 99 END END,
                  CASE WHEN checked THEN checked_at END DESC,
                  created_at"
    ))
    .bind(list_id)
    .bind(household_id)
    .fetch_all(db)
    .await
    .map_err(Into::into)
}

async fn aisle_for(db: &PgPool, household_id: Uuid, key: &str) -> Result<String> {
    let remembered: Option<(String,)> = sqlx::query_as(
        "SELECT aisle FROM shopping_aisles WHERE household_id = $1 AND name_key = $2",
    )
    .bind(household_id)
    .bind(key)
    .fetch_optional(db)
    .await?;
    Ok(remembered
        .map(|r| r.0)
        .unwrap_or_else(|| guess_aisle(key).to_string()))
}

/// Add items from free text, skipping names already unchecked on the list.
pub async fn add(db: &PgPool, v: &Viewer, list_id: Uuid, input: AddItems) -> Result<AddResult> {
    let (household_id, user_id) = (v.household_id, v.user_id);
    edit_list(db, v, list_id).await?;
    let parsed = parse_items(&input.text);
    if parsed.is_empty() {
        return Err(Error::validation("nothing to add"));
    }
    let open: Vec<(String,)> =
        sqlx::query_as("SELECT name_key FROM shopping_items WHERE list_id = $1 AND NOT checked")
            .bind(list_id)
            .fetch_all(db)
            .await?;
    let mut seen: Vec<String> = open.into_iter().map(|r| r.0).collect();
    let mut res = AddResult {
        added: vec![],
        skipped: vec![],
    };
    for (name, qty) in parsed.into_iter().take(100) {
        let key = name_key(&name);
        if key.is_empty() {
            continue;
        }
        if seen.contains(&key) {
            res.skipped.push(name);
            continue;
        }
        let aisle = aisle_for(db, household_id, &key).await?;
        let item = sqlx::query_as::<_, ShoppingItem>(&format!(
            "INSERT INTO shopping_items (id, household_id, list_id, name, name_key, quantity, aisle,
                                         created_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING {ITEM_COLUMNS}"
        ))
        .bind(new_id())
        .bind(household_id)
        .bind(list_id)
        .bind(&name)
        .bind(&key)
        .bind(&qty)
        .bind(&aisle)
        .bind(user_id)
        .fetch_one(db)
        .await?;
        seen.push(key);
        res.added.push(item);
    }
    Ok(res)
}

pub async fn update_item(
    db: &PgPool,
    v: &Viewer,
    id: Uuid,
    input: UpdateItem,
) -> Result<ShoppingItem> {
    let household_id = v.household_id;
    check_item(db, v, id).await?;
    let cur = sqlx::query_as::<_, ShoppingItem>(&format!(
        "SELECT {ITEM_COLUMNS} FROM shopping_items WHERE id = $1 AND household_id = $2"
    ))
    .bind(id)
    .bind(household_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("item"))?;
    let name = match &input.name {
        Some(n) if n.trim().is_empty() => return Err(Error::validation("name is required")),
        Some(n) => n.trim().chars().take(120).collect(),
        None => cur.name.clone(),
    };
    let key = name_key(&name);
    let aisle = match &input.aisle {
        Some(a) => {
            let a = check_aisle(a)?;
            // Remember the household's choice for this name.
            sqlx::query(
                "INSERT INTO shopping_aisles (household_id, name_key, aisle) VALUES ($1, $2, $3)
                 ON CONFLICT (household_id, name_key) DO UPDATE SET aisle = EXCLUDED.aisle",
            )
            .bind(household_id)
            .bind(&key)
            .bind(a)
            .execute(db)
            .await?;
            a.to_string()
        }
        None if input.name.is_some() && name_key(&cur.name) != key => {
            aisle_for(db, household_id, &key).await?
        }
        None => cur.aisle.clone(),
    };
    let checked = input.checked.unwrap_or(cur.checked);
    sqlx::query_as::<_, ShoppingItem>(&format!(
        "UPDATE shopping_items SET name = $3, name_key = $4, quantity = $5, note = $6, aisle = $7,
                checked = $8,
                checked_at = CASE WHEN $8 AND NOT checked THEN now()
                                  WHEN $8 THEN checked_at ELSE NULL END
         WHERE id = $1 AND household_id = $2 RETURNING {ITEM_COLUMNS}"
    ))
    .bind(id)
    .bind(household_id)
    .bind(&name)
    .bind(&key)
    .bind(input.quantity.as_deref().unwrap_or(&cur.quantity).trim())
    .bind(input.note.as_deref().unwrap_or(&cur.note).trim())
    .bind(&aisle)
    .bind(checked)
    .fetch_one(db)
    .await
    .map_err(Into::into)
}

pub async fn delete_item(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    check_item(db, v, id).await?;
    let r = sqlx::query("DELETE FROM shopping_items WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(v.household_id)
        .execute(db)
        .await?;
    if r.rows_affected() == 0 {
        return Err(Error::not_found("item"));
    }
    Ok(())
}

/// Remove checked items and count them as bought.
pub async fn clear(db: &PgPool, v: &Viewer, list_id: Uuid) -> Result<ClearResult> {
    edit_list(db, v, list_id).await?;
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO shopping_history (household_id, name_key, name, times, last_bought)
         SELECT DISTINCT ON (name_key) household_id, name_key, name, 1, coalesce(checked_at, now())
         FROM shopping_items WHERE list_id = $1 AND checked
         ORDER BY name_key, checked_at DESC
         ON CONFLICT (household_id, name_key) DO UPDATE SET
            times = shopping_history.times + 1, name = EXCLUDED.name,
            last_bought = EXCLUDED.last_bought",
    )
    .bind(list_id)
    .execute(&mut *tx)
    .await?;
    let r = sqlx::query("DELETE FROM shopping_items WHERE list_id = $1 AND checked")
        .bind(list_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(ClearResult {
        cleared: r.rows_affected(),
    })
}

/// Most often bought items that are not currently unchecked on the list.
pub async fn suggestions(db: &PgPool, v: &Viewer, list_id: Uuid) -> Result<Vec<Staple>> {
    let household_id = v.household_id;
    check_list(db, v, list_id).await?;
    sqlx::query_as::<_, Staple>(
        "SELECT h.name, h.times, h.last_bought FROM shopping_history h
         WHERE h.household_id = $1
           AND NOT EXISTS (SELECT 1 FROM shopping_items i
                           WHERE i.list_id = $2 AND NOT i.checked AND i.name_key = h.name_key)
         ORDER BY h.times DESC, h.last_bought DESC
         LIMIT 12",
    )
    .bind(household_id)
    .bind(list_id)
    .fetch_all(db)
    .await
    .map_err(Into::into)
}

/// Unchecked items across all lists (for the Today screen).
pub async fn open_count(db: &PgPool, v: &Viewer) -> Result<i64> {
    let (n,): (i64,) = sqlx::query_as(&format!(
        "SELECT count(*) FROM shopping_items i JOIN shopping_lists l ON l.id = i.list_id
         WHERE i.household_id = $1 AND NOT i.checked AND {}",
        Viewer::sql("l.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind_list())
    .fetch_one(db)
    .await?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Vec<(String, String)> {
        parse_items(s)
    }

    #[test]
    fn parses_quantities() {
        assert_eq!(
            p("lait, 2 kg pommes, oeufs x6"),
            [
                ("Lait".into(), "".into()),
                ("Pommes".into(), "2 kg".into()),
                ("Oeufs".into(), "6".into())
            ]
        );
        assert_eq!(p("500g farine"), [("Farine".into(), "500 g".into())]);
        assert_eq!(p("3 boîtes de thon"), [("Thon".into(), "3 boîtes".into())]);
        assert_eq!(
            p("- yaourts nature (4)\n\n* pain"),
            [
                ("Yaourts nature".into(), "4".into()),
                ("Pain".into(), "".into())
            ]
        );
        assert_eq!(p("2 bananes"), [("Bananes".into(), "2".into())]);
        assert_eq!(p("7up"), [("7up".into(), "".into())]);
        assert!(p(" , ;").is_empty());
    }

    #[test]
    fn keys_and_aisles() {
        assert_eq!(name_key("Œufs frais"), "oeuf frai");
        assert_eq!(name_key("Pommes de terre"), "pomme de terre");
        assert_eq!(guess_aisle(&name_key("Lait")), "dairy");
        assert_eq!(guess_aisle(&name_key("Pommes")), "produce");
        assert_eq!(guess_aisle(&name_key("Oeufs")), "dairy");
        assert_eq!(guess_aisle(&name_key("Papier toilette")), "household");
        assert_eq!(guess_aisle(&name_key("Strawberries")), "produce");
        assert_eq!(guess_aisle(&name_key("Pâtes")), "pantry");
        assert_eq!(guess_aisle(&name_key("Thon")), "pantry");
        assert_eq!(guess_aisle(&name_key("Gruyère râpé")), "dairy");
        assert_eq!(guess_aisle(&name_key("Truc bizarre")), "other");
        assert_eq!(guess_aisle(&name_key("Sauce tomate")), "pantry");
        assert_eq!(guess_aisle(&name_key("Crème solaire")), "care");
        assert_eq!(guess_aisle(&name_key("Jus d'orange")), "drinks");
        assert_eq!(guess_aisle(&name_key("Pommes de terre")), "produce");
    }
}
