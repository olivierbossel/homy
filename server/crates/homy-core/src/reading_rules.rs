//! Reading a document without AI: what it is, who sent it, the amount, the dates and the IBAN,
//! from the words around them in its text (French and English). It only says what is printed next to
//! a label it knows; anything else stays empty. What it finds is a guess to check
//! ([`Extraction::guessed`]): nothing is filed or paid on its own because of it.

use crate::files_find::fold;

use crate::reader::{Extraction, Money};
use chrono::{Days, NaiveDate};
use regex::Regex;
use std::sync::LazyLock;

/// How sure a guess is said to be: well under what files or creates anything on its own.
const CONFIDENCE: f32 = 0.5;
/// Lines looked at.
const MAX_LINES: usize = 400;
/// The first lines, where a document says what it is, who sends it and when.
const HEAD: usize = 14;
/// A line longer than this is a sentence, not a heading or a name.
const SHORT: usize = 60;

struct Line {
    raw: String,
    /// Lower case, without accents, with plain apostrophes.
    low: String,
}

fn re(s: &str) -> Regex {
    Regex::new(s).expect("a valid pattern")
}

/// Where `phrase` ends in `text`, as whole words.
fn after(text: &str, phrase: &str) -> Option<usize> {
    let word = |c: char| c.is_alphanumeric();
    text.match_indices(phrase)
        .find(|(i, p)| {
            !text[..*i].chars().next_back().is_some_and(word)
                && !text[i + p.len()..].chars().next().is_some_and(word)
        })
        .map(|(i, p)| i + p.len())
}

fn has(text: &str, phrase: &str) -> bool {
    after(text, phrase).is_some()
}

/// What the rules read in a document's text, `None` when they can't tell what it is.
pub fn read(text: &str, today: NaiveDate) -> Option<Extraction> {
    let lines: Vec<Line> = text
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .take(MAX_LINES)
        .map(|raw| Line {
            low: fold(&raw).replace('’', "'"),
            raw,
        })
        .collect();
    let iban = lines.iter().find_map(|l| iban(&l.raw));
    let amount = amount(&lines);
    let kind = kind(&lines, amount.is_some() && iban.is_some())?;
    let due = labelled_date(&lines, DUE, today);
    let date = document_date(&lines, due, today);
    let due = due.or_else(|| {
        let days = lines.iter().find_map(|l| payment_days(&l.low))?;
        date?.checked_add_days(Days::new(days))
    });
    let issuer = issuer(&lines).unwrap_or_default();
    let iso = |d: Option<NaiveDate>| d.map(|d| d.to_string()).unwrap_or_default();
    let money = if matches!(kind, "invoice" | "receipt") {
        let (value, currency) = amount.unwrap_or_default();
        Money {
            payee: issuer.clone(),
            amount: value,
            currency,
            due_date: iso(due.filter(|_| kind == "invoice")),
            reference: lines
                .iter()
                .find_map(|l| qr_reference(&l.raw))
                .unwrap_or_default(),
            iban: iban.unwrap_or_default(),
        }
    } else {
        Money::default()
    };
    Some(Extraction {
        kind: kind.into(),
        issuer,
        date: iso(date),
        money,
        confidence: CONFIDENCE,
        guessed: true,
        ..Extraction::default()
    })
}

// ---------------------------------------------------------------- kind

/// Words that say what a document is. Several words say it better than one.
const KINDS: &[(&str, &[&str])] = &[
    (
        "invoice",
        &[
            "facture",
            "invoice",
            "note d'honoraires",
            "montant a payer",
            "net a payer",
            "rappel de paiement",
            "amount due",
            "payment reminder",
        ],
    ),
    (
        "receipt",
        &[
            "recu",
            "quittance",
            "ticket de caisse",
            "receipt",
            "paye par carte",
            "paid by card",
        ],
    ),
    (
        "payslip",
        &[
            "fiche de salaire",
            "bulletin de salaire",
            "bulletin de paie",
            "decompte de salaire",
            "payslip",
            "pay slip",
        ],
    ),
    (
        "statement",
        &[
            "releve de compte",
            "extrait de compte",
            "account statement",
            "bank statement",
        ],
    ),
    (
        "tax",
        &[
            "declaration d'impot",
            "declaration d'impots",
            "decision de taxation",
            "avis d'imposition",
            "bordereau d'impot",
            "tax return",
            "tax assessment",
        ],
    ),
    (
        "insurance",
        &[
            "police d'assurance",
            "contrat d'assurance",
            "attestation d'assurance",
            "police menage",
            "prime annuelle",
            "insurance policy",
            "certificate of insurance",
        ],
    ),
    (
        "contract",
        &[
            "contrat",
            "contrat de bail",
            "contrat de travail",
            "bail a loyer",
            "contract",
            "lease agreement",
            "tenancy agreement",
        ],
    ),
    (
        "prescription",
        &["ordonnance", "ordonnance medicale", "prescription"],
    ),
    (
        "medical",
        &[
            "carnet de vaccination",
            "rapport medical",
            "certificat medical",
            "resultats d'analyses",
            "vaccination record",
            "medical report",
        ],
    ),
    (
        "warranty",
        &["bon de garantie", "certificat de garantie", "warranty"],
    ),
    (
        "manual",
        &[
            "mode d'emploi",
            "manuel d'utilisation",
            "notice d'utilisation",
            "user manual",
            "instruction manual",
        ],
    ),
    (
        "id",
        &[
            "passeport",
            "carte d'identite",
            "permis de sejour",
            "passport",
            "identity card",
            "residence permit",
        ],
    ),
    (
        "vehicle",
        &[
            "permis de circulation",
            "carte grise",
            "certificat d'immatriculation",
            "vehicle registration",
        ],
    ),
    (
        "school",
        &["bulletin scolaire", "carnet de notes", "school report"],
    ),
    (
        "travel",
        &[
            "carte d'embarquement",
            "boarding pass",
            "confirmation de vol",
            "flight confirmation",
        ],
    ),
    ("certificate", &["attestation", "certificat", "certificate"]),
];

/// Enough to say what a document is: one word in its heading, or several in its text.
const SURE: u32 = 6;

fn kind(lines: &[Line], to_pay: bool) -> Option<&'static str> {
    let score = |words: &[&str]| -> u32 {
        words
            .iter()
            .filter_map(|w| {
                let weight = if w.contains(' ') { 4 } else { 2 };
                lines
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| has(&l.low, w))
                    .map(|(i, l)| {
                        let heading = i < HEAD && l.raw.chars().count() <= SHORT;
                        if heading { weight * 3 } else { weight }
                    })
                    .max()
            })
            .sum()
    };
    let mut best: Option<(&str, u32)> = None;
    for (kind, words) in KINDS {
        let mut s = score(words);
        // An amount and the account to pay it to.
        if *kind == "invoice" && to_pay {
            s += SURE;
        }
        if s >= SURE && best.is_none_or(|(_, b)| s > b) {
            best = Some((kind, s));
        }
    }
    best.map(|(k, _)| k)
}

// ---------------------------------------------------------------- amount

/// What stands before the amount to pay, the surest first.
const AMOUNT: &[&str] = &[
    "montant a payer",
    "net a payer",
    "total a payer",
    "solde a payer",
    "reste a payer",
    "a payer",
    "amount due",
    "amount payable",
    "total due",
    "balance due",
    "total to pay",
    "total ttc",
    "montant ttc",
    "montant du",
    "grand total",
    "total general",
    "montant total",
    "total amount",
    "total",
];

/// What makes a "total" something else than the amount to pay.
const NOT_THE_TOTAL: &[&str] = &[
    "sous-total",
    "sous total",
    "subtotal",
    "sub-total",
    "total ht",
    "total hors",
    "total tva",
    "total vat",
    "total excl",
    "montant total ht",
];

const CURRENCIES: &[(&str, &str)] = &[
    ("chf", "CHF"),
    ("sfr.", "CHF"),
    ("sfr", "CHF"),
    ("fr.", "CHF"),
    ("frs", "CHF"),
    ("eur", "EUR"),
    ("euros", "EUR"),
    ("€", "EUR"),
    ("usd", "USD"),
    ("$", "USD"),
    ("gbp", "GBP"),
    ("£", "GBP"),
];

fn amount(lines: &[Line]) -> Option<(f64, String)> {
    let found = AMOUNT.iter().find_map(|label| {
        // The last total is the one that counts.
        (0..lines.len()).rev().find_map(|i| {
            let low = &lines[i].low;
            let at = after(low, label)?;
            if NOT_THE_TOTAL.iter().any(|n| low.contains(n)) {
                return None;
            }
            let near = &low[..at];
            if let Some((v, c)) = amounts(&low[at..]).pop() {
                return Some((v, c.or_else(|| currency_at_end(near))));
            }
            // A table read column by column: the amount is on one of the next lines, alone.
            let mut currency = currency_at_end(low);
            for l in lines[i + 1..].iter().take(3) {
                if l.raw.chars().count() > 20 {
                    break;
                }
                if let Some((v, c)) = amounts(&l.low).pop() {
                    return Some((v, c.or(currency)));
                }
                currency = currency.or_else(|| currency_at_end(&l.low));
            }
            None
        })
    });
    let (value, currency) = found?;
    // Without a currency beside it, the one the document uses.
    let currency = currency.or_else(|| {
        lines
            .iter()
            .flat_map(|l| amounts(&l.low))
            .find_map(|(_, c)| c)
    });
    Some((value, currency.unwrap_or_default().to_string()))
}

fn currency_at_end(before: &str) -> Option<&'static str> {
    let t = before.trim_end().trim_end_matches(':').trim_end();
    CURRENCIES
        .iter()
        .find(|(s, _)| {
            t.strip_suffix(s)
                .is_some_and(|r| !r.chars().next_back().is_some_and(char::is_alphabetic))
        })
        .map(|(_, c)| *c)
}

fn currency_at_start(rest: &str) -> Option<&'static str> {
    let t = rest.trim_start();
    CURRENCIES
        .iter()
        .find(|(s, _)| {
            t.strip_prefix(s)
                .is_some_and(|r| !r.chars().next().is_some_and(char::is_alphabetic))
        })
        .map(|(_, c)| *c)
}

/// The positive amounts written in a line: with cents, a dash for no cents, or a currency.
fn amounts(low: &str) -> Vec<(f64, Option<&'static str>)> {
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
        re(r"\d{1,3}(?: \d{3})+,\d{2}\b|\d+(?:['.,\u{a0}\u{202f}]\d+)*(?:[.,][-–—]+)?")
    });
    NUMBER
        .find_iter(low)
        .filter_map(|m| {
            let (before, rest) = (&low[..m.start()], &low[m.end()..]);
            let glued = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '/');
            let currency = currency_at_end(before).or_else(|| currency_at_start(rest));
            // Part of a code, a date or a percentage, or a credit.
            if (currency.is_none()
                && (glued(before.chars().next_back()) || glued(rest.chars().next())))
                || rest.trim_start().starts_with('%')
                || before.ends_with(['-', '–', '/', '.'])
            {
                return None;
            }
            let (value, cents) = number(m.as_str())?;
            (value > 0.0 && (cents || currency.is_some())).then_some((value, currency))
        })
        .collect()
}

/// `1'234.50`, `1 234,50`, `1.234,50`, `1,234.50`, `84.-`: the value, and whether it says its
/// cents.
fn number(s: &str) -> Option<(f64, bool)> {
    let whole = s.trim_end_matches(['-', '–', '—']);
    let dash = whole.len() < s.len();
    let s = if dash {
        whole.trim_end_matches(['.', ','])
    } else {
        s
    };
    let is_sep = |c: char| !c.is_ascii_digit();
    let (int, frac, sep) = match s.rfind(['.', ',']) {
        Some(i) if s.len() - i - 1 == 2 => (&s[..i], &s[i + 1..], s[i..].chars().next()),
        _ => (s, "", None),
    };
    let mut groups = int.split(is_sep);
    let first = groups.next()?;
    let grouped = int.contains(is_sep);
    if grouped
        && (first.len() > 3 || groups.any(|g| g.len() != 3) || sep.is_some_and(|c| int.contains(c)))
    {
        return None;
    }
    let digits: String = int.chars().filter(char::is_ascii_digit).collect();
    if digits.len() > 9 {
        return None;
    }
    let value: f64 = format!("{digits}.{}", if frac.is_empty() { "0" } else { frac })
        .parse()
        .ok()?;
    Some((value, dash || !frac.is_empty()))
}

// ---------------------------------------------------------------- dates

const DUE: &[&str] = &[
    "payable jusqu'au",
    "a payer jusqu'au",
    "a payer avant le",
    "a payer d'ici au",
    "date limite de paiement",
    "delai de paiement",
    "date d'echeance",
    "echeance",
    "payment due",
    "due date",
    "due by",
    "due on",
    "payable by",
    "pay by",
];

const ISSUED: &[&str] = &[
    "date de facturation",
    "date de facture",
    "date de la facture",
    "date facture",
    "facture du",
    "date d'emission",
    "date du document",
    "emis le",
    "etabli le",
    "invoice date",
    "date of issue",
    "issue date",
    "issued on",
];

/// Lines whose date is not the document's.
const OTHER_DATES: &[&str] = &[
    "ne le",
    "nee le",
    "naissance",
    "birth",
    "born",
    "debut",
    "fin",
    "valable",
    "expire",
    "mise en circulation",
    "start",
    "end",
    "valid",
    "expires",
];

const MONTHS: &[(&str, u32)] = &[
    ("janvier", 1),
    ("january", 1),
    ("janv", 1),
    ("jan", 1),
    ("fevrier", 2),
    ("february", 2),
    ("fevr", 2),
    ("feb", 2),
    ("mars", 3),
    ("march", 3),
    ("mar", 3),
    ("avril", 4),
    ("april", 4),
    ("avr", 4),
    ("apr", 4),
    ("mai", 5),
    ("may", 5),
    ("juin", 6),
    ("june", 6),
    ("jun", 6),
    ("juillet", 7),
    ("july", 7),
    ("juil", 7),
    ("jul", 7),
    ("aout", 8),
    ("august", 8),
    ("aug", 8),
    ("septembre", 9),
    ("september", 9),
    ("sept", 9),
    ("sep", 9),
    ("octobre", 10),
    ("october", 10),
    ("oct", 10),
    ("novembre", 11),
    ("november", 11),
    ("nov", 11),
    ("decembre", 12),
    ("december", 12),
    ("dec", 12),
];

/// The dates written in a line, in order. `03/04/2026` is 3 April, as in Europe.
fn dates(low: &str) -> Vec<NaiveDate> {
    static DATE: LazyLock<Regex> = LazyLock::new(|| {
        let months: Vec<&str> = MONTHS.iter().map(|(m, _)| *m).collect();
        let m = months.join("|");
        re(&format!(
            r"\b(?:(?P<iy>\d{{4}})-(?P<im>\d{{2}})-(?P<id>\d{{2}})|(?P<nd>\d{{1,2}})[./](?P<nm>\d{{1,2}})[./](?P<ny>\d{{4}}|\d{{2}})|(?P<td>\d{{1,2}})(?:er|st|nd|rd|th)?\.? (?P<tm>{m})\.? (?P<ty>\d{{4}})|(?P<um>{m})\.? (?P<ud>\d{{1,2}})(?:st|nd|rd|th)?,? (?P<uy>\d{{4}}))\b"
        ))
    });
    DATE.captures_iter(low)
        .filter_map(|c| {
            let n = |name: &str| c.name(name).and_then(|m| m.as_str().parse::<u32>().ok());
            let month = |name: &str| {
                let m = c.name(name)?.as_str();
                MONTHS.iter().find(|(w, _)| *w == m).map(|(_, n)| *n)
            };
            let (y, m, d) = None
                .or_else(|| Some((n("iy")?, n("im")?, n("id")?)))
                .or_else(|| Some((n("ny")?, n("nm")?, n("nd")?)))
                .or_else(|| Some((n("ty")?, month("tm")?, n("td")?)))
                .or_else(|| Some((n("uy")?, month("um")?, n("ud")?)))?;
            let y = if y < 100 { y + 2000 } else { y };
            NaiveDate::from_ymd_opt(y as i32, m, d).filter(|_| (1950..2100).contains(&y))
        })
        .collect()
}

/// The date after one of the labels, on its line or alone on the next one.
fn labelled_date(lines: &[Line], labels: &[&str], today: NaiveDate) -> Option<NaiveDate> {
    let sane = |d: &NaiveDate| (*d - today).num_days().abs() < 3660;
    labels.iter().find_map(|label| {
        lines.iter().enumerate().find_map(|(i, l)| {
            let at = after(&l.low, label)?;
            dates(&l.low[at..])
                .into_iter()
                .next()
                .or_else(|| {
                    lines
                        .get(i + 1)
                        .filter(|n| n.raw.chars().count() <= 25)
                        .and_then(|n| dates(&n.low).into_iter().next())
                })
                .filter(sane)
        })
    })
}

/// The date the document was written: named as such, else the first one at its top.
fn document_date(lines: &[Line], due: Option<NaiveDate>, today: NaiveDate) -> Option<NaiveDate> {
    labelled_date(lines, ISSUED, today)
        .filter(|d| *d <= today)
        .or_else(|| {
            lines
                .iter()
                .take(HEAD * 2)
                .filter(|l| !OTHER_DATES.iter().any(|o| has(&l.low, o)))
                .flat_map(|l| dates(&l.low))
                .find(|d| *d <= today && Some(*d) != due)
        })
}

/// `Payable à 30 jours`, `Net 30 days`.
fn payment_days(low: &str) -> Option<u64> {
    static DAYS: LazyLock<Regex> = LazyLock::new(|| {
        re(r"\b(?:payable|paiement|payment|net)\b[^0-9]{0,30}\b(\d{1,3}) (?:jours|days)\b")
    });
    let n: u64 = DAYS.captures(low)?[1].parse().ok()?;
    (1..=120).contains(&n).then_some(n)
}

// ---------------------------------------------------------------- IBAN, reference

/// A valid IBAN written in a line, in groups of four.
fn iban(raw: &str) -> Option<String> {
    static IBAN: LazyLock<Regex> = LazyLock::new(|| {
        re(r"\b[A-Z]{2}\d{2}(?:[ \u{a0}]?[A-Z0-9]{4}){2,7}(?:[ \u{a0}]?[A-Z0-9]{1,4})?\b")
    });
    IBAN.find_iter(raw).find_map(|m| {
        let mut s: String = m.as_str().chars().filter(|c| c.is_alphanumeric()).collect();
        // The word after it can look like one more group.
        let len = match &s[..2] {
            "CH" | "LI" => 21,
            "AT" => 20,
            "DE" | "GB" => 22,
            "FR" | "IT" => 27,
            _ => s.len(),
        };
        if s.len() < len {
            return None;
        }
        s.truncate(len);
        let rest = s[4..].chars().chain(s[..4].chars()).try_fold(0, |r, c| {
            let d = c.to_digit(36)?;
            Some(if d > 9 { r * 100 + d } else { r * 10 + d } % 97)
        });
        (rest == Some(1)).then(|| crate::qrbill::format_iban(&s))
    })
}

/// A Swiss QR reference (27 digits, the last one checks the others).
fn qr_reference(raw: &str) -> Option<String> {
    static REFERENCE: LazyLock<Regex> = LazyLock::new(|| re(r"\b\d{2}(?:[ \u{a0}]?\d{5}){5}\b"));
    const TABLE: [u32; 10] = [0, 9, 4, 6, 8, 2, 7, 1, 3, 5];
    REFERENCE.find_iter(raw).find_map(|m| {
        let digits: Vec<u32> = m.as_str().chars().filter_map(|c| c.to_digit(10)).collect();
        let (last, body) = digits.split_last()?;
        let carry = body.iter().fold(0, |c, d| TABLE[((c + d) % 10) as usize]);
        ((10 - carry) % 10 == *last && body.iter().any(|d| *d != 0))
            .then(|| m.as_str().replace('\u{a0}', " "))
    })
}

// ---------------------------------------------------------------- sender

/// What ends a company's name, written this way.
const COMPANY: &[&str] = &[
    "SA", "S.A.", "Sàrl", "SÀRL", "SARL", "Sarl", "AG", "GmbH", "SAS", "SASU", "SNC", "Ltd",
    "Ltd.", "Limited", "Inc", "Inc.", "LLC", "PLC", "plc",
];

/// Words in the name of an office, a school, an insurer…
const ORGANISATION: &[&str] = &[
    "assurance",
    "assurances",
    "insurance",
    "banque",
    "bank",
    "commune",
    "ville de",
    "canton",
    "administration",
    "service des",
    "office",
    "universite",
    "university",
    "hopital",
    "hospital",
    "clinique",
    "pharmacie",
    "cabinet",
    "caisse",
    "ecole",
    "etablissement",
    "school",
    "association",
    "fondation",
    "garage",
    "regie",
];

/// Lines that say what the document is, or whom it is for, not who sends it.
const NOT_A_SENDER: &[&str] = &[
    "facture",
    "invoice",
    "contrat",
    "contract",
    "police",
    "attestation",
    "certificat",
    "certificate",
    "declaration",
    "decompte",
    "releve",
    "extrait",
    "recu",
    "receipt",
    "objet",
    "concerne",
    "subject",
    "madame",
    "monsieur",
    "famille",
    "mr",
    "mrs",
    "ms",
    "dear",
    "bulletin",
    "fiche",
    "votre",
    "your",
];

fn issuer(lines: &[Line]) -> Option<String> {
    // The payment part of a Swiss QR-bill names who is paid, under the account.
    let slip = lines.iter().enumerate().find_map(|(i, l)| {
        let label = l.low.replace(" / ", "/");
        if label != "compte/payable a" && label != "account/payable to" {
            return None;
        }
        lines[i + 1..]
            .iter()
            .take(2)
            .find(|n| iban(&n.raw).is_none() && n.raw.chars().any(char::is_alphabetic))
            .map(|n| n.raw.clone())
    });
    let name = |l: &&Line| {
        l.raw.chars().count() <= SHORT
            && l.raw.split(' ').count() <= 8
            && l.raw.chars().filter(char::is_ascii_digit).count() < 4
            && !l.raw.contains([':', '@'])
            && !NOT_A_SENDER.iter().any(|w| {
                l.low
                    .strip_prefix(w)
                    .is_some_and(|r| !r.starts_with(char::is_alphanumeric))
            })
    };
    slip.or_else(|| {
        let head = || lines.iter().take(HEAD).filter(name);
        head()
            .find(|l| {
                let mut words = l.raw.split([' ', ',']);
                // A name comes before what the company is.
                words.next();
                words.any(|w| COMPANY.contains(&w))
            })
            .or_else(|| head().find(|l| ORGANISATION.iter().any(|w| has(&l.low, w))))
            .map(|l| l.raw.clone())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn read_on(text: &str) -> Option<Extraction> {
        read(text, day(2026, 12, 26))
    }

    #[test]
    fn a_french_bill() {
        let x = read_on(
            "Électricité Romande SA\nRue du Lac 4\n1003 Lausanne\n\nFamille Dupont\nChemin Vert 2\n\
             Lausanne, le 3 décembre 2026\nFacture n° 2026-1187\nSous-total 1'150.00\n\
             TVA 8.1% 93.15\nTotal à payer CHF 1'243.15\nPayable jusqu’au 02.01.2027\n\
             IBAN CH93 0076 2011 6238 5295 7\nRéférence 21 00000 00003 13947 14300 09017",
        )
        .unwrap();
        assert_eq!(x.kind, "invoice");
        assert_eq!(x.issuer, "Électricité Romande SA");
        assert_eq!(x.date, "2026-12-03");
        assert_eq!(x.money.payee, "Électricité Romande SA");
        assert_eq!(
            (x.money.amount, x.money.currency.as_str()),
            (1243.15, "CHF")
        );
        assert_eq!(x.money.due_date, "2027-01-02");
        assert_eq!(x.money.iban, "CH93 0076 2011 6238 5295 7");
        assert_eq!(x.money.reference, "21 00000 00003 13947 14300 09017");
        assert!(x.guessed && x.confidence < 0.6);
    }

    #[test]
    fn an_english_bill_in_days() {
        let x = read_on(
            "Northwind Trading Ltd\nInvoice 4471\nInvoice date: 1 December 2026\n\
             Subtotal £1,000.00\nVAT £200.00\nTotal amount £1,200.00\nPayment within 30 days",
        )
        .unwrap();
        assert_eq!(x.kind, "invoice");
        assert_eq!(x.issuer, "Northwind Trading Ltd");
        assert_eq!((x.money.amount, x.money.currency.as_str()), (1200.0, "GBP"));
        assert_eq!(x.date, "2026-12-01");
        assert_eq!(x.money.due_date, "2026-12-31");
    }

    #[test]
    fn a_table_read_column_by_column() {
        let x = read_on(
            "Garage du Lac Sàrl\nFacture\nDésignation\nMontant\nService annuel\n420.00\nPneus\n\
             300.00\nTotal TTC\nCHF\n720.00\nMerci de votre confiance",
        )
        .unwrap();
        assert_eq!((x.money.amount, x.money.currency.as_str()), (720.0, "CHF"));
    }

    #[test]
    fn the_payment_part_names_who_is_paid() {
        let x = read_on(
            "Votre commande de bois\nSection paiement\nCompte / Payable à\n\
             CH93 0076 2011 6238 5295 7\nJean Forestier\n1040 Echallens\nMonnaie Montant\n\
             Montant à payer CHF 84.-",
        )
        .unwrap();
        assert_eq!(x.kind, "invoice");
        assert_eq!(x.money.payee, "Jean Forestier");
        assert_eq!(x.money.amount, 84.0);
    }

    #[test]
    fn other_papers_have_no_payment() {
        for (text, kind, issuer) in [
            (
                "Régie Galland & Cie SA\nContrat de bail à loyer pour habitation\n\
                 Début du bail: 01.04.2019\nLoyer mensuel net: CHF 2'150.-\nTotal CHF 2'380.-",
                "contract",
                "Régie Galland & Cie SA",
            ),
            (
                "Vaudoise Assurances\nPolice ménage et responsabilité civile n° 5.881.204\n\
                 Prime annuelle: CHF 712.20",
                "insurance",
                "Vaudoise Assurances",
            ),
            (
                "Canton de Vaud\nDéclaration d'impôt 2025 des personnes physiques",
                "tax",
                "Canton de Vaud",
            ),
            (
                "Carnet de vaccination\nFanny, née le 14.03.2014",
                "medical",
                "",
            ),
            (
                "Paléo Festival SA\nDécompte de salaire\nTotal 2'272.80",
                "payslip",
                "Paléo Festival SA",
            ),
            ("User manual\nPress the button to start.", "manual", ""),
        ] {
            let x = read_on(text).unwrap_or_else(|| panic!("{kind}"));
            assert_eq!((x.kind.as_str(), x.issuer.as_str()), (kind, issuer));
            assert_eq!(x.money.amount, 0.0, "{kind}");
            assert_eq!(x.date, "", "{kind}");
        }
    }

    #[test]
    fn it_says_nothing_when_it_cant_tell() {
        assert!(read_on("Mon sac pour le camp\n- skis, bâtons, casque\n- pyjama").is_none());
        // Words in passing are no heading.
        assert!(
            read_on(
                "Hier nous avons reçu une lettre de la voisine, qui parlait longuement de son contrat."
            )
            .is_none()
        );
    }

    #[test]
    fn amounts_in_every_spelling() {
        for (s, v) in [
            ("chf 1'234.50", 1234.5),
            ("1 234,50 €", 1234.5),
            ("1.234,50 eur", 1234.5),
            ("$1,234.50", 1234.5),
            ("84.50", 84.5),
            ("84,50", 84.5),
            ("fr. 84.-", 84.0),
            ("chf 1'200", 1200.0),
            ("chf84.50", 84.5),
        ] {
            assert_eq!(
                amounts(s).iter().map(|a| a.0).collect::<Vec<_>>(),
                [v],
                "{s}"
            );
        }
        for s in [
            "31.01.2027",
            "31.01.27",
            "8.10 %",
            "2026",
            "-84.50",
            "021 555 12 12",
            "v1.2.3",
        ] {
            assert!(amounts(s).is_empty(), "{s}: {:?}", amounts(s));
        }
    }

    #[test]
    fn dates_in_every_spelling() {
        for s in [
            "2027-01-31",
            "31.01.2027",
            "31/1/27",
            "31 janvier 2027",
            "january 31, 2027",
            "31st january 2027",
            "31 janv. 2027",
        ] {
            assert_eq!(dates(s), [day(2027, 1, 31)], "{s}");
        }
        assert_eq!(dates("1er mars 2027"), [day(2027, 3, 1)]);
        assert!(dates("31.02.2027 99.99.2027").is_empty());
    }

    #[test]
    fn numbers_are_checked() {
        assert!(iban("CH93 0076 2011 6238 5295 8").is_none());
        assert_eq!(
            iban("DE89370400440532013000 BANK").unwrap(),
            "DE89 3704 0044 0532 0130 00"
        );
        assert!(qr_reference("21 00000 00003 13947 14300 09018").is_none());
    }
}
