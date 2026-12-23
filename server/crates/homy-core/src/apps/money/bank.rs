//! Bank statements that arrive by email or as a PDF: read them, find the account by its IBAN
//! (adding one in the member's own space when it is new), import the movements and record the
//! balance the statement states. That balance is the account's balance.

use crate::ai::{self, AiDefaults};
use crate::apps::AppId;
use crate::apps::accounts::statements::{self, StatedBalance, Statement, StatementLine};
use crate::apps::accounts::{self, Account, ImportResult, ImportSource, NewAccount};
use crate::apps::documents::{self, NewDocument};
use crate::auth::AuthContext;
use crate::error::{Error, Result};
use crate::mailboxes::Parsed;
use crate::spaces::{Space, Viewer};
use crate::storage::Stores;
use crate::{money, reader};
use bytes::Bytes;
use chrono::{NaiveDate, Utc};
use homy_ai::ExtractRequest;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

/// What one statement did.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StatementReceived {
    pub account_id: Uuid,
    pub account_name: String,
    /// The account was new and was added for the statement.
    pub account_created: bool,
    pub imported: i64,
    pub duplicates: i64,
    pub balance_minor: Option<i64>,
    pub balance_as_of: Option<NaiveDate>,
    pub currency: String,
    /// The PDF, kept as a statement document.
    pub document_id: Option<Uuid>,
}

/// Is this attachment a statement file (as opposed to a PDF)?
fn is_statement_file(filename: &str, mime: &str) -> bool {
    let ext = filename
        .rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default();
    matches!(ext.as_str(), "xml" | "csv" | "ofx" | "qfx" | "txt")
        || mime.contains("xml")
        || mime == "text/csv"
        || mime.contains("ofx")
}

fn is_pdf(filename: &str, mime: &str, bytes: &[u8]) -> bool {
    mime == "application/pdf"
        || filename.to_lowercase().ends_with(".pdf")
        || bytes.starts_with(b"%PDF")
}

/// The bank of a Swiss or Liechtenstein IBAN, from its clearing number.
pub fn institution(iban: &str) -> &'static str {
    if !(iban.starts_with("CH") || iban.starts_with("LI")) || iban.len() < 9 {
        return "";
    }
    let clearing = &iban[4..9];
    match clearing {
        "09000" => "PostFinance",
        "00700" => "Zürcher Kantonalbank",
        "04835" => "UBS (Credit Suisse)",
        c if c.starts_with("002") => "UBS",
        c if c.starts_with('8') => "Raiffeisen",
        _ => "",
    }
}

/// The account the viewer sees with this IBAN, or a new one in their own space.
pub async fn account_for(
    db: &PgPool,
    v: &Viewer,
    iban: Option<&str>,
    currency: Option<&str>,
) -> Result<(Account, bool)> {
    let Some(iban) = iban.map(|i| i.split_whitespace().collect::<String>().to_uppercase()) else {
        return Err(Error::validation(
            "the statement doesn't say which account it is for",
        ));
    };
    let mine = accounts::list_accounts(db, v).await?;
    if let Some(a) = mine.into_iter().find(|a| {
        a.iban
            .split_whitespace()
            .collect::<String>()
            .eq_ignore_ascii_case(&iban)
    }) {
        return Ok((a, false));
    }
    let bank = institution(&iban);
    let tail: String = iban
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let name = if bank.is_empty() {
        format!("Account ···{tail}")
    } else {
        format!("{bank} ···{tail}")
    };
    let account = accounts::create_account(
        db,
        v,
        NewAccount {
            name,
            kind: Some("checking".into()),
            institution: bank.into(),
            iban: iban.clone(),
            currency: currency.and_then(|c| money::currency(c).ok()),
            space: Some(Space::Mine),
            ..Default::default()
        },
    )
    .await?;
    Ok((account, true))
}

// ---------------------------------------------------------------- PDF statements

/// Words that introduce the closing balance, most specific first (EN, FR, DE, IT).
const CLOSING: &[&str] = &[
    "closing balance",
    "new balance",
    "solde final",
    "nouveau solde",
    "neuer saldo",
    "schlusssaldo",
    "endsaldo",
    "saldo finale",
    "saldo al",
    "saldo per",
    "solde au",
    "kontostand",
    "balance",
    "solde",
    "saldo",
];

/// The last amount written on a line (`1'234.50`, `-12,30`, `1 234.50 CHF`).
fn last_amount(line: &str, digits: u32) -> Option<i64> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    (0..tokens.len()).rev().find_map(|i| {
        let t = tokens[i].trim_end_matches(['.', ':', ';']);
        if !t.chars().any(|c| c.is_ascii_digit()) || !t.contains(['.', ',']) {
            return None;
        }
        if statements::parse_date(t).is_some() {
            return None;
        }
        // "1 234.50": a thousands group split off by a space.
        let joined = (i > 0
            && tokens[i - 1].len() <= 3
            && tokens[i - 1].chars().all(|c| c.is_ascii_digit()))
        .then(|| format!("{}{t}", tokens[i - 1]));
        joined
            .and_then(|j| statements::parse_amount(&j, digits))
            .or_else(|| statements::parse_amount(t, digits))
    })
}

fn dates_in(line: &str) -> impl Iterator<Item = NaiveDate> + '_ {
    line.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')'))
        .filter_map(|t| statements::parse_date(t.trim_end_matches(['.', ':'])))
}

/// The closing balance a statement's text states, and its day: the date on the same line, or the
/// latest date in the text, or `fallback`.
pub fn closing_balance(text: &str, digits: u32, fallback: NaiveDate) -> Option<StatedBalance> {
    let lines: Vec<&str> = text.lines().collect();
    let latest = dates_in(text).filter(|d| *d <= fallback).max();
    for key in CLOSING {
        let Some(line) = lines.iter().rev().find(|l| l.to_lowercase().contains(key)) else {
            continue;
        };
        let Some(amount) = last_amount(line, digits) else {
            continue;
        };
        let as_of = dates_in(line).max().or(latest).unwrap_or(fallback);
        return Some(StatedBalance {
            as_of,
            amount_minor: amount,
        });
    }
    None
}

const STATEMENT_SYSTEM: &str = "You read bank account statements and notifications. Copy figures \
exactly as printed. Amounts are signed: negative for money leaving the account. The closing \
balance is the account balance at the end of the statement (or after the movement, for a \
notification); give its date. Leave a field empty when the document doesn't show it.";

fn statement_schema() -> Value {
    let s = json!({"type": "string"});
    json!({
        "type": "object",
        "properties": {
            "account_iban": s,
            "currency": {"type": "string", "description": "ISO code, e.g. CHF"},
            "closing_balance": {"type": "string", "description": "Signed amount, e.g. -12.50"},
            "closing_date": {"type": "string", "description": "YYYY-MM-DD"},
            "transactions": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "date": {"type": "string", "description": "Booking date, YYYY-MM-DD"},
                        "amount": {"type": "string", "description": "Signed amount"},
                        "description": s,
                    },
                    "required": ["date", "amount", "description"],
                    "additionalProperties": false
                }
            }
        },
        "required": ["account_iban", "currency", "closing_balance", "closing_date", "transactions"],
        "additionalProperties": false
    })
}

#[derive(Deserialize)]
struct AiLine {
    date: String,
    amount: String,
    description: String,
}

#[derive(Deserialize)]
struct AiStatement {
    account_iban: String,
    currency: String,
    closing_balance: String,
    closing_date: String,
    transactions: Vec<AiLine>,
}

/// A statement read from a PDF, with the currency when the reader found one.
pub struct PdfStatement {
    pub statement: Statement,
    pub currency: Option<String>,
}

/// Read a PDF statement: the IBAN and closing balance from its text, and with AI (when set up)
/// its movements too.
pub async fn read_pdf(
    db: &PgPool,
    ai_defaults: &AiDefaults,
    ctx: &AuthContext,
    bytes: Bytes,
    fallback_day: NaiveDate,
) -> Result<PdfStatement> {
    let text = reader::pdf_text(bytes).await;
    if text.trim().is_empty() {
        return Err(Error::validation("the PDF has no text to read"));
    }
    let mut statement = Statement {
        lines: vec![],
        balance: closing_balance(&text, 2, fallback_day),
        account: statements::find_iban(&text),
    };
    let mut currency = None;
    let mut provider = ai::provider_if_ready(db, ctx.household_id, ai_defaults).await?;
    if provider.is_some()
        && ai::blocked(db, ctx.household_id, Some(ctx.user_id), ai::UsageKind::Scan)
            .await?
            .is_some()
    {
        provider = None;
    }
    if let Some(provider) = provider {
        let request = ExtractRequest {
            system: STATEMENT_SYSTEM.into(),
            instructions: text.chars().take(40_000).collect(),
            schema: statement_schema(),
            attachments: vec![],
        };
        match provider.extract(&request).await {
            Ok(out) => {
                ai::record(
                    db,
                    ctx.household_id,
                    Some(ctx.user_id),
                    ai::UsageKind::Scan,
                    1,
                    out.usage,
                )
                .await?;
                if let Ok(a) = serde_json::from_value::<AiStatement>(out.value) {
                    merge_ai(&mut statement, &mut currency, a, fallback_day);
                }
            }
            Err(e) => tracing::warn!("statement not read with AI: {e}"),
        }
    }
    if statement.lines.is_empty() && statement.balance.is_none() {
        return Err(Error::validation(
            "no balance or movements found in the PDF",
        ));
    }
    Ok(PdfStatement {
        statement,
        currency,
    })
}

/// Take the movements from the AI's reading; the IBAN and balance only where the text gave none
/// (an IBAN must pass its check sum).
fn merge_ai(
    st: &mut Statement,
    currency: &mut Option<String>,
    a: AiStatement,
    fallback_day: NaiveDate,
) {
    *currency = money::currency(&a.currency).ok();
    let digits = currency.as_deref().map(money::currency_digits).unwrap_or(2);
    if st.account.is_none() {
        let iban = a
            .account_iban
            .split_whitespace()
            .collect::<String>()
            .to_uppercase();
        if statements::iban_valid(&iban) {
            st.account = Some(iban);
        }
    }
    if st.balance.is_none()
        && let Some(amount) = statements::parse_amount(&a.closing_balance, digits)
    {
        st.balance = Some(StatedBalance {
            as_of: statements::parse_date(&a.closing_date).unwrap_or(fallback_day),
            amount_minor: amount,
        });
    }
    st.lines = a
        .transactions
        .into_iter()
        .filter_map(|l| {
            Some(StatementLine {
                booked_on: statements::parse_date(&l.date)?,
                amount_minor: statements::parse_amount(&l.amount, digits)?,
                currency: currency.clone(),
                description: l.description.trim().chars().take(500).collect(),
                reference: String::new(),
            })
        })
        .collect();
}

/// Import a PDF statement into `account` (or the account it names when `account` is `None`),
/// keeping the PDF as a statement document in the account's space when Documents is on.
#[allow(clippy::too_many_arguments)]
pub async fn import_pdf(
    db: &PgPool,
    stores: &Stores,
    ai_defaults: &AiDefaults,
    ctx: &AuthContext,
    account: Option<Account>,
    filename: &str,
    bytes: Bytes,
    fallback_day: NaiveDate,
) -> Result<(StatementReceived, ImportResult)> {
    let v = Viewer::of(ctx);
    let pdf = read_pdf(db, ai_defaults, ctx, bytes.clone(), fallback_day).await?;
    let (account, created) = match account {
        Some(a) => (a, false),
        None => {
            account_for(
                db,
                &v,
                pdf.statement.account.as_deref(),
                pdf.currency.as_deref(),
            )
            .await?
        }
    };
    // The PDF is kept in Documents, when the member has it.
    let document_id = if ctx.apps.contains(AppId::Documents) {
        let doc = documents::upload(
            db,
            stores,
            &v,
            NewDocument {
                filename: filename.into(),
                mime: Some("application/pdf".into()),
                bytes,
                title: None,
                folder_id: None,
                tags: vec![],
                kind: Some("statement".into()),
                space: Some(Space::of(account.owner_id)),
            },
        )
        .await?;
        Some(doc.id)
    } else {
        None
    };
    let r = accounts::import_statement(
        db,
        &v,
        &account,
        "pdf",
        pdf.statement,
        ImportSource { document_id },
    )
    .await?;
    Ok((received(&account, created, &r, document_id), r))
}

fn received(
    account: &Account,
    created: bool,
    r: &ImportResult,
    document_id: Option<Uuid>,
) -> StatementReceived {
    StatementReceived {
        account_id: account.id,
        account_name: account.name.clone(),
        account_created: created,
        imported: r.imported,
        duplicates: r.duplicates,
        balance_minor: r.balance.as_ref().map(|b| b.balance_minor),
        balance_as_of: r.balance.as_ref().map(|b| b.as_of),
        currency: account.currency.clone(),
        document_id,
    }
}

/// The statements attached to a message picked up by a `bank_statements` monitor.
pub async fn from_email(
    db: &PgPool,
    stores: &Stores,
    ai_defaults: &AiDefaults,
    ctx: &AuthContext,
    msg: &Parsed,
) -> Result<Vec<StatementReceived>> {
    let v = Viewer::of(ctx);
    let day = msg
        .sent_at
        .map(|d| d.date_naive())
        .unwrap_or_else(|| Utc::now().date_naive());
    let mut out = Vec::new();
    for a in &msg.attachments {
        if is_statement_file(&a.filename, &a.mime) {
            let text = statements::decode(&a.bytes);
            let st = statements::parse(&text, 2).map_err(Error::validation)?;
            let (account, created) = account_for(db, &v, st.account.as_deref(), None).await?;
            let r = accounts::import(db, &v, account.id, &a.bytes, ImportSource::default()).await?;
            out.push(received(&account, created, &r, None));
        } else if is_pdf(&a.filename, &a.mime, &a.bytes) {
            let (got, _) = import_pdf(
                db,
                stores,
                ai_defaults,
                ctx,
                None,
                &a.filename,
                a.bytes.clone(),
                day,
            )
            .await?;
            out.push(got);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    #[test]
    fn closing_balance_in_text() {
        let text = "PostFinance AG\nKontoauszug 01.12.2026 - 31.12.2026\n\
                    IBAN CH93 0076 2011 6238 5295 7\n\
                    Saldovortrag 01.12.2026 1 000.00\n\
                    22.12.2026 Migros 45.10\n\
                    Neuer Saldo per 31.12.2026 CHF 1'954.90\n";
        let b = closing_balance(text, 2, d("2027-01-02")).unwrap();
        assert_eq!(b.amount_minor, 195490);
        assert_eq!(b.as_of, d("2026-12-31"));
        assert_eq!(
            statements::find_iban(text).as_deref(),
            Some("CH9300762011623852957")
        );

        let fr = "Avis de débit\nDate 22.12.2026\nMontant -45.10\nNouveau solde 2 954.90\n";
        let b = closing_balance(fr, 2, d("2026-12-23")).unwrap();
        assert_eq!(b.amount_minor, 295490);
        assert_eq!(b.as_of, d("2026-12-22"));

        let negative = "Closing balance -120.00 CHF\n";
        let b = closing_balance(negative, 2, d("2026-12-23")).unwrap();
        assert_eq!(b.amount_minor, -12000);
        assert_eq!(b.as_of, d("2026-12-23"));

        assert!(closing_balance("Hello, nothing here", 2, d("2026-12-23")).is_none());
    }

    #[test]
    fn swiss_banks() {
        assert_eq!(institution("CH5609000000123456789"), "PostFinance");
        assert_eq!(institution("CH9300762011623852957"), "");
        assert_eq!(institution("DE89370400440532013000"), "");
    }

    #[test]
    fn ai_reading_fills_the_gaps() {
        let mut st = Statement {
            lines: vec![],
            balance: None,
            account: None,
        };
        let mut currency = None;
        merge_ai(
            &mut st,
            &mut currency,
            AiStatement {
                account_iban: "CH93 0076 2011 6238 5295 7".into(),
                currency: "chf".into(),
                closing_balance: "-12.50".into(),
                closing_date: "2026-12-20".into(),
                transactions: vec![
                    AiLine {
                        date: "2026-12-19".into(),
                        amount: "-80.00".into(),
                        description: "Coop".into(),
                    },
                    AiLine {
                        date: "garbage".into(),
                        amount: "1".into(),
                        description: "".into(),
                    },
                ],
            },
            d("2026-12-23"),
        );
        assert_eq!(currency.as_deref(), Some("CHF"));
        assert_eq!(st.account.as_deref(), Some("CH9300762011623852957"));
        assert_eq!(st.balance.unwrap().amount_minor, -1250);
        assert_eq!(st.lines.len(), 1);
        assert_eq!(st.lines[0].amount_minor, -8000);
    }
}
