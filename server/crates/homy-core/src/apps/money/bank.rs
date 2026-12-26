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
use crate::files::FileContent;
use crate::mailboxes::Parsed;
use crate::models::Models;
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

/// The bank of an IBAN, from its bank code, for the banks Homy knows; empty otherwise (the
/// statement or the email it came with names the bank then).
pub fn institution(iban: &str) -> &'static str {
    let iban: String = iban.split_whitespace().collect::<String>().to_uppercase();
    let code = |from: usize, len: usize| iban.get(from..from + len).unwrap_or("");
    match iban.get(..2).unwrap_or("") {
        "CH" | "LI" => match code(4, 5) {
            "09000" => "PostFinance",
            "00700" => "Zürcher Kantonalbank",
            "00767" => "BCV",
            "00788" => "BCGE",
            "00790" => "Berner Kantonalbank",
            "00778" => "Luzerner Kantonalbank",
            "00770" => "Basler Kantonalbank",
            "00781" => "St.Galler Kantonalbank",
            "00761" => "Aargauische Kantonalbank",
            "00769" => "Basellandschaftliche Kantonalbank",
            "00784" => "Thurgauer Kantonalbank",
            "00774" => "Graubündner Kantonalbank",
            "00768" => "BCF",
            "08401" => "Migros Bank",
            "08440" => "Bank Cler",
            "08781" => "Swissquote",
            "06300" => "Valiant",
            c if c.starts_with("048") => "UBS (Credit Suisse)",
            c if c.starts_with("002") => "UBS",
            c if c.starts_with('8') => "Raiffeisen",
            _ => "",
        },
        "DE" => match code(4, 8) {
            "10011001" => "N26",
            "10010010" => "Postbank",
            "50010517" => "ING",
            "12030000" => "DKB",
            _ => "",
        },
        "LT" => match code(4, 5) {
            "32500" => "Revolut",
            _ => "",
        },
        "BE" => match code(4, 3) {
            "967" => "Wise",
            _ => "",
        },
        "GB" | "IE" => match code(4, 4) {
            "REVO" => "Revolut",
            "MONZ" => "Monzo",
            "SRLG" => "Starling",
            "BARC" => "Barclays",
            "HBUK" => "HSBC",
            "LOYD" => "Lloyds",
            "NWBK" => "NatWest",
            "AIBK" => "AIB",
            "BOFI" => "Bank of Ireland",
            _ => "",
        },
        "NL" => match code(4, 4) {
            "INGB" => "ING",
            "ABNA" => "ABN AMRO",
            "RABO" => "Rabobank",
            "BUNQ" => "bunq",
            "KNAB" => "Knab",
            "TRIO" => "Triodos",
            _ => "",
        },
        "FR" | "MC" => match code(4, 5) {
            "30004" => "BNP Paribas",
            "30003" => "Société Générale",
            "30002" => "LCL",
            "20041" => "La Banque Postale",
            _ => "",
        },
        "ES" => match code(4, 4) {
            "2100" => "CaixaBank",
            "0049" => "Santander",
            "0182" => "BBVA",
            _ => "",
        },
        "IT" => match code(5, 5) {
            "03069" => "Intesa Sanpaolo",
            "02008" => "UniCredit",
            _ => "",
        },
        _ => "",
    }
}

/// The bank an email comes from, by its sender: the display name, or else the domain
/// (`"UBS Switzerland" <noreply@ubs.com>` → `UBS Switzerland`, `alerts@revolut.com` → `Revolut`).
pub fn sender_bank(sender: &str) -> Option<String> {
    let sender = sender.trim();
    let (name, address) = match sender.rsplit_once('<') {
        Some((n, a)) => (n.trim().trim_matches('"').trim(), a.trim_end_matches('>')),
        None if sender.contains('@') => ("", sender),
        None => (sender, ""),
    };
    let generic = [
        "no-reply",
        "noreply",
        "notifications",
        "alerts",
        "info",
        "service",
    ];
    if !name.is_empty() && !generic.iter().any(|g| name.eq_ignore_ascii_case(g)) {
        return Some(name.chars().take(80).collect());
    }
    let domain = address.rsplit_once('@')?.1;
    let parts: Vec<&str> = domain.split('.').collect();
    let label = parts.get(parts.len().checked_sub(2)?)?;
    let mut c = label.chars();
    let first = c.next()?;
    Some(first.to_uppercase().chain(c).collect())
}

/// An account identifier as written on a statement, compared without spaces or dashes. A
/// masked number (`**** 1234`, `XXXX-1234`) keeps only its visible digits.
fn ident_key(ident: &str) -> String {
    let masked = ident.contains(['*', '•', '·', '…']) || ident.to_uppercase().contains("XXX");
    let key: String = ident
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_uppercase();
    if masked {
        key.chars().filter(char::is_ascii_digit).collect::<String>()
    } else {
        key
    }
}

/// The account the viewer sees with this IBAN or account number, or a new one in their own
/// space. A masked number (a card's last digits) matches the one account ending with them, of
/// the same bank when it is known. Without any number, the bank alone picks its only account.
pub async fn account_for(
    db: &PgPool,
    v: &Viewer,
    ident: Option<&str>,
    currency: Option<&str>,
    bank: Option<&str>,
) -> Result<(Account, bool)> {
    let mine: Vec<Account> = accounts::list_accounts(db, v)
        .await?
        .into_iter()
        .filter(|a| !a.archived)
        .collect();
    let bank = bank.map(str::trim).filter(|b| !b.is_empty());
    let same_bank = |a: &Account| {
        bank.is_none_or(|b| a.institution.is_empty() || a.institution.eq_ignore_ascii_case(b))
    };
    let key = ident.map(ident_key).filter(|k| k.len() >= 4);
    let Some(key) = key else {
        let of_bank: Vec<&Account> = mine
            .iter()
            .filter(|a| bank.is_some_and(|b| a.institution.eq_ignore_ascii_case(b)))
            .collect();
        match (of_bank.as_slice(), bank) {
            ([only], _) => return Ok(((*only).clone(), false)),
            // The first statement of a bank that writes no account number (some apps' CSV
            // exports): its account, named after the bank. Later ones find it by the bank.
            ([], Some(b)) => {
                let account = accounts::create_account(
                    db,
                    v,
                    NewAccount {
                        name: b.chars().take(80).collect(),
                        kind: Some("checking".into()),
                        institution: b.chars().take(80).collect(),
                        currency: currency.and_then(|c| money::currency(c).ok()),
                        space: Some(Space::Mine),
                        ..Default::default()
                    },
                )
                .await?;
                return Ok((account, true));
            }
            _ => {
                return Err(Error::validation(
                    "the statement doesn't say which account it is for",
                ));
            }
        }
    };
    if let Some(a) = mine.iter().find(|a| ident_key(&a.iban) == key) {
        return Ok((a.clone(), false));
    }
    if !statements::iban_valid(&key) {
        let tail = &key[key.len() - 4..];
        let ending: Vec<&Account> = mine
            .iter()
            .filter(|a| {
                let k = ident_key(&a.iban);
                k.len() >= 4 && k.ends_with(tail) && same_bank(a)
            })
            .collect();
        if let [only] = ending.as_slice() {
            return Ok(((*only).clone(), false));
        }
    }
    let known = institution(&key);
    let bank_name = if known.is_empty() {
        bank.unwrap_or("").to_string()
    } else {
        known.to_string()
    };
    let tail = &key[key.len() - 4..];
    let name = if bank_name.is_empty() {
        format!("Account ···{tail}")
    } else {
        format!("{bank_name} ···{tail}")
    };
    let account = accounts::create_account(
        db,
        v,
        NewAccount {
            name,
            kind: Some("checking".into()),
            institution: bank_name,
            iban: key.clone(),
            currency: currency.and_then(|c| money::currency(c).ok()),
            space: Some(Space::Mine),
            ..Default::default()
        },
    )
    .await?;
    Ok((account, true))
}

// ---------------------------------------------------------------- PDF statements

/// Words that introduce the closing balance, most specific first (EN, FR, DE, IT, ES, NL, PT).
const CLOSING: &[&str] = &[
    "closing balance",
    "closing book balance",
    "ending balance",
    "new balance",
    "balance carried forward",
    "solde de clôture",
    "saldo de cierre",
    "saldo final",
    "eindsaldo",
    "nieuw saldo",
    "saldo contabile",
    "saldo actual",
    "saldo atual",
    "current balance",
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
            "account_number": {"type": "string", "description": "The account or card number when there is no IBAN, as printed (masked digits included)"},
            "bank_name": {"type": "string", "description": "The bank or card issuer"},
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
        "required": ["account_iban", "account_number", "bank_name", "currency", "closing_balance", "closing_date", "transactions"],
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
    #[serde(default)]
    account_number: String,
    #[serde(default)]
    bank_name: String,
    currency: String,
    closing_balance: String,
    closing_date: String,
    transactions: Vec<AiLine>,
}

/// A statement read from a PDF, with the currency when the reader found one.
pub struct PdfStatement {
    pub statement: Statement,
    pub currency: Option<String>,
    /// The bank, as the statement names it.
    pub bank: Option<String>,
}

/// The text of a statement PDF. With `models` (in a job) a scan without a text layer is read
/// by the household's local text recognition, the same as Documents; without, only the text
/// layer counts.
async fn statement_text(
    db: &PgPool,
    ai_defaults: &AiDefaults,
    models: Option<&Models>,
    ctx: &AuthContext,
    bytes: Bytes,
) -> String {
    if let Some(models) = models {
        let r = reader::Reader {
            db,
            defaults: ai_defaults,
            models,
            household_id: ctx.household_id,
            uploader: Some(ctx.user_id),
        };
        let file = FileContent {
            bytes: bytes.clone(),
            mime: "application/pdf".into(),
            filename: "statement.pdf".into(),
        };
        match r.read(file, reader::Options::default()).await {
            Ok(reading) => return reading.text(),
            Err(e) => tracing::warn!("statement not read: {e}"),
        }
    }
    reader::pdf_text(bytes).await
}

/// Read a PDF statement: the IBAN and closing balance from its text, and with AI (when set up)
/// its movements too.
pub async fn read_pdf(
    db: &PgPool,
    ai_defaults: &AiDefaults,
    models: Option<&Models>,
    ctx: &AuthContext,
    bytes: Bytes,
    fallback_day: NaiveDate,
) -> Result<PdfStatement> {
    let text = statement_text(db, ai_defaults, models, ctx, bytes).await;
    if text.trim().is_empty() {
        return Err(Error::validation(if models.is_some() {
            "the PDF has no text to read; turn on text recognition in Settings → AI to read scans"
        } else {
            "the PDF has no text to read; a scanned statement is read when it arrives by email"
        }));
    }
    let mut statement = Statement {
        lines: vec![],
        balance: closing_balance(&text, 2, fallback_day),
        account: statements::find_iban(&text),
    };
    let mut currency = None;
    let mut bank = None;
    let mut provider = ai::provider_if_ready(
        db,
        ctx.household_id,
        ai_defaults,
        models,
        ai::Capability::DocumentReading,
    )
    .await?;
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
                    bank = Some(a.bank_name.trim().to_string()).filter(|b| !b.is_empty());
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
        bank,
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
        } else if a
            .account_number
            .chars()
            .filter(char::is_ascii_digit)
            .count()
            >= 4
        {
            st.account = Some(a.account_number.trim().to_string());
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
    models: Option<&Models>,
    ctx: &AuthContext,
    account: Option<Account>,
    filename: &str,
    bytes: Bytes,
    fallback_day: NaiveDate,
    sender_bank: Option<&str>,
) -> Result<(StatementReceived, ImportResult)> {
    let v = Viewer::of(ctx);
    let pdf = read_pdf(db, ai_defaults, models, ctx, bytes.clone(), fallback_day).await?;
    let (account, created) = match account {
        Some(a) => (a, false),
        None => {
            account_for(
                db,
                &v,
                pdf.statement.account.as_deref(),
                pdf.currency.as_deref(),
                pdf.bank.as_deref().or(sender_bank),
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
                space: Some(Space::Id(account.space_id)),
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
    models: Option<&Models>,
    ctx: &AuthContext,
    msg: &Parsed,
) -> Result<Vec<StatementReceived>> {
    let v = Viewer::of(ctx);
    let bank = sender_bank(&msg.sender);
    let day = msg
        .sent_at
        .map(|d| d.date_naive())
        .unwrap_or_else(|| Utc::now().date_naive());
    let mut out = Vec::new();
    for a in &msg.attachments {
        if is_statement_file(&a.filename, &a.mime) {
            let text = statements::decode(&a.bytes);
            let st = statements::parse(&text, 2).map_err(Error::validation)?;
            let (account, created) = account_for(
                db,
                &v,
                st.account.as_deref(),
                st.lines.iter().find_map(|l| l.currency.as_deref()),
                bank.as_deref(),
            )
            .await?;
            let r = accounts::import(db, &v, account.id, &a.bytes, ImportSource::default()).await?;
            out.push(received(&account, created, &r, None));
        } else if is_pdf(&a.filename, &a.mime, &a.bytes) {
            let (got, _) = import_pdf(
                db,
                stores,
                ai_defaults,
                models,
                ctx,
                None,
                &a.filename,
                a.bytes.clone(),
                day,
                bank.as_deref(),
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

        let us = "Statement period Dec 1 - Dec 31, 2026\nBeginning balance $1,000.00\n\
                  Ending balance on 12/31/2026 $1,234.56\n";
        let b = closing_balance(us, 2, d("2027-01-02")).unwrap();
        assert_eq!(b.amount_minor, 123456);
        assert_eq!(b.as_of, d("2026-12-31"));
        let es = "Extracto 31/12/2026\nSaldo final 2.345,67 EUR\n";
        assert_eq!(
            closing_balance(es, 2, d("2027-01-02"))
                .unwrap()
                .amount_minor,
            234567
        );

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
        assert_eq!(institution("CH12 0840 1000 0123 4567 8"), "Migros Bank");
        assert_eq!(institution("LT603250012345678901"), "Revolut");
        assert_eq!(institution("GB33REVO00996912345678"), "Revolut");
        assert_eq!(institution("NL91INGB0417164300"), "ING");
        assert_eq!(institution("DE12100110012345678901"), "N26");
    }

    #[test]
    fn bank_from_sender() {
        assert_eq!(
            sender_bank("\"UBS Switzerland\" <noreply@ubs.com>").as_deref(),
            Some("UBS Switzerland")
        );
        assert_eq!(
            sender_bank("alerts@revolut.com").as_deref(),
            Some("Revolut")
        );
        assert_eq!(
            sender_bank("notifications <no-reply@mail.wise.com>").as_deref(),
            Some("Wise")
        );
        assert_eq!(sender_bank(""), None);
    }

    #[test]
    fn masked_numbers() {
        assert_eq!(ident_key("**** **** **** 1234"), "1234");
        assert_eq!(ident_key("XXXX-XXXX-5678"), "5678");
        assert_eq!(
            ident_key("CH93 0076 2011 6238 5295 7"),
            "CH9300762011623852957"
        );
        assert_eq!(ident_key("12-3456-78"), "12345678");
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
                account_number: String::new(),
                bank_name: "PostFinance".into(),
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
