//! Money helpers: amounts are `amount_minor: i64` + ISO 4217 currency.

use crate::error::{Error, Result};

/// Minor-unit digits for a currency (ISO 4217; 2 unless listed).
pub fn currency_digits(currency: &str) -> u32 {
    match currency {
        "JPY" | "KRW" | "CLP" | "ISK" | "VND" | "XOF" | "XAF" => 0,
        "BHD" | "JOD" | "KWD" | "OMR" | "TND" => 3,
        _ => 2,
    }
}

/// Validate and normalise a currency code (`chf` → `CHF`).
pub fn currency(code: &str) -> Result<String> {
    let c = code.trim().to_ascii_uppercase();
    if c.len() == 3 && c.chars().all(|ch| ch.is_ascii_uppercase()) {
        Ok(c)
    } else {
        Err(Error::validation("currency must be a 3-letter ISO code"))
    }
}

/// `"1'184.40"`, `"84,50"`, `"84.5"` → minor units. Rejects negatives and junk.
pub fn parse_minor(text: &str, currency: &str) -> Option<i64> {
    let digits = currency_digits(currency);
    let cleaned: String = text
        .trim()
        .chars()
        .filter(|c| !matches!(c, '\'' | ' ' | '\u{a0}' | '\u{202f}' | '’'))
        .map(|c| if c == ',' { '.' } else { c })
        .collect();
    if cleaned.is_empty() || cleaned.starts_with('-') {
        return None;
    }
    let (int, frac) = cleaned.split_once('.').unwrap_or((&cleaned, ""));
    if !int.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if frac.len() > digits as usize {
        return None;
    }
    let int: i64 = if int.is_empty() { 0 } else { int.parse().ok()? };
    let frac_val: i64 = if frac.is_empty() {
        0
    } else {
        format!("{frac:0<width$}", width = digits as usize)
            .parse()
            .ok()?
    };
    int.checked_mul(10_i64.pow(digits))?.checked_add(frac_val)
}

/// Major units (from a model) → minor units, rounded.
pub fn from_major(amount: f64, currency: &str) -> i64 {
    (amount * 10f64.powi(currency_digits(currency) as i32)).round() as i64
}

/// `CHF 12.50`-style text for places without locale formatting (ICS titles).
pub fn format_plain(amount_minor: i64, currency: &str) -> String {
    let digits = currency_digits(currency);
    if digits == 0 {
        return format!("{currency} {amount_minor}");
    }
    let div = 10i64.pow(digits);
    let sign = if amount_minor < 0 { "-" } else { "" };
    let a = amount_minor.unsigned_abs();
    format!(
        "{currency} {sign}{}.{:0width$}",
        a / div as u64,
        a % div as u64,
        width = digits as usize
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_amounts() {
        assert_eq!(parse_minor("84.50", "CHF"), Some(8450));
        assert_eq!(parse_minor("1'184.4", "CHF"), Some(118_440));
        assert_eq!(parse_minor("84,5", "EUR"), Some(8450));
        assert_eq!(parse_minor("1000", "JPY"), Some(1000));
        assert_eq!(parse_minor("1.234", "CHF"), None);
        assert_eq!(parse_minor("-3", "CHF"), None);
        assert_eq!(parse_minor("abc", "CHF"), None);
        assert_eq!(from_major(84.5, "CHF"), 8450);
        assert_eq!(currency("chf").unwrap(), "CHF");
        assert!(currency("CHFX").is_err());
    }
}
