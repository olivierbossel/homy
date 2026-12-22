//! Swiss QR-bill (SIX IG QR-bill v2, `SPC`/`0200`) parsing and decoding from images.

use crate::money;
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct QrBill {
    pub iban: String,
    pub creditor: String,
    /// Creditor address on one line (street, building, postcode, town, country).
    pub creditor_address: String,
    /// `None` when the bill leaves the amount open.
    pub amount_minor: Option<i64>,
    pub currency: String,
    /// `QRR`, `SCOR` or `NON`.
    pub reference_type: String,
    pub reference: String,
    pub message: String,
}

/// Parse the text payload of a QR-bill. Returns `None` if it is not a valid `SPC`/`0200` bill.
pub fn parse(payload: &str) -> Option<QrBill> {
    let lines: Vec<&str> = payload
        .split(['\n'])
        .map(|l| l.trim_end_matches('\r'))
        .collect();
    let at = |i: usize| lines.get(i).map(|s| s.trim()).unwrap_or("");
    if at(0) != "SPC" || !at(1).starts_with("02") || at(2) != "1" {
        return None;
    }
    let iban: String = at(3).chars().filter(|c| !c.is_whitespace()).collect();
    if !(iban.starts_with("CH") || iban.starts_with("LI")) || iban.len() != 21 {
        return None;
    }
    let currency = at(19).to_ascii_uppercase();
    if currency != "CHF" && currency != "EUR" {
        return None;
    }
    let amount_minor = match at(18) {
        "" => None,
        a => Some(money::parse_minor(a, &currency)?),
    };
    let address = [at(6), at(7), at(8), at(9), at(10)]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let reference_type = at(27).to_string();
    if !matches!(reference_type.as_str(), "QRR" | "SCOR" | "NON") {
        return None;
    }
    Some(QrBill {
        iban: format_iban(&iban),
        creditor: at(5).to_string(),
        creditor_address: address,
        amount_minor,
        currency,
        reference: format_reference(&reference_type, at(28)),
        reference_type,
        message: at(29).to_string(),
    })
}

/// `CH4431999123000889012` → `CH44 3199 9123 0008 8901 2`.
pub fn format_iban(iban: &str) -> String {
    let compact: String = iban.chars().filter(|c| !c.is_whitespace()).collect();
    compact
        .as_bytes()
        .chunks(4)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

/// QR references are shown as `21 00000 00003 13947 14300 09017` (2 then groups of 5).
fn format_reference(kind: &str, reference: &str) -> String {
    let r: String = reference.chars().filter(|c| !c.is_whitespace()).collect();
    if kind != "QRR" || r.len() != 27 {
        return r;
    }
    let mut out = r[..2].to_string();
    for chunk in r.as_bytes()[2..].chunks(5) {
        out.push(' ');
        out.push_str(&String::from_utf8_lossy(chunk));
    }
    out
}

/// Find and parse a QR-bill in a photo or scan (JPEG/PNG/WebP).
pub fn decode_image(bytes: &[u8]) -> Option<QrBill> {
    let img = image::load_from_memory(bytes).ok()?;
    let img = if img.width().max(img.height()) > 2000 {
        img.resize(2000, 2000, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let mut prepared = rqrr::PreparedImage::prepare(img.to_luma8());
    prepared
        .detect_grids()
        .into_iter()
        .filter_map(|g| g.decode().ok())
        .find_map(|(_, content)| parse(&content))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A payload in the shape of the SIX example bill.
    pub fn sample_payload() -> String {
        [
            "SPC",
            "0200",
            "1",
            "CH4431999123000889012",
            "S",
            "Robert Schneider AG",
            "Rue du Lac",
            "1268",
            "2501",
            "Biel",
            "CH",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "1949.75",
            "CHF",
            "S",
            "Pia-Maria Rutschmann-Schnyder",
            "Grosse Marktgasse",
            "28",
            "9400",
            "Rorschach",
            "CH",
            "QRR",
            "210000000003139471430009017",
            "Order of 15 June 2020",
            "EPD",
        ]
        .join("\n")
    }

    #[test]
    fn parses_six_example() {
        let b = parse(&sample_payload()).unwrap();
        assert_eq!(b.iban, "CH44 3199 9123 0008 8901 2");
        assert_eq!(b.creditor, "Robert Schneider AG");
        assert_eq!(b.creditor_address, "Rue du Lac, 1268, 2501, Biel, CH");
        assert_eq!(b.amount_minor, Some(194_975));
        assert_eq!(b.currency, "CHF");
        assert_eq!(b.reference_type, "QRR");
        assert_eq!(b.reference, "21 00000 00003 13947 14300 09017");
        assert_eq!(b.message, "Order of 15 June 2020");
    }

    #[test]
    fn rejects_other_payloads() {
        assert!(parse("https://example.com").is_none());
        assert!(parse(&sample_payload().replace("CH4431999123000889012", "DE00")).is_none());
        let open_amount = sample_payload().replace("1949.75", "");
        assert_eq!(parse(&open_amount).unwrap().amount_minor, None);
    }

    pub fn qr_png(payload: &str) -> Vec<u8> {
        let code =
            qrcode::QrCode::with_error_correction_level(payload, qrcode::EcLevel::M).unwrap();
        let img = code
            .render::<image::Luma<u8>>()
            .quiet_zone(true)
            .module_dimensions(4, 4)
            .build();
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageLuma8(img)
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }

    #[test]
    fn decodes_from_image() {
        let png = qr_png(&sample_payload());
        let b = decode_image(&png).expect("decoded");
        assert_eq!(b.amount_minor, Some(194_975));
        assert!(decode_image(b"not an image").is_none());
    }
}
