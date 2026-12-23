//! Tax-year help: the year's payments a tax return usually asks about, grouped the way the
//! household's country groups them, the accounts' balances at the end of the year and the
//! documents behind them. Indicative only: rules change, cantons and states differ, and nothing
//! here is checked against them. Every screen and export says so.

use crate::app_settings::{self, AppSettings};
use crate::apps::AppId;
use crate::apps::money::report_pdf::{self, Line};
use crate::error::{Error, Result};
use crate::money;
use crate::spaces::Viewer;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use utoipa::ToSchema;
use uuid::Uuid;

/// The notice every report carries, on screen and in the exports.
pub fn notice(lang: &str) -> &'static str {
    if lang.starts_with("fr") {
        "À titre indicatif. Vérifiez chaque montant et les règles en vigueur avant toute déclaration."
    } else {
        "Indicative only. Check every figure and the current rules before you file anything."
    }
}

/// The household's tax country, and its canton or state where it matters.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct TaxSettings {
    /// ISO 3166 code: CH, FR, DE, IT, ES, AT, BE, GB or US.
    pub country: Option<String>,
    /// Canton (CH) or state (US) code.
    pub region: Option<String>,
}

impl AppSettings for TaxSettings {
    const APP: AppId = AppId::Money;
    fn validate(&self) -> Result<()> {
        let Some(code) = &self.country else {
            return match self.region {
                Some(_) => Err(Error::validation("choose a country first")),
                None => Ok(()),
            };
        };
        let c = country(code).ok_or_else(|| Error::validation("country is not supported"))?;
        match &self.region {
            Some(r) if !c.regions.contains(&r.as_str()) => {
                Err(Error::validation("region is not one of the country's"))
            }
            _ => Ok(()),
        }
    }
}

/// A group of payments as a country's tax return asks about them.
#[derive(Debug, Clone, Copy)]
pub struct Group {
    /// Stable key, translated by clients: health, insurance, pension, donations, childcare,
    /// education, work, household_help, interest, taxes_paid, income.
    pub key: &'static str,
    /// Default category keys whose payments belong here.
    pub categories: &'static [&'static str],
    /// Words in the payee or description that put a payment here, whatever its category.
    pub keywords: &'static [&'static str],
    /// Where it goes in the country's return, in the country's words.
    pub reference: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct Country {
    pub code: &'static str,
    pub regions: &'static [&'static str],
    pub groups: &'static [Group],
}

const fn g(
    key: &'static str,
    categories: &'static [&'static str],
    keywords: &'static [&'static str],
    reference: &'static str,
) -> Group {
    Group {
        key,
        categories,
        keywords,
        reference,
    }
}

const CANTONS: &[&str] = &[
    "AG", "AI", "AR", "BE", "BL", "BS", "FR", "GE", "GL", "GR", "JU", "LU", "NE", "NW", "OW", "SG",
    "SH", "SO", "SZ", "TG", "TI", "UR", "VD", "VS", "ZG", "ZH",
];
const STATES: &[&str] = &[
    "AL", "AK", "AZ", "AR", "CA", "CO", "CT", "DE", "DC", "FL", "GA", "HI", "ID", "IL", "IN", "IA",
    "KS", "KY", "LA", "ME", "MD", "MA", "MI", "MN", "MS", "MO", "MT", "NE", "NV", "NH", "NJ", "NM",
    "NY", "NC", "ND", "OH", "OK", "OR", "PA", "RI", "SC", "SD", "TN", "TX", "UT", "VT", "VA", "WA",
    "WV", "WI", "WY",
];

const DONATIONS: &[&str] = &[
    "donation",
    "dons",
    "spende",
    "spenden",
    "donazione",
    "donativo",
    "gift aid",
    "charity",
    "unicef",
    "caritas",
    "wwf",
    "croix rouge",
    "rotes kreuz",
    "red cross",
    "msf",
    "greenpeace",
    "amnesty",
    "secours",
];
const CHILDCARE: &[&str] = &[
    "creche",
    "crèche",
    "kita",
    "garderie",
    "tagesstätte",
    "tagesstatte",
    "kindergarten",
    "asilo nido",
    "guardería",
    "guarderia",
    "daycare",
    "day care",
    "nursery",
    "nounou",
    "assistante maternelle",
    "accueil extrascolaire",
    "hort",
];

pub const COUNTRIES: &[Country] = &[
    Country {
        code: "CH",
        regions: CANTONS,
        groups: &[
            g(
                "income",
                &["salary"],
                &[],
                "Salaire / Lohn (certificat de salaire / Lohnausweis)",
            ),
            g(
                "pension",
                &[],
                &[
                    "3a",
                    "pilier 3a",
                    "säule 3a",
                    "saule 3a",
                    "pillar 3a",
                    "viac",
                    "frankly",
                    "finpension",
                    "vorsorge",
                    "prévoyance",
                    "prevoyance",
                ],
                "Pilier 3a / Säule 3a (attestation / Bescheinigung)",
            ),
            g(
                "insurance",
                &["insurance"],
                &[],
                "Primes d'assurance / Versicherungsprämien",
            ),
            g(
                "health",
                &["health"],
                &[],
                "Frais de maladie / Krankheitskosten",
            ),
            g(
                "childcare",
                &["children"],
                CHILDCARE,
                "Frais de garde / Kinderbetreuungskosten",
            ),
            g(
                "education",
                &["education"],
                &[],
                "Formation / Weiterbildung",
            ),
            g(
                "work",
                &["transport"],
                &[],
                "Frais professionnels / Berufskosten",
            ),
            g("donations", &[], DONATIONS, "Dons / Spenden"),
            g(
                "interest",
                &[],
                &[
                    "hypothèque",
                    "hypotheque",
                    "hypothek",
                    "zins",
                    "intérêts",
                    "interets",
                ],
                "Intérêts passifs / Schuldzinsen",
            ),
        ],
    },
    Country {
        code: "FR",
        regions: &[],
        groups: &[
            g("income", &["salary"], &[], "Traitements et salaires (1AJ)"),
            g(
                "pension",
                &[],
                &[
                    "per",
                    "perin",
                    "plan d'épargne retraite",
                    "epargne retraite",
                ],
                "Épargne retraite PER (6NS)",
            ),
            g("donations", &[], DONATIONS, "Dons aux œuvres (7UF / 7UD)"),
            g(
                "childcare",
                &["children"],
                CHILDCARE,
                "Frais de garde des enfants de moins de 6 ans (7GA)",
            ),
            g(
                "household_help",
                &[],
                &[
                    "cesu",
                    "emploi à domicile",
                    "aide à domicile",
                    "ménage",
                    "jardinage",
                ],
                "Emploi d'un salarié à domicile (7DB)",
            ),
            g(
                "education",
                &["education"],
                &[],
                "Frais de scolarité (7EA–7EG)",
            ),
            g("work", &["transport"], &[], "Frais réels (1AK)"),
        ],
    },
    Country {
        code: "DE",
        regions: &[],
        groups: &[
            g("income", &["salary"], &[], "Arbeitslohn (Anlage N)"),
            g(
                "work",
                &["transport", "education"],
                &[],
                "Werbungskosten (Anlage N)",
            ),
            g(
                "insurance",
                &["insurance"],
                &[],
                "Vorsorgeaufwendungen (Anlage Vorsorgeaufwand)",
            ),
            g(
                "pension",
                &[],
                &["riester", "rürup", "rurup", "basisrente"],
                "Altersvorsorgebeiträge (Anlage AV)",
            ),
            g(
                "health",
                &["health"],
                &[],
                "Außergewöhnliche Belastungen – Krankheitskosten",
            ),
            g(
                "childcare",
                &["children"],
                CHILDCARE,
                "Kinderbetreuungskosten (Anlage Kind)",
            ),
            g(
                "household_help",
                &[],
                &[
                    "handwerker",
                    "haushaltshilfe",
                    "reinigung",
                    "gärtner",
                    "hausmeister",
                ],
                "Haushaltsnahe Dienstleistungen (§ 35a EStG)",
            ),
            g("donations", &[], DONATIONS, "Sonderausgaben – Spenden"),
        ],
    },
    Country {
        code: "IT",
        regions: &[],
        groups: &[
            g(
                "income",
                &["salary"],
                &[],
                "Redditi di lavoro dipendente (CU)",
            ),
            g(
                "health",
                &["health"],
                &["farmacia"],
                "Spese sanitarie (detrazione 19%)",
            ),
            g(
                "insurance",
                &["insurance"],
                &[],
                "Premi assicurativi (vita, infortuni)",
            ),
            g(
                "pension",
                &[],
                &["fondo pensione", "previdenza complementare"],
                "Previdenza complementare",
            ),
            g(
                "interest",
                &[],
                &["mutuo", "interessi"],
                "Interessi passivi mutuo abitazione principale",
            ),
            g("education", &["education"], &[], "Spese di istruzione"),
            g("childcare", &["children"], CHILDCARE, "Asili nido"),
            g("donations", &[], DONATIONS, "Erogazioni liberali"),
        ],
    },
    Country {
        code: "ES",
        regions: &[],
        groups: &[
            g("income", &["salary"], &[], "Rendimientos del trabajo"),
            g(
                "pension",
                &[],
                &["plan de pensiones", "plan pensiones"],
                "Aportaciones a planes de pensiones",
            ),
            g("donations", &[], DONATIONS, "Donativos"),
            g("childcare", &["children"], CHILDCARE, "Gastos de guardería"),
            g(
                "education",
                &["education"],
                &[],
                "Gastos de educación (deducciones autonómicas)",
            ),
        ],
    },
    Country {
        code: "AT",
        regions: &[],
        groups: &[
            g(
                "income",
                &["salary"],
                &[],
                "Einkünfte aus nichtselbständiger Arbeit (L16)",
            ),
            g("work", &["transport", "education"], &[], "Werbungskosten"),
            g("health", &["health"], &[], "Außergewöhnliche Belastungen"),
            g(
                "childcare",
                &["children"],
                CHILDCARE,
                "Kinderbetreuungskosten",
            ),
            g("donations", &[], DONATIONS, "Sonderausgaben – Spenden"),
            g("household_help", &[], &["handwerker"], "Handwerkerbonus"),
        ],
    },
    Country {
        code: "BE",
        regions: &[],
        groups: &[
            g(
                "income",
                &["salary"],
                &[],
                "Rémunérations / Bezoldigingen (281.10)",
            ),
            g(
                "pension",
                &[],
                &["épargne pension", "epargne pension", "pensioensparen"],
                "Épargne-pension / Pensioensparen",
            ),
            g(
                "interest",
                &[],
                &[
                    "prêt hypothécaire",
                    "pret hypothecaire",
                    "hypothecaire lening",
                    "hypothèque",
                ],
                "Prêt hypothécaire / Hypothecaire lening",
            ),
            g(
                "childcare",
                &["children"],
                CHILDCARE,
                "Frais de garde / Kinderoppas",
            ),
            g(
                "household_help",
                &[],
                &["titres services", "titres-services", "dienstencheques"],
                "Titres-services / Dienstencheques",
            ),
            g("donations", &[], DONATIONS, "Libéralités / Giften"),
        ],
    },
    Country {
        code: "GB",
        regions: &[],
        groups: &[
            g("income", &["salary"], &[], "Employment income (P60)"),
            g(
                "pension",
                &[],
                &["pension", "sipp"],
                "Pension contributions (tax relief)",
            ),
            g("donations", &[], DONATIONS, "Gift Aid donations"),
            g("work", &["transport"], &[], "Employment expenses"),
        ],
    },
    Country {
        code: "US",
        regions: STATES,
        groups: &[
            g("income", &["salary"], &[], "Wages (Form W-2)"),
            g(
                "pension",
                &[],
                &["ira", "401k", "401 k", "hsa", "roth"],
                "Retirement and HSA contributions",
            ),
            g("health", &["health"], &[], "Medical expenses (Schedule A)"),
            g(
                "donations",
                &[],
                DONATIONS,
                "Charitable contributions (Schedule A)",
            ),
            g(
                "interest",
                &[],
                &["mortgage"],
                "Mortgage interest (Form 1098)",
            ),
            g(
                "taxes_paid",
                &["taxes"],
                &[],
                "State and local taxes (Schedule A)",
            ),
            g(
                "childcare",
                &["children"],
                CHILDCARE,
                "Child and dependent care (Form 2441)",
            ),
            g(
                "education",
                &["education"],
                &["tuition"],
                "Education credits (Form 1098-T)",
            ),
        ],
    },
];

/// A supported country's name, for the exports.
pub fn country_name(code: &str, lang: &str) -> &'static str {
    let fr = lang.starts_with("fr");
    match (code, fr) {
        ("CH", true) => "Suisse",
        ("CH", false) => "Switzerland",
        ("FR", _) => "France",
        ("DE", true) => "Allemagne",
        ("DE", false) => "Germany",
        ("IT", true) => "Italie",
        ("IT", false) => "Italy",
        ("ES", true) => "Espagne",
        ("ES", false) => "Spain",
        ("AT", true) => "Autriche",
        ("AT", false) => "Austria",
        ("BE", true) => "Belgique",
        ("BE", false) => "Belgium",
        ("GB", true) => "Royaume-Uni",
        ("GB", false) => "United Kingdom",
        ("US", true) => "États-Unis",
        ("US", false) => "United States",
        _ => "",
    }
}

pub fn country(code: &str) -> Option<&'static Country> {
    COUNTRIES.iter().find(|c| c.code.eq_ignore_ascii_case(code))
}

/// Lowercase words separated by single spaces, with a space on each side, so keywords match
/// whole words only.
fn words(s: &str) -> String {
    let mut out = String::from(" ");
    for w in s
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| !w.is_empty())
    {
        out.push_str(w);
        out.push(' ');
    }
    out
}

/// The group a payment belongs to: its words first, then its category. Income groups take money
/// in, the others money out.
pub fn group_of<'a>(
    groups: &'a [Group],
    text: &str,
    category: Option<&str>,
    incoming: bool,
) -> Option<&'a Group> {
    let text = words(text);
    let fits = |g: &&Group| (g.key == "income") == incoming;
    groups
        .iter()
        .filter(fits)
        .find(|g| g.keywords.iter().any(|k| text.contains(&words(k))))
        .or_else(|| {
            let c = category?;
            groups
                .iter()
                .filter(fits)
                .find(|g| g.categories.contains(&c))
        })
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TaxCountry {
    pub code: String,
    /// Canton or state codes; empty when the country has none to choose.
    pub regions: Vec<String>,
    pub groups: Vec<String>,
}

pub fn countries() -> Vec<TaxCountry> {
    COUNTRIES
        .iter()
        .map(|c| TaxCountry {
            code: c.code.into(),
            regions: c.regions.iter().map(|r| r.to_string()).collect(),
            groups: c.groups.iter().map(|g| g.key.to_string()).collect(),
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TaxReport {
    pub year: i32,
    pub country: Option<String>,
    pub region: Option<String>,
    /// Shown with the report, always.
    pub notice: String,
    pub groups: Vec<TaxGroup>,
    /// Each account's balance on December 31 (the latest stated on or before it).
    pub year_end: Vec<YearEndBalance>,
    /// Statements and receipts behind the figures.
    pub documents: Vec<TaxDocument>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TaxGroup {
    pub key: String,
    pub reference: String,
    pub totals: Vec<CurrencyTotal>,
    pub lines: Vec<TaxLine>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CurrencyTotal {
    pub currency: String,
    pub total_minor: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema, FromRow)]
pub struct TaxLine {
    pub id: Uuid,
    pub booked_on: NaiveDate,
    pub payee: String,
    pub description: String,
    /// Positive: what was paid, or received for income.
    pub amount_minor: i64,
    pub currency: String,
    pub account_name: String,
    pub document_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, ToSchema, FromRow)]
pub struct YearEndBalance {
    pub account_id: Uuid,
    pub name: String,
    pub kind: String,
    pub institution: String,
    pub iban: String,
    pub currency: String,
    pub balance_minor: Option<i64>,
    pub as_of: Option<NaiveDate>,
    pub document_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, ToSchema, FromRow)]
pub struct TaxDocument {
    pub id: Uuid,
    pub title: String,
}

#[derive(Debug, FromRow)]
struct Payment {
    id: Uuid,
    booked_on: NaiveDate,
    payee: String,
    description: String,
    amount_minor: i64,
    currency: String,
    account_name: String,
    document_id: Option<Uuid>,
    category_key: Option<String>,
    transfer: bool,
}

pub async fn settings(db: &PgPool, household_id: Uuid) -> Result<TaxSettings> {
    app_settings::household(db, household_id).await
}

pub async fn set_settings(db: &PgPool, household_id: Uuid, s: TaxSettings) -> Result<TaxSettings> {
    let s = TaxSettings {
        country: s
            .country
            .map(|c| c.trim().to_ascii_uppercase())
            .filter(|c| !c.is_empty()),
        region: s
            .region
            .map(|r| r.trim().to_ascii_uppercase())
            .filter(|r| !r.is_empty()),
    };
    app_settings::set_household(db, household_id, &s).await?;
    Ok(s)
}

/// The year's report for what the viewer sees.
pub async fn report(db: &PgPool, v: &Viewer, year: i32, lang: &str) -> Result<TaxReport> {
    let (start, end) = match (
        NaiveDate::from_ymd_opt(year, 1, 1),
        NaiveDate::from_ymd_opt(year, 12, 31),
    ) {
        (Some(s), Some(e)) if (1970..=2200).contains(&year) => (s, e),
        _ => return Err(Error::validation("year is out of range")),
    };
    let s = settings(db, v.household_id).await?;
    let profile = s.country.as_deref().and_then(country);
    let payments = sqlx::query_as::<_, Payment>(&format!(
        "SELECT t.id, t.booked_on, t.payee, t.description, t.amount_minor, t.currency,
                a.name AS account_name, t.document_id, c.key AS category_key,
                t.transfer_id IS NOT NULL AS transfer
         FROM transactions t
         JOIN accounts a ON a.id = t.account_id
         LEFT JOIN categories c ON c.id = t.category_id
         WHERE t.household_id = $1 AND t.{} AND t.booked_on BETWEEN $3 AND $4
         ORDER BY t.booked_on, t.created_at",
        crate::apps::accounts::visible_accounts(2)
    ))
    .bind(v.household_id)
    .bind(v.bind())
    .bind(start)
    .bind(end)
    .fetch_all(db)
    .await?;
    let mut groups: Vec<TaxGroup> = profile
        .map(|c| {
            c.groups
                .iter()
                .map(|g| TaxGroup {
                    key: g.key.into(),
                    reference: g.reference.into(),
                    totals: vec![],
                    lines: vec![],
                })
                .collect()
        })
        .unwrap_or_default();
    if let Some(c) = profile {
        for p in payments {
            let text = format!("{} {}", p.payee, p.description);
            let incoming = p.amount_minor > 0;
            let Some(g) = group_of(c.groups, &text, p.category_key.as_deref(), incoming) else {
                continue;
            };
            // Moving money between one's own accounts is no payment, unless its words say where
            // it went (a 3a deposit, a pension plan).
            if p.transfer && !g.keywords.iter().any(|k| words(&text).contains(&words(k))) {
                continue;
            }
            if let Some(out) = groups.iter_mut().find(|o| o.key == g.key) {
                out.lines.push(TaxLine {
                    id: p.id,
                    booked_on: p.booked_on,
                    payee: p.payee,
                    description: p.description,
                    amount_minor: p.amount_minor.abs(),
                    currency: p.currency,
                    account_name: p.account_name,
                    document_id: p.document_id,
                });
            }
        }
    }
    for g in &mut groups {
        let mut totals: BTreeMap<String, i64> = BTreeMap::new();
        for l in &g.lines {
            *totals.entry(l.currency.clone()).or_default() += l.amount_minor;
        }
        g.totals = totals
            .into_iter()
            .map(|(currency, total_minor)| CurrencyTotal {
                currency,
                total_minor,
            })
            .collect();
    }
    let year_end = sqlx::query_as::<_, YearEndBalance>(&format!(
        "SELECT a.id AS account_id, a.name, a.kind, a.institution, a.iban, a.currency,
                b.balance_minor, b.as_of, b.source_document_id AS document_id
         FROM accounts a
         LEFT JOIN LATERAL (SELECT balance_minor, as_of, source_document_id FROM account_balances
                             WHERE account_id = a.id AND as_of <= $3
                             ORDER BY as_of DESC, created_at DESC LIMIT 1) b ON true
         WHERE a.household_id = $1 AND {}
           AND (b.as_of IS NOT NULL OR a.created_at::date <= $3)
           AND (NOT a.archived OR b.as_of >= $4)
         ORDER BY a.kind = 'loan', a.created_at",
        Viewer::sql("a.owner_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind())
    .bind(end)
    .bind(start)
    .fetch_all(db)
    .await?;
    let mut ids: Vec<Uuid> = groups
        .iter()
        .flat_map(|g| g.lines.iter().filter_map(|l| l.document_id))
        .chain(year_end.iter().filter_map(|b| b.document_id))
        .collect();
    let mut seen = HashSet::new();
    ids.retain(|i| seen.insert(*i));
    let documents = sqlx::query_as::<_, TaxDocument>(&format!(
        "SELECT d.id, d.title FROM documents d
         WHERE d.household_id = $1 AND {} AND d.id = ANY($3) ORDER BY d.title",
        Viewer::sql("d.owner_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind())
    .bind(&ids)
    .fetch_all(db)
    .await?;
    Ok(TaxReport {
        year,
        country: s.country,
        region: s.region,
        notice: notice(lang).into(),
        groups,
        year_end,
        documents,
    })
}

fn fr(lang: &str) -> bool {
    lang.starts_with("fr")
}

/// A group's name for the exports.
pub fn group_label(key: &str, lang: &str) -> &'static str {
    let fr = fr(lang);
    match key {
        "income" if fr => "Revenus",
        "income" => "Income",
        "pension" if fr => "Prévoyance et retraite",
        "pension" => "Pension and retirement",
        "insurance" if fr => "Primes d'assurance",
        "insurance" => "Insurance premiums",
        "health" if fr => "Frais de santé",
        "health" => "Health costs",
        "childcare" if fr => "Garde d'enfants",
        "childcare" => "Childcare",
        "education" if fr => "Formation",
        "education" => "Education",
        "work" if fr => "Frais professionnels",
        "work" => "Work expenses",
        "household_help" if fr => "Services à domicile",
        "household_help" => "Household services",
        "donations" if fr => "Dons",
        "donations" => "Donations",
        "interest" if fr => "Intérêts d'emprunt",
        "interest" => "Loan interest",
        "taxes_paid" if fr => "Impôts payés",
        "taxes_paid" => "Taxes paid",
        _ => "",
    }
}

fn csv_field(s: &str) -> String {
    // A leading = + - @ would run as a formula in a spreadsheet.
    let s = if s.starts_with(['=', '+', '-', '@']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

fn decimal(amount_minor: i64, currency: &str) -> String {
    money::format_plain(amount_minor, currency)
        .trim_start_matches(currency)
        .trim()
        .to_string()
}

/// The report as CSV: the notice first, then one row per payment and per year-end balance.
pub fn csv(r: &TaxReport, lang: &str) -> String {
    let fr = fr(lang);
    let mut out = String::new();
    let _ = writeln!(out, "# {}", r.notice);
    let _ = writeln!(
        out,
        "{}",
        if fr {
            "section,groupe,référence,date,bénéficiaire,description,montant,devise,compte"
        } else {
            "section,group,reference,date,payee,description,amount,currency,account"
        }
    );
    for g in &r.groups {
        for l in &g.lines {
            let row = [
                "payment".to_string(),
                group_label(&g.key, lang).to_string(),
                g.reference.clone(),
                l.booked_on.to_string(),
                l.payee.clone(),
                l.description.clone(),
                decimal(l.amount_minor, &l.currency),
                l.currency.clone(),
                l.account_name.clone(),
            ];
            let _ = writeln!(
                out,
                "{}",
                row.iter()
                    .map(|f| csv_field(f))
                    .collect::<Vec<_>>()
                    .join(",")
            );
        }
    }
    for b in &r.year_end {
        let row = [
            "year_end_balance".to_string(),
            b.kind.clone(),
            b.institution.clone(),
            b.as_of.map(|d| d.to_string()).unwrap_or_default(),
            b.name.clone(),
            b.iban.clone(),
            b.balance_minor
                .map(|m| decimal(m, &b.currency))
                .unwrap_or_default(),
            b.currency.clone(),
            b.name.clone(),
        ];
        let _ = writeln!(
            out,
            "{}",
            row.iter()
                .map(|f| csv_field(f))
                .collect::<Vec<_>>()
                .join(",")
        );
    }
    out
}

/// The report as a PDF, the notice at the top and at the foot of every page.
pub fn pdf(r: &TaxReport, lang: &str, country_name: &str) -> Vec<u8> {
    let fr = fr(lang);
    let place = match &r.region {
        Some(reg) => format!("{country_name} ({reg})"),
        None => country_name.to_string(),
    };
    let title = if fr {
        format!("Année fiscale {} — {place}", r.year)
    } else {
        format!("Tax year {} — {place}", r.year)
    };
    let mut lines = vec![
        Line::new(&title).size(16.0).bold(),
        Line::new(&r.notice).bold().gap(6.0),
    ];
    for g in &r.groups {
        let total = g
            .totals
            .iter()
            .map(|t| money::format_plain(t.total_minor, &t.currency))
            .collect::<Vec<_>>()
            .join(" + ");
        lines.push(
            Line::new(group_label(&g.key, lang))
                .size(12.0)
                .bold()
                .gap(12.0)
                .right(if total.is_empty() {
                    "—".into()
                } else {
                    total
                }),
        );
        lines.push(Line::new(&g.reference).size(8.0));
        for l in &g.lines {
            let who = if l.payee.trim().is_empty() {
                &l.description
            } else {
                &l.payee
            };
            lines.push(
                Line::new(format!("{}  {who} · {}", l.booked_on, l.account_name))
                    .size(9.0)
                    .right(money::format_plain(l.amount_minor, &l.currency)),
            );
        }
    }
    lines.push(
        Line::new(if fr {
            "Soldes au 31 décembre"
        } else {
            "Balances on December 31"
        })
        .size(12.0)
        .bold()
        .gap(12.0),
    );
    for b in &r.year_end {
        let what = [b.name.as_str(), b.iban.as_str()]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" · ");
        let when = b.as_of.map(|d| format!("  ({d})")).unwrap_or_default();
        lines.push(
            Line::new(format!("{what}{when}"))
                .size(9.0)
                .right(match b.balance_minor {
                    Some(m) => money::format_plain(m, &b.currency),
                    None => "—".into(),
                }),
        );
    }
    if !r.documents.is_empty() {
        lines.push(Line::new("Documents").size(12.0).bold().gap(12.0));
        for d in &r.documents {
            lines.push(Line::new(&d.title).size(9.0));
        }
    }
    report_pdf::build(&title, &lines, &r.notice)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payments_land_in_their_country_group() {
        let ch = country("ch").unwrap();
        let g = |t: &str, c: Option<&str>, inc: bool| group_of(ch.groups, t, c, inc).map(|g| g.key);
        assert_eq!(
            g("VIAC 3a Einzahlung", Some("transfer"), false),
            Some("pension")
        );
        assert_eq!(g("Assura SA", Some("insurance"), false), Some("insurance"));
        assert_eq!(g("Don Croix-Rouge suisse", None, false), Some("donations"));
        assert_eq!(g("Employer AG", Some("salary"), true), Some("income"));
        // Whole words only: "Donner Bar" is no donation.
        assert_eq!(g("Donner Bar", Some("dining"), false), None);
        let us = country("US").unwrap();
        assert_eq!(
            group_of(us.groups, "Pirate shop", None, false).map(|g| g.key),
            None
        );
        assert_eq!(
            group_of(us.groups, "Fidelity IRA contribution", None, false).map(|g| g.key),
            Some("pension")
        );
    }

    #[test]
    fn settings_check_the_region() {
        let ok = TaxSettings {
            country: Some("CH".into()),
            region: Some("VD".into()),
        };
        assert!(ok.validate().is_ok());
        let bad = TaxSettings {
            country: Some("CH".into()),
            region: Some("CA".into()),
        };
        assert!(bad.validate().is_err());
        assert!(
            TaxSettings {
                country: Some("XX".into()),
                region: None
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn exports_carry_the_notice() {
        let r = TaxReport {
            year: 2026,
            country: Some("CH".into()),
            region: None,
            notice: notice("fr").into(),
            groups: vec![TaxGroup {
                key: "donations".into(),
                reference: "Dons / Spenden".into(),
                totals: vec![CurrencyTotal {
                    currency: "CHF".into(),
                    total_minor: 5000,
                }],
                lines: vec![TaxLine {
                    id: Uuid::nil(),
                    booked_on: NaiveDate::from_ymd_opt(2026, 5, 1).unwrap(),
                    payee: "=Croix-Rouge, Genève".into(),
                    description: String::new(),
                    amount_minor: 5000,
                    currency: "CHF".into(),
                    account_name: "PostFinance".into(),
                    document_id: None,
                }],
            }],
            year_end: vec![],
            documents: vec![],
        };
        let csv = csv(&r, "fr");
        assert!(csv.starts_with("# À titre indicatif."));
        assert!(csv.contains("\"'=Croix-Rouge, Genève\""), "{csv}");
        assert!(csv.contains(",50.00,CHF,"));
        let pdf = pdf(&r, "fr", "Suisse");
        let text = pdf_extract::extract_text_from_mem(&pdf).unwrap();
        assert!(text.contains("titre indicatif"), "{text}");
        assert!(text.contains("CHF 50.00"));
    }
}
