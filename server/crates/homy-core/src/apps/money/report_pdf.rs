//! A plain text PDF on A4 pages: lines of Helvetica, regular or bold, with an optional amount
//! aligned on the right. Enough for a report to print or keep with a tax return.

use crate::scan::pdf::win_ansi;
use std::fmt::Write as _;

/// One line of the report.
#[derive(Debug, Clone, Default)]
pub struct Line {
    pub text: String,
    /// Shown on the right of the line.
    pub right: String,
    pub size: f32,
    pub bold: bool,
    /// Space left above the line, in points.
    pub gap: f32,
}

impl Line {
    pub fn new(text: impl Into<String>) -> Self {
        Line {
            text: text.into(),
            size: 10.0,
            ..Default::default()
        }
    }
    pub fn right(mut self, r: impl Into<String>) -> Self {
        self.right = r.into();
        self
    }
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
    pub fn size(mut self, s: f32) -> Self {
        self.size = s;
        self
    }
    pub fn gap(mut self, g: f32) -> Self {
        self.gap = g;
        self
    }
}

const W: f32 = 595.0;
const H: f32 = 842.0;
const MARGIN: f32 = 50.0;
/// Helvetica's average character width, as a share of the size: long lines are cut to fit.
const AVG: f32 = 0.5;

fn escape(text: &str) -> String {
    let mut out = String::new();
    for b in win_ansi(text) {
        match b {
            b'(' | b')' | b'\\' => {
                out.push('\\');
                out.push(b as char);
            }
            0x20..=0x7e => out.push(b as char),
            _ => {
                let _ = write!(out, "\\{b:03o}");
            }
        }
    }
    out
}

/// Cut `text` to what fits in `width` points at `size`.
fn fit(text: &str, size: f32, width: f32) -> String {
    let max = (width / (size * AVG)).floor().max(1.0) as usize;
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let mut s: String = text.chars().take(max.saturating_sub(1)).collect();
        s.push('…');
        s
    }
}

/// Lay the lines out on pages, with `footer` at the bottom of every page.
fn pages(lines: &[Line], footer: &str) -> Vec<String> {
    let mut pages = vec![];
    let mut page = String::new();
    let mut y = H - MARGIN;
    let mut n = 1;
    let finish = |page: &mut String, n: usize| {
        let f = format!("{footer} · {n}");
        let _ = writeln!(
            page,
            "BT /F0 7 Tf {MARGIN} 30 Td ({}) Tj ET",
            escape(&fit(&f, 7.0, W - 2.0 * MARGIN))
        );
        std::mem::take(page)
    };
    for l in lines {
        let step = l.size * 1.4 + l.gap;
        if y - step < MARGIN {
            pages.push(finish(&mut page, n));
            n += 1;
            y = H - MARGIN;
        }
        y -= step;
        let font = if l.bold { "F1" } else { "F0" };
        let right_w = if l.right.is_empty() {
            0.0
        } else {
            l.right.chars().count() as f32 * l.size * 0.55 + 12.0
        };
        let text = fit(&l.text, l.size, W - 2.0 * MARGIN - right_w);
        let _ = writeln!(
            page,
            "BT /{font} {:.1} Tf {MARGIN} {y:.1} Td ({}) Tj ET",
            l.size,
            escape(&text)
        );
        if !l.right.is_empty() {
            // Digits are 0.556 em in Helvetica; align on the right margin.
            let x = W - MARGIN - l.right.chars().count() as f32 * l.size * 0.556;
            let _ = writeln!(
                page,
                "BT /{font} {:.1} Tf {x:.1} {y:.1} Td ({}) Tj ET",
                l.size,
                escape(&l.right)
            );
        }
    }
    pages.push(finish(&mut page, n));
    pages
}

/// The PDF of `lines`, titled `title`.
pub fn build(title: &str, lines: &[Line], footer: &str) -> Vec<u8> {
    let contents = pages(lines, footer);
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    let mut object = |out: &mut Vec<u8>, body: &[u8]| {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", offsets.len()).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    // 1 catalog, 2 page tree, 3 regular font, 4 bold font, 5 info, then a page and its contents.
    let kids = (0..contents.len()).fold(String::new(), |mut s, i| {
        let _ = write!(s, "{} 0 R ", 6 + 2 * i);
        s
    });
    object(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>");
    object(
        &mut out,
        format!(
            "<< /Type /Pages /Kids [{kids}] /Count {} >>",
            contents.len()
        )
        .as_bytes(),
    );
    object(
        &mut out,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    );
    object(
        &mut out,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>",
    );
    object(
        &mut out,
        format!("<< /Title ({}) /Producer (Homy) >>", escape(title)).as_bytes(),
    );
    for (i, c) in contents.iter().enumerate() {
        object(
            &mut out,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] \
                 /Resources << /Font << /F0 3 0 R /F1 4 0 R >> >> /Contents {} 0 R >>",
                7 + 2 * i
            )
            .as_bytes(),
        );
        let mut body = format!("<< /Length {} >>\nstream\n", c.len()).into_bytes();
        body.extend_from_slice(c.as_bytes());
        body.extend_from_slice(b"\nendstream");
        object(&mut out, &body);
    }
    let xref = out.len();
    let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1);
    for o in &offsets {
        let _ = writeln!(table, "{o:010} 00000 n ");
    }
    let _ = write!(
        table,
        "trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        offsets.len() + 1
    );
    out.extend_from_slice(table.as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_reports_go_over_several_pages_and_read_back() {
        let lines: Vec<Line> = (0..120)
            .map(|i| Line::new(format!("Ligne n° {i} (été)")).right("CHF 12.50"))
            .collect();
        let pdf = build("Rapport", &lines, "Indicatif");
        assert!(pdf.starts_with(b"%PDF-1.4"));
        let text = pdf_extract::extract_text_from_mem(&pdf).expect("a PDF readers open");
        assert!(text.contains("Ligne n° 119 (été)"), "{text}");
        assert!(text.contains("Indicatif"));
        assert!(String::from_utf8_lossy(&pdf).contains("/Count 3"));
    }
}
