//! Bank statement parsing: ISO 20022 camt.053/052/054, OFX and CSV. Pure functions, no I/O.

use chrono::NaiveDate;

/// One booked line from a statement. `amount_minor` is negative for money going out.
#[derive(Debug, Clone, PartialEq)]
pub struct StatementLine {
    pub booked_on: NaiveDate,
    pub amount_minor: i64,
    /// Currency on the line, when the format carries it.
    pub currency: Option<String>,
    pub description: String,
    /// Bank reference (FITID, AcctSvcrRef), when available.
    pub reference: String,
}

/// The balance a statement states at the end of a day: the truth for the account's balance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatedBalance {
    pub as_of: NaiveDate,
    pub amount_minor: i64,
}

/// What a statement file holds: its lines, and the closing balance and account when stated.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Statement {
    pub lines: Vec<StatementLine>,
    pub balance: Option<StatedBalance>,
    /// IBAN (or account number) of the account, without spaces.
    pub account: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// ISO 20022 camt.053 (statement), camt.052 (report) or camt.054 (notification).
    Camt,
    Ofx,
    Csv,
}

pub fn detect(text: &str) -> Format {
    let head: String = text
        .chars()
        .take(4000)
        .collect::<String>()
        .to_ascii_uppercase();
    if head.contains("BKTOCSTMR") || head.contains("CAMT.05") {
        Format::Camt
    } else if head.contains("<OFX>") || head.contains("OFXHEADER") {
        Format::Ofx
    } else {
        Format::Csv
    }
}

/// Parse a statement of any supported format. `digits` is the account currency's minor digits.
/// Fails when the file has neither lines nor a closing balance.
pub fn parse(text: &str, digits: u32) -> Result<Statement, String> {
    let text = text.trim_start_matches('\u{feff}');
    match detect(text) {
        Format::Camt => parse_camt(text, digits),
        Format::Ofx => parse_ofx(text, digits),
        Format::Csv => parse_csv(text, digits).map(|lines| Statement {
            lines,
            balance: None,
            // Bank exports put the account in a preamble.
            account: find_iban(&text.chars().take(3000).collect::<String>()),
        }),
    }
}

/// The IBAN length of the countries Homy households are most likely in.
fn iban_length(country: &str) -> Option<usize> {
    Some(match country {
        "CH" | "LI" => 21,
        "DE" | "GB" | "IE" => 22,
        "FR" | "IT" | "MC" => 27,
        "AT" | "LU" => 20,
        "BE" => 16,
        "NL" => 18,
        "ES" | "SE" => 24,
        "PT" => 25,
        "DK" | "FI" => 18,
        "NO" => 15,
        _ => return None,
    })
}

/// Whether `iban` (upper case, no spaces) has a valid ISO 13616 check sum.
pub fn iban_valid(iban: &str) -> bool {
    let b = iban.as_bytes();
    if !(15..=34).contains(&b.len())
        || iban_length(&iban[..2.min(iban.len())]).is_some_and(|n| n != b.len())
        || !b[..2].iter().all(u8::is_ascii_uppercase)
        || !b[2..4].iter().all(u8::is_ascii_digit)
        || !b.iter().all(u8::is_ascii_alphanumeric)
    {
        return false;
    }
    let mut rem: u32 = 0;
    for c in iban[4..].chars().chain(iban[..4].chars()) {
        let v = c.to_digit(36).unwrap_or(0);
        rem = if v >= 10 {
            (rem * 100 + v) % 97
        } else {
            (rem * 10 + v) % 97
        };
    }
    rem == 1
}

/// The first valid IBAN in a text, written with or without spaces, without spaces.
pub fn find_iban(text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    for start in 0..chars.len().saturating_sub(4) {
        let head = &chars[start..start + 4];
        if !(head[0].is_ascii_uppercase()
            && head[1].is_ascii_uppercase()
            && head[2].is_ascii_digit()
            && head[3].is_ascii_digit())
            || (start > 0 && chars[start - 1].is_ascii_alphanumeric())
        {
            continue;
        }
        // Gather up to 34 letters and digits, allowing single spaces between groups.
        let mut found = String::new();
        let mut best = None;
        let mut i = start;
        while i < chars.len() && found.len() < 34 {
            let c = chars[i];
            if c.is_ascii_alphanumeric() {
                found.push(c.to_ascii_uppercase());
                if iban_valid(&found) {
                    best = Some(found.clone());
                }
            } else if !(c == ' ' && i + 1 < chars.len() && chars[i + 1].is_ascii_alphanumeric()) {
                break;
            }
            i += 1;
        }
        if best.is_some() {
            return best;
        }
    }
    None
}

/// Decode bytes as UTF-8, falling back to Windows-1252 (common for bank CSV exports).
pub fn decode(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes
            .iter()
            .map(|&b| match b {
                0x80 => '€',
                0x92 => '’',
                0x96 => '–',
                _ => b as char, // Latin-1 for the rest
            })
            .collect(),
    }
}

// ---------------------------------------------------------------- numbers & dates

/// Parse a signed amount like `-1'234.50`, `1.234,50`, `(12.00)`, `12.00-` into minor units.
pub fn parse_amount(text: &str, digits: u32) -> Option<i64> {
    let mut s: String = text
        .trim()
        .chars()
        .filter(|c| !matches!(c, '\'' | ' ' | '\u{a0}' | '\u{202f}' | '’' | '+'))
        .map(|c| if matches!(c, '−' | '–') { '-' } else { c })
        .collect();
    // Strip currency codes/symbols around the number.
    s = s
        .trim_matches(|c: char| c.is_alphabetic() || matches!(c, '€' | '$' | '£'))
        .to_string();
    let mut negative = false;
    if s.starts_with('(') && s.ends_with(')') {
        negative = true;
        s = s[1..s.len() - 1].to_string();
    }
    if let Some(rest) = s.strip_prefix('-') {
        negative = !negative;
        s = rest.to_string();
    } else if let Some(rest) = s.strip_suffix('-') {
        negative = !negative;
        s = rest.to_string();
    }
    // "-$12.50", "-CHF 3.00": the symbol after the sign.
    s = s
        .trim_matches(|c: char| c.is_alphabetic() || matches!(c, '€' | '$' | '£'))
        .to_string();
    if s.is_empty()
        || !s
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == ',')
    {
        return None;
    }
    let last = s.rfind(['.', ',']);
    let (int, frac) = match last {
        Some(i) => {
            let frac = &s[i + 1..];
            let sep = s.as_bytes()[i];
            let seps_of_kind = s.bytes().filter(|b| *b == sep).count();
            // "1,234" or "1.234.567" with 2-digit currencies: thousands separators, not decimals.
            if (frac.len() == 3 && digits != 3) || seps_of_kind > 1 {
                (s.replace(['.', ','], ""), String::new())
            } else {
                (s[..i].replace(['.', ','], ""), frac.to_string())
            }
        }
        None => (s.clone(), String::new()),
    };
    if frac.len() > digits as usize || int.is_empty() && frac.is_empty() {
        return None;
    }
    let int: i64 = if int.is_empty() { 0 } else { int.parse().ok()? };
    let frac: i64 = if digits == 0 {
        0
    } else {
        format!("{frac:0<width$}", width = digits as usize)
            .parse()
            .ok()?
    };
    let v = int.checked_mul(10_i64.pow(digits))?.checked_add(frac)?;
    Some(if negative { -v } else { v })
}

/// Parse a date in the formats banks use: ISO, `DD.MM.YYYY`, `DD/MM/YYYY`, `DD-MM-YYYY`,
/// two-digit years, `YYYYMMDD` and ISO timestamps.
pub fn parse_date(text: &str) -> Option<NaiveDate> {
    parse_date_in(text, false)
}

/// Month names, as banks write them ("31 Dec 2026", "Dec 31, 2026", "31 December 2026").
fn named_date(t: &str) -> Option<NaiveDate> {
    let t = t.trim().trim_end_matches('.');
    if !t.chars().any(|c| c.is_ascii_alphabetic()) || !t.contains(' ') {
        return None;
    }
    let t = t.replace(',', "");
    [
        "%d %b %Y",
        "%d %B %Y",
        "%b %d %Y",
        "%B %d %Y",
        "%d. %b %Y",
        "%d. %B %Y",
    ]
    .iter()
    .find_map(|f| NaiveDate::parse_from_str(&t, f).ok())
}

/// A date; `month_first` reads `12/31/2026`-style dates when both readings are possible.
/// When only one reading is a valid date it is taken.
pub fn parse_date_in(text: &str, month_first: bool) -> Option<NaiveDate> {
    if let Some(d) = named_date(text) {
        return Some(d);
    }
    let t = text.trim();
    let t = t.split(['T', ' ']).next().unwrap_or(t);
    if t.len() >= 8 && t[..8].chars().all(|c| c.is_ascii_digit()) {
        return NaiveDate::parse_from_str(&t[..8], "%Y%m%d").ok();
    }
    let parts: Vec<&str> = t.split(['.', '/', '-']).collect();
    if parts.len() != 3
        || !parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    let n: Vec<i32> = parts.iter().map(|p| p.parse().unwrap_or(0)).collect();
    let (y, m, d) = if parts[0].len() == 4 {
        (n[0], n[1], n[2])
    } else {
        let y = if parts[2].len() == 2 {
            2000 + n[2]
        } else {
            n[2]
        };
        if month_first || n[1] > 12 {
            (y, n[0], n[1])
        } else {
            (y, n[1], n[0])
        }
    };
    NaiveDate::from_ymd_opt(y, m as u32, d as u32)
}

/// Whether a column of dates is written month first (`12/31/2026`): some day is above 12.
fn month_first(dates: &[&str]) -> bool {
    let mut mdy = false;
    for d in dates {
        let parts: Vec<&str> = d.trim().split(['.', '/', '-']).collect();
        if parts.len() == 3 && parts[0].len() <= 2 {
            let a: u32 = parts[0].parse().unwrap_or(0);
            let b: u32 = parts[1].parse().unwrap_or(0);
            if a > 12 {
                return false;
            }
            if b > 12 {
                mdy = true;
            }
        }
    }
    mdy
}

// ---------------------------------------------------------------- camt.053

fn child<'a, 'i>(n: roxmltree::Node<'a, 'i>, name: &str) -> Option<roxmltree::Node<'a, 'i>> {
    n.children()
        .find(|c| c.is_element() && c.tag_name().name() == name)
}

fn path<'a, 'i>(n: roxmltree::Node<'a, 'i>, names: &[&str]) -> Option<roxmltree::Node<'a, 'i>> {
    let mut cur = n;
    for name in names {
        cur = child(cur, name)?;
    }
    Some(cur)
}

fn text_at(n: roxmltree::Node, names: &[&str]) -> Option<String> {
    path(n, names)
        .and_then(|n| n.text())
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
}

/// The closing balance of a camt statement or report: the latest `CLBD` (booked) balance, or
/// failing that the latest `CLAV` (available) one.
fn camt_balance(doc: &roxmltree::Document, digits: u32) -> Option<StatedBalance> {
    let mut found: Vec<(u8, StatedBalance)> = Vec::new();
    for bal in doc
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "Bal")
    {
        let code = text_at(bal, &["Tp", "CdOrPrtry", "Cd"]).unwrap_or_default();
        let rank = match code.as_str() {
            "CLBD" => 0,
            "CLAV" => 1,
            _ => continue,
        };
        let Some(mut amount) = child(bal, "Amt")
            .and_then(|a| a.text())
            .and_then(|t| parse_amount(t, digits))
        else {
            continue;
        };
        if text_at(bal, &["CdtDbtInd"]).as_deref() == Some("DBIT") {
            amount = -amount.abs();
        }
        let Some(as_of) = text_at(bal, &["Dt", "Dt"])
            .or_else(|| text_at(bal, &["Dt", "DtTm"]))
            .and_then(|d| parse_date(&d))
        else {
            continue;
        };
        found.push((
            rank,
            StatedBalance {
                as_of,
                amount_minor: amount,
            },
        ));
    }
    let best = found.iter().map(|(r, _)| *r).min()?;
    found
        .into_iter()
        .filter(|(r, _)| *r == best)
        .map(|(_, b)| b)
        .max_by_key(|b| b.as_of)
}

/// Parse an ISO 20022 camt.053 statement, camt.052 report or camt.054 notification.
pub fn parse_camt(text: &str, digits: u32) -> Result<Statement, String> {
    let doc = roxmltree::Document::parse(text).map_err(|e| format!("invalid camt XML: {e}"))?;
    let account = doc
        .descendants()
        .find(|n| n.is_element() && n.tag_name().name() == "Acct")
        .and_then(|a| text_at(a, &["Id", "IBAN"]).or_else(|| text_at(a, &["Id", "Othr", "Id"])))
        .map(|a| a.split_whitespace().collect::<String>().to_uppercase());
    let balance = camt_balance(&doc, digits);
    let mut out = Vec::new();
    for entry in doc
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "Ntry")
    {
        let Some(amt) = child(entry, "Amt") else {
            continue;
        };
        let Some(mut amount) = amt.text().and_then(|t| parse_amount(t, digits)) else {
            continue;
        };
        if text_at(entry, &["CdtDbtInd"]).as_deref() == Some("DBIT") {
            amount = -amount.abs();
        }
        let date = text_at(entry, &["BookgDt", "Dt"])
            .or_else(|| text_at(entry, &["BookgDt", "DtTm"]))
            .or_else(|| text_at(entry, &["ValDt", "Dt"]))
            .and_then(|d| parse_date(&d));
        let Some(booked_on) = date else { continue };
        let tx = path(entry, &["NtryDtls", "TxDtls"]);
        let party = tx.and_then(|tx| {
            let side = if amount < 0 { "Cdtr" } else { "Dbtr" };
            text_at(tx, &["RltdPties", side, "Nm"])
                .or_else(|| text_at(tx, &["RltdPties", side, "Pty", "Nm"]))
        });
        let remittance = tx.and_then(|tx| text_at(tx, &["RmtInf", "Ustrd"]));
        let info = text_at(entry, &["AddtlNtryInf"]);
        let description = [party, info, remittance]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
        out.push(StatementLine {
            booked_on,
            amount_minor: amount,
            currency: amt.attribute("Ccy").map(str::to_string),
            description,
            reference: text_at(entry, &["AcctSvcrRef"])
                .or_else(|| tx.and_then(|tx| text_at(tx, &["Refs", "AcctSvcrRef"])))
                .unwrap_or_default(),
        });
    }
    if out.is_empty() && balance.is_none() {
        return Err("no entries or balance found in the camt file".into());
    }
    Ok(Statement {
        lines: out,
        balance,
        account,
    })
}

// ---------------------------------------------------------------- OFX

/// Value of an OFX tag inside a block; works for SGML (unclosed) and XML tags.
fn ofx_tag(block: &str, tag: &str) -> Option<String> {
    let upper = block.to_ascii_uppercase();
    let open = format!("<{tag}>");
    let start = upper.find(&open)? + open.len();
    let rest = &block[start..];
    let end = rest.find('<').unwrap_or(rest.len());
    let v = rest[..end].trim();
    (!v.is_empty()).then(|| decode_entities(v))
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&apos;", "'")
        .replace("&quot;", "\"")
}

/// The `LEDGERBAL` block of an OFX file: the booked balance and its date.
fn ofx_balance(text: &str, digits: u32) -> Option<StatedBalance> {
    let upper = text.to_ascii_uppercase();
    let start = upper.find("<LEDGERBAL>")?;
    let end = upper[start..]
        .find("</LEDGERBAL>")
        .map(|e| start + e)
        .unwrap_or(text.len());
    let block = &text[start..end];
    Some(StatedBalance {
        amount_minor: ofx_tag(block, "BALAMT").and_then(|a| parse_amount(&a, digits))?,
        as_of: ofx_tag(block, "DTASOF").and_then(|d| parse_date(&d))?,
    })
}

pub fn parse_ofx(text: &str, digits: u32) -> Result<Statement, String> {
    let upper = text.to_ascii_uppercase();
    let currency = ofx_tag(text, "CURDEF");
    let balance = ofx_balance(text, digits);
    let account =
        ofx_tag(text, "ACCTID").map(|a| a.split_whitespace().collect::<String>().to_uppercase());
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(i) = upper[pos..].find("<STMTTRN>") {
        let start = pos + i;
        let end = upper[start..]
            .find("</STMTTRN>")
            .map(|e| start + e)
            .unwrap_or_else(|| {
                upper[start + 9..]
                    .find("<STMTTRN>")
                    .map(|e| start + 9 + e)
                    .unwrap_or(text.len())
            });
        let block = &text[start..end];
        pos = end.max(start + 9);
        let (Some(date), Some(amount)) = (
            ofx_tag(block, "DTPOSTED").and_then(|d| parse_date(&d)),
            ofx_tag(block, "TRNAMT").and_then(|a| parse_amount(&a, digits)),
        ) else {
            continue;
        };
        let name = ofx_tag(block, "NAME");
        let memo = ofx_tag(block, "MEMO");
        let description = match (name, memo) {
            (Some(n), Some(m)) if !m.eq_ignore_ascii_case(&n) => format!("{n} · {m}"),
            (Some(n), _) => n,
            (None, Some(m)) => m,
            (None, None) => String::new(),
        };
        out.push(StatementLine {
            booked_on: date,
            amount_minor: amount,
            currency: currency.clone(),
            description,
            reference: ofx_tag(block, "FITID").unwrap_or_default(),
        });
    }
    if out.is_empty() && balance.is_none() {
        return Err("no transactions or balance found in the OFX file".into());
    }
    Ok(Statement {
        lines: out,
        balance,
        account,
    })
}

// ---------------------------------------------------------------- CSV

const DATE_HEADERS: &[&str] = &[
    "date",
    "booking date",
    "booked",
    "transaction date",
    "datum",
    "buchungsdatum",
    "buchungstag",
    "date de comptabilisation",
    "date comptable",
    "date d'opération",
    "date opération",
    "data",
    "data di registrazione",
    "valuta",
    "value date",
    "date valeur",
    "valutadatum",
    "started date",
    "completed date",
    "posting date",
    "post date",
    "date posted",
    "trans. date",
    "fecha",
    "fecha operación",
    "fecha valor",
    "boekdatum",
    "transactiedatum",
    "data operazione",
    "data contabile",
    "data valuta",
    "data do movimento",
    "data movimento",
    "data mov.",
];
const AMOUNT_HEADERS: &[&str] = &[
    "amount",
    "betrag",
    "montant",
    "importo",
    "transaction amount",
    "amount (chf)",
    "betrag (chf)",
    "importe",
    "bedrag",
    "valor",
    "umsatz",
    "kwota",
];
const DEBIT_HEADERS: &[&str] = &[
    "debit",
    "débit",
    "belastung",
    "soll",
    "addebito",
    "withdrawal",
    "money out",
    "out",
    "paid out",
    "debit amount",
    "withdrawals",
    "cargo",
    "debe",
    "ausgang",
    "uscite",
];
const CREDIT_HEADERS: &[&str] = &[
    "credit",
    "crédit",
    "gutschrift",
    "haben",
    "accredito",
    "deposit",
    "money in",
    "in",
    "paid in",
    "credit amount",
    "deposits",
    "abono",
    "haber",
    "eingang",
    "entrate",
];
const TEXT_HEADERS: &[&str] = &[
    "description",
    "text",
    "buchungstext",
    "libellé",
    "libelle",
    "details",
    "détails",
    "payee",
    "beschreibung",
    "verwendungszweck",
    "avis",
    "descrizione",
    "merchant",
    "name",
    "booking text",
    "mitteilungen",
    "communication",
    "texte",
    "concepto",
    "descripción",
    "omschrijving",
    "naam / omschrijving",
    "mededelingen",
    "counterparty",
    "beneficiary",
    "causale",
    "memo",
    "descrição",
];
/// A column saying which way an unsigned amount goes ("Af Bij", "Debit/Credit", "S/H").
const DIRECTION_HEADERS: &[&str] = &[
    "af bij",
    "af/bij",
    "debit/credit",
    "credit/debit",
    "cr/dr",
    "dr/cr",
    "soll/haben",
    "s/h",
    "d/c",
    "c/d",
];
const OUTGOING: &[&str] = &["af", "debit", "dr", "d", "s", "soll", "débit", "out", "db"];
/// A column with the state of a card payment; failed or reverted ones never moved money.
const STATE_HEADERS: &[&str] = &["state", "status"];
const NOT_BOOKED: &[&str] = &["reverted", "declined", "failed", "cancelled", "canceled"];
const CURRENCY_HEADERS: &[&str] = &["currency", "währung", "devise", "valuta (currency)", "ccy"];

fn norm_header(h: &str) -> String {
    h.trim().trim_matches('"').trim().to_lowercase()
}

fn find_col(headers: &[String], names: &[&str]) -> Option<usize> {
    // Exact match first, then "starts with" (e.g. "Betrag (CHF)", "Date de valeur").
    headers
        .iter()
        .position(|h| names.contains(&h.as_str()))
        .or_else(|| {
            headers
                .iter()
                .position(|h| names.iter().any(|n| n.len() > 3 && h.starts_with(n)))
        })
}

fn sniff_delimiter(text: &str) -> u8 {
    let lines: Vec<&str> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .take(20)
        .collect();
    let mut best = (b',', 0usize);
    for d in *b";,\t|" {
        let counts: Vec<usize> = lines
            .iter()
            .map(|l| l.bytes().filter(|b| *b == d).count())
            .collect();
        let Some(&mode) = counts
            .iter()
            .max_by_key(|c| counts.iter().filter(|x| x == c).count())
        else {
            continue;
        };
        let consistent = counts.iter().filter(|c| **c == mode).count();
        let score = if mode == 0 {
            0
        } else {
            consistent * 100 + mode
        };
        if score > best.1 {
            best = (d, score);
        }
    }
    best.0
}

fn cell(row: &[String], i: usize) -> &str {
    row.get(i).map(String::as_str).unwrap_or("")
}

pub fn parse_csv(text: &str, digits: u32) -> Result<Vec<StatementLine>, String> {
    let delim = sniff_delimiter(text);
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(delim)
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes());
    let rows: Vec<Vec<String>> = rdr
        .records()
        .filter_map(|r| r.ok())
        .map(|r| r.iter().map(|c| c.trim().to_string()).collect())
        .collect();

    // The header is the first row with a date column and an amount (or debit/credit) column.
    let mut header_idx = None;
    for (i, row) in rows.iter().enumerate().take(40) {
        let h: Vec<String> = row.iter().map(|c| norm_header(c)).collect();
        let has_amount = find_col(&h, AMOUNT_HEADERS).is_some()
            || (find_col(&h, DEBIT_HEADERS).is_some() && find_col(&h, CREDIT_HEADERS).is_some());
        if find_col(&h, DATE_HEADERS).is_some() && has_amount {
            header_idx = Some(i);
            break;
        }
    }
    let Some(hi) = header_idx else {
        return Err("couldn't find the date and amount columns in this CSV".into());
    };
    let h: Vec<String> = rows[hi].iter().map(|c| norm_header(c)).collect();
    let date_col = find_col(&h, DATE_HEADERS).expect("checked");
    let amount_col = find_col(&h, AMOUNT_HEADERS);
    let debit_col = find_col(&h, DEBIT_HEADERS);
    let credit_col = find_col(&h, CREDIT_HEADERS);
    let currency_col = find_col(&h, CURRENCY_HEADERS);
    let direction_col = h
        .iter()
        .position(|c| DIRECTION_HEADERS.contains(&c.as_str()));
    let state_col = h.iter().position(|c| STATE_HEADERS.contains(&c.as_str()));
    let dates: Vec<&str> = rows[hi + 1..].iter().map(|r| cell(r, date_col)).collect();
    let mdy = month_first(&dates);
    let text_cols: Vec<usize> = {
        let mut cols: Vec<usize> = h
            .iter()
            .enumerate()
            .filter(|(_, name)| {
                TEXT_HEADERS
                    .iter()
                    .any(|t| name.as_str() == *t || (t.len() > 3 && name.starts_with(t)))
            })
            .map(|(i, _)| i)
            .collect();
        cols.dedup();
        cols
    };

    let mut out = Vec::new();
    for row in &rows[hi + 1..] {
        let Some(date) = parse_date_in(cell(row, date_col), mdy) else {
            continue;
        };
        if state_col.is_some_and(|c| NOT_BOOKED.contains(&cell(row, c).to_lowercase().as_str())) {
            continue;
        }
        let amount = match amount_col {
            Some(c) => parse_amount(cell(row, c), digits),
            None => {
                let debit = debit_col
                    .and_then(|c| parse_amount(cell(row, c), digits))
                    .map(|d| -d.abs());
                let credit = credit_col
                    .and_then(|c| parse_amount(cell(row, c), digits))
                    .map(i64::abs);
                debit.or(credit)
            }
        };
        let Some(mut amount) = amount else { continue };
        if direction_col
            .is_some_and(|c| OUTGOING.contains(&cell(row, c).trim().to_lowercase().as_str()))
        {
            amount = -amount.abs();
        }
        let description = text_cols
            .iter()
            .map(|c| cell(row, *c))
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        out.push(StatementLine {
            booked_on: date,
            amount_minor: amount,
            currency: currency_col
                .map(|c| cell(row, c).trim().to_uppercase())
                .filter(|c| c.len() == 3 && c.chars().all(|ch| ch.is_ascii_alphabetic())),
            description,
            reference: String::new(),
        });
    }
    if out.is_empty() {
        return Err("no transactions found in this CSV".into());
    }
    Ok(out)
}

// ---------------------------------------------------------------- payee

const NOISE: &[&str] = &[
    "achat",
    "paiement",
    "payment",
    "purchase",
    "kartenzahlung",
    "einkauf",
    "zahlung",
    "twint",
    "debit card",
    "debitkarte",
    "carte",
    "card",
    "maestro",
    "visa",
    "mastercard",
    "e-banking",
    "ordre",
    "lastschrift",
    "gutschrift",
    "virement",
    "transfer",
    "pos",
    "eft",
    "credit",
    "debit",
    "no",
    "nr",
    "pour",
    "de",
    "à",
    "le",
    "du",
    "vom",
    "am",
    "um",
];

fn is_noise(w: &str) -> bool {
    let l = w
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    if l.is_empty() || NOISE.contains(&l.as_str()) {
        return true;
    }
    let digits = l.chars().filter(|c| c.is_ascii_digit()).count();
    // Dates, times, card numbers, references.
    let letters = l.chars().filter(|c| c.is_alphabetic()).count();
    (digits >= 4 && letters < 3)
        || (digits > 0 && digits * 2 >= l.chars().count())
        || l.contains("xxxx")
}

/// A readable payee from a raw bank description.
pub fn clean_payee(description: &str) -> String {
    let first = description.split(" · ").next().unwrap_or(description);
    let words: Vec<&str> = first.split_whitespace().collect();
    let start = words
        .iter()
        .position(|w| !is_noise(w))
        .unwrap_or(words.len());
    let mut kept: Vec<&str> = Vec::new();
    for w in &words[start..] {
        if is_noise(w) && !kept.is_empty() {
            // Stop at the first trailing noise run after the name (usually dates/locations codes).
            if w.chars().filter(|c| c.is_ascii_digit()).count() >= 4 {
                break;
            }
            continue;
        }
        kept.push(w);
        if kept.len() >= 6 {
            break;
        }
    }
    let mut s: String = kept
        .join(" ")
        .trim_matches(|c: char| c == ',' || c == '-' || c == ':' || c == ';')
        .to_string();
    if s.chars().any(|c| c.is_alphabetic()) && !s.chars().any(|c| c.is_lowercase()) {
        s = s
            .split(' ')
            .map(|w| {
                let mut c = w.chars();
                match c.next() {
                    Some(f) if w.chars().count() > 3 => f
                        .to_uppercase()
                        .chain(c.flat_map(char::to_lowercase))
                        .collect(),
                    _ => w.to_string(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
    }
    if s.is_empty() {
        s = first.trim().to_string();
    }
    s.chars().take(60).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn amounts_and_dates_of_other_banks() {
        assert_eq!(parse_amount("-$12.50", 2), Some(-1250));
        assert_eq!(parse_amount("−1 234,50 €", 2), Some(-123450));
        assert_eq!(parse_amount("£1,234.56", 2), Some(123456));
        assert_eq!(parse_date("31 Dec 2026"), Some(day(2026, 12, 31)));
        assert_eq!(parse_date("Dec 31, 2026"), Some(day(2026, 12, 31)));
        assert_eq!(parse_date("12/31/2026"), Some(day(2026, 12, 31)));
        assert_eq!(parse_date("03/04/2026"), Some(day(2026, 4, 3)));
        assert_eq!(parse_date_in("03/04/2026", true), Some(day(2026, 3, 4)));
    }

    #[test]
    fn revolut_csv_skips_reverted_payments() {
        let csv = "Type,Product,Started Date,Completed Date,Description,Amount,Fee,Currency,State,Balance\n\
CARD_PAYMENT,Current,2026-12-02 10:01:22,2026-12-03 09:00:00,Coop,-23.40,0.00,CHF,COMPLETED,976.60\n\
CARD_PAYMENT,Current,2026-12-04 11:00:00,,Amazon,-99.00,0.00,CHF,REVERTED,976.60\n\
TOPUP,Current,2026-12-05 08:00:00,2026-12-05 08:00:01,Top-up,500.00,0.00,CHF,COMPLETED,1476.60\n";
        let lines = parse_csv(csv, 2).unwrap();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].amount_minor, -2340);
        assert_eq!(lines[0].booked_on, day(2026, 12, 2));
        assert_eq!(lines[0].description, "Coop");
        assert_eq!(lines[1].amount_minor, 50000);
    }

    #[test]
    fn us_csv_is_read_month_first() {
        let csv = "Details,Posting Date,Description,Amount,Type,Balance\n\
DEBIT,12/31/2026,WHOLE FOODS #123,-54.20,DEBIT_CARD,1200.00\n\
DEBIT,12/02/2026,NETFLIX.COM,-15.49,ACH_DEBIT,1254.20\n";
        let lines = parse_csv(csv, 2).unwrap();
        assert_eq!(lines[0].booked_on, day(2026, 12, 31));
        assert_eq!(lines[1].booked_on, day(2026, 12, 2));
        assert_eq!(lines[1].amount_minor, -1549);
    }

    #[test]
    fn uk_csv_with_paid_out_and_in() {
        let csv = "Date,Description,Paid out,Paid in,Balance\n\
31 Dec 2026,TESCO STORES,£12.30,,£800.00\n\
30 Dec 2026,SALARY,,\"£2,000.00\",£812.30\n";
        let lines = parse_csv(csv, 2).unwrap();
        assert_eq!(lines[0].amount_minor, -1230);
        assert_eq!(lines[1].amount_minor, 200000);
        assert_eq!(lines[1].booked_on, day(2026, 12, 30));
    }

    #[test]
    fn dutch_csv_with_af_bij() {
        let csv = "\"Datum\";\"Naam / Omschrijving\";\"Rekening\";\"Af Bij\";\"Bedrag (EUR)\"\n\
\"20261231\";\"Albert Heijn\";\"NL91ABNA0417164300\";\"Af\";\"23,45\"\n\
\"20261230\";\"Werkgever\";\"NL91ABNA0417164300\";\"Bij\";\"2500,00\"\n";
        let lines = parse_csv(csv, 2).unwrap();
        assert_eq!(lines[0].amount_minor, -2345);
        assert_eq!(lines[0].description, "Albert Heijn");
        assert_eq!(lines[1].amount_minor, 250000);
    }

    #[test]
    fn spanish_csv() {
        let csv = "Fecha;Concepto;Importe;Saldo\n31/12/2026;Mercadona;-45,10;1.200,00\n";
        let lines = parse_csv(csv, 2).unwrap();
        assert_eq!(lines[0].amount_minor, -4510);
        assert_eq!(lines[0].description, "Mercadona");
    }

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    #[test]
    fn amounts() {
        assert_eq!(parse_amount("-1'234.50", 2), Some(-123450));
        assert_eq!(parse_amount("1.234,50", 2), Some(123450));
        assert_eq!(parse_amount("1,234.50", 2), Some(123450));
        assert_eq!(parse_amount("12,5", 2), Some(1250));
        assert_eq!(parse_amount("(12.00)", 2), Some(-1200));
        assert_eq!(parse_amount("12.00-", 2), Some(-1200));
        assert_eq!(parse_amount("CHF 45.10", 2), Some(4510));
        assert_eq!(parse_amount("1,234", 2), Some(123400));
        assert_eq!(parse_amount("", 2), None);
        assert_eq!(parse_amount("abc", 2), None);
    }

    #[test]
    fn dates() {
        assert_eq!(parse_date("2026-12-03"), Some(d("2026-12-03")));
        assert_eq!(parse_date("03.12.2026"), Some(d("2026-12-03")));
        assert_eq!(parse_date("03/12/26"), Some(d("2026-12-03")));
        assert_eq!(parse_date("20261203120000[+1:CET]"), Some(d("2026-12-03")));
        assert_eq!(
            parse_date("2026-12-03T10:00:00+01:00"),
            Some(d("2026-12-03"))
        );
        assert_eq!(parse_date("31.02.2026"), None);
    }

    #[test]
    fn swiss_csv_with_preamble() {
        let csv = "\u{feff}Konto;CH93 0076 2011 6238 5295 7\n\
                   Saldo;12'345.00\n\
                   \n\
                   Datum;Buchungstext;Belastung;Gutschrift;Valuta\n\
                   03.12.2026;Kartenzahlung MIGROS LAUSANNE 02.12.2026;45.10;;03.12.2026\n\
                   25.11.2026;Lohn ACME SA;;6'500.00;25.11.2026\n";
        let lines = parse(csv, 2).unwrap().lines;
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].amount_minor, -4510);
        assert_eq!(lines[0].booked_on, d("2026-12-03"));
        assert_eq!(lines[1].amount_minor, 650000);
        assert_eq!(clean_payee(&lines[0].description), "Migros Lausanne");
    }

    #[test]
    fn signed_amount_csv_comma() {
        let csv = "Date,Description,Amount,Currency\n2026-12-01,NETFLIX.COM,-22.90,CHF\n2026-12-02,\"Coop, Pully\",-12.35,CHF\n";
        let lines = parse_csv(csv, 2).unwrap();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].amount_minor, -2290);
        assert_eq!(lines[1].description, "Coop, Pully");
        assert_eq!(lines[0].currency.as_deref(), Some("CHF"));
    }

    #[test]
    fn ofx_sgml() {
        let ofx = "OFXHEADER:100\nDATA:OFXSGML\n<OFX><BANKMSGSRSV1><STMTTRNRS><STMTRS><CURDEF>CHF\n\
            <BANKTRANLIST>\n<STMTTRN>\n<TRNTYPE>DEBIT\n<DTPOSTED>20261201\n<TRNAMT>-22.90\n<FITID>A1\n<NAME>NETFLIX\n</STMTTRN>\n\
            <STMTTRN>\n<TRNTYPE>CREDIT\n<DTPOSTED>20261125120000\n<TRNAMT>6500.00\n<FITID>A2\n<NAME>ACME SA\n<MEMO>Salaire novembre\n</STMTTRN>\n\
            </BANKTRANLIST></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>";
        let st = parse(ofx, 2).unwrap();
        assert_eq!(st.balance, None);
        let lines = st.lines;
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].amount_minor, -2290);
        assert_eq!(lines[0].reference, "A1");
        assert_eq!(lines[1].description, "ACME SA · Salaire novembre");
        assert_eq!(lines[1].currency.as_deref(), Some("CHF"));
    }

    #[test]
    fn camt053() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.053.001.04"><BkToCstmrStmt><Stmt>
<Ntry><Amt Ccy="CHF">184.50</Amt><CdtDbtInd>DBIT</CdtDbtInd><BookgDt><Dt>2026-12-19</Dt></BookgDt>
<AcctSvcrRef>REF1</AcctSvcrRef><NtryDtls><TxDtls><RltdPties><Cdtr><Nm>Services Industriels de Lausanne</Nm></Cdtr></RltdPties>
<RmtInf><Ustrd>Electricité</Ustrd></RmtInf></TxDtls></NtryDtls></Ntry>
<Ntry><Amt Ccy="CHF">500.00</Amt><CdtDbtInd>CRDT</CdtDbtInd><BookgDt><Dt>2026-12-20</Dt></BookgDt>
<AddtlNtryInf>Virement compte épargne</AddtlNtryInf></Ntry>
</Stmt></BkToCstmrStmt></Document>"#;
        let lines = parse(xml, 2).unwrap().lines;
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].amount_minor, -18450);
        assert_eq!(
            lines[0].description,
            "Services Industriels de Lausanne · Electricité"
        );
        assert_eq!(lines[0].reference, "REF1");
        assert_eq!(lines[1].amount_minor, 50000);
    }

    #[test]
    fn camt053_closing_balance_and_iban() {
        let xml = r#"<Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.053.001.08"><BkToCstmrStmt><Stmt>
<Acct><Id><IBAN>CH93 0076 2011 6238 5295 7</IBAN></Id></Acct>
<Bal><Tp><CdOrPrtry><Cd>OPBD</Cd></CdOrPrtry></Tp><Amt Ccy="CHF">900.00</Amt><CdtDbtInd>CRDT</CdtDbtInd><Dt><Dt>2026-11-30</Dt></Dt></Bal>
<Bal><Tp><CdOrPrtry><Cd>CLAV</Cd></CdOrPrtry></Tp><Amt Ccy="CHF">1.00</Amt><CdtDbtInd>CRDT</CdtDbtInd><Dt><Dt>2026-12-31</Dt></Dt></Bal>
<Bal><Tp><CdOrPrtry><Cd>CLBD</Cd></CdOrPrtry></Tp><Amt Ccy="CHF">1'215.50</Amt><CdtDbtInd>CRDT</CdtDbtInd><Dt><Dt>2026-12-20</Dt></Dt></Bal>
<Ntry><Amt Ccy="CHF">184.50</Amt><CdtDbtInd>DBIT</CdtDbtInd><BookgDt><Dt>2026-12-19</Dt></BookgDt></Ntry>
</Stmt></BkToCstmrStmt></Document>"#;
        let st = parse(xml, 2).unwrap();
        assert_eq!(st.account.as_deref(), Some("CH9300762011623852957"));
        assert_eq!(
            st.balance,
            Some(StatedBalance {
                as_of: d("2026-12-20"),
                amount_minor: 121550
            })
        );
        assert_eq!(st.lines.len(), 1);
    }

    #[test]
    fn balance_only_and_overdrawn() {
        // A camt.052 report without entries still gives the balance, here negative.
        let xml = r#"<Document><BkToCstmrAcctRpt><Rpt>
<Bal><Tp><CdOrPrtry><Cd>CLBD</Cd></CdOrPrtry></Tp><Amt Ccy="EUR">42.00</Amt><CdtDbtInd>DBIT</CdtDbtInd><Dt><DtTm>2026-12-21T08:00:00</DtTm></Dt></Bal>
</Rpt></BkToCstmrAcctRpt></Document>"#;
        let st = parse(xml, 2).unwrap();
        assert!(st.lines.is_empty());
        assert_eq!(st.balance.unwrap().amount_minor, -4200);
        assert_eq!(st.balance.unwrap().as_of, d("2026-12-21"));
        assert!(parse("<Document><BkToCstmrStmt/></Document>", 2).is_err());

        let ofx = "<OFX><STMTRS><CURDEF>CHF<BANKACCTFROM><ACCTID>12-345-6</ACCTID></BANKACCTFROM>\
            <LEDGERBAL><BALAMT>-15.20<DTASOF>20261222</LEDGERBAL></STMTRS></OFX>";
        let st = parse(ofx, 2).unwrap();
        assert_eq!(st.account.as_deref(), Some("12-345-6"));
        assert_eq!(
            st.balance,
            Some(StatedBalance {
                as_of: d("2026-12-22"),
                amount_minor: -1520
            })
        );
    }

    #[test]
    fn ibans() {
        assert!(iban_valid("CH9300762011623852957"));
        assert!(!iban_valid("CH9300762011623852958"));
        assert_eq!(
            find_iban("Konto: CH93 0076 2011 6238 5295 7 Privatkonto").as_deref(),
            Some("CH9300762011623852957")
        );
        assert_eq!(
            find_iban("IBAN DE89370400440532013000, BIC").as_deref(),
            Some("DE89370400440532013000")
        );
        assert_eq!(find_iban("REF CH12 nothing here"), None);
        let csv = "Konto;CH93 0076 2011 6238 5295 7\nDatum;Buchungstext;Belastung;Gutschrift\n03.12.2026;Migros;45.10;\n";
        assert_eq!(
            parse(csv, 2).unwrap().account.as_deref(),
            Some("CH9300762011623852957")
        );
    }

    #[test]
    fn payees() {
        assert_eq!(
            clean_payee("Achat TWINT COOP-4521 PULLY 12.12.2026 14:32"),
            "Coop-4521 Pully"
        );
        assert_eq!(
            clean_payee("Debit card XXXX1234 SBB CFF FFS 01.12.2026"),
            "SBB CFF FFS"
        );
        assert_eq!(clean_payee("NETFLIX.COM"), "Netflix.com");
        assert_eq!(clean_payee("Spotify AB"), "Spotify AB");
    }
}
