//! A minimal PDF of JPEG pages: each page shows one image (DCTDecode, so the JPEG bytes go in as
//! they are) filling a page of the image's proportions, 842 pt (A4's height) on its longest side.
//! A page can carry the text read on it, as invisible text over the image (rendering mode 3), so
//! PDF viewers can select and search it. The document info names Homy as the producer, so Homy
//! knows its own scans again ([`parse`]) and can add the text later.

use std::fmt::Write as _;

/// One page: a JPEG and its size in pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub jpeg: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// One channel (DeviceGray) rather than three.
    pub gray: bool,
    /// Lines of text on the page, laid invisibly over the image.
    pub text: Vec<TextBox>,
}

/// A line of text and where it is, in the page image's pixels: `[x1, y1, x2, y2]` from the top
/// left.
#[derive(Debug, Clone, PartialEq)]
pub struct TextBox {
    pub text: String,
    pub bbox: [f32; 4],
}

const LONG_SIDE_PT: f32 = 842.0;
/// The producer Homy's scans carry.
const PRODUCER: &str = "Homy scan";
/// Helvetica's average character width, as a share of the font size: text is stretched to its
/// box, so this only sets the starting width.
const AVG_CHAR_WIDTH: f32 = 0.5;

/// Build the PDF.
pub fn build(pages: &[Page]) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    let mut object = |out: &mut Vec<u8>, body: &[u8]| {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", offsets.len()).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    // 1: catalog, 2: page tree, then three objects per page (page, image, contents), then the
    // font and the document info.
    let font = 3 + 3 * pages.len();
    let info = font + 1;
    object(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>");
    let kids = (0..pages.len()).fold(String::new(), |mut s, i| {
        let _ = write!(s, "{} 0 R ", 3 + 3 * i);
        s
    });
    object(
        &mut out,
        format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()).as_bytes(),
    );
    for (i, p) in pages.iter().enumerate() {
        let (image, contents) = (4 + 3 * i, 5 + 3 * i);
        let scale = LONG_SIDE_PT / p.width.max(p.height).max(1) as f32;
        let (w, h) = (p.width as f32 * scale, p.height as f32 * scale);
        object(
            &mut out,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.2} {h:.2}] \
                 /Resources << /XObject << /Im0 {image} 0 R >> /Font << /F0 {font} 0 R >> >> \
                 /Contents {contents} 0 R >>"
            )
            .as_bytes(),
        );
        let mut img = format!(
            "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /{} \
             /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            p.width,
            p.height,
            if p.gray { "DeviceGray" } else { "DeviceRGB" },
            p.jpeg.len()
        )
        .into_bytes();
        img.extend_from_slice(&p.jpeg);
        img.extend_from_slice(b"\nendstream");
        object(&mut out, &img);
        let mut draw = format!("q {w:.2} 0 0 {h:.2} 0 0 cm /Im0 Do Q").into_bytes();
        for t in &p.text {
            draw.extend_from_slice(&text_op(t, scale, h));
        }
        let mut body = format!("<< /Length {} >>\nstream\n", draw.len()).into_bytes();
        body.extend_from_slice(&draw);
        body.extend_from_slice(b"\nendstream");
        object(&mut out, &body);
    }
    object(
        &mut out,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    );
    object(&mut out, format!("<< /Producer ({PRODUCER}) >>").as_bytes());
    let xref = out.len();
    let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1);
    for o in &offsets {
        let _ = writeln!(table, "{o:010} 00000 n ");
    }
    let _ = write!(
        table,
        "trailer\n<< /Size {} /Root 1 0 R /Info {info} 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        offsets.len() + 1
    );
    out.extend_from_slice(table.as_bytes());
    out
}

/// One line of invisible text, stretched over its box. `scale` turns pixels into points; `h` is
/// the page height in points (PDF's y axis goes up).
fn text_op(t: &TextBox, scale: f32, h: f32) -> Vec<u8> {
    let text = win_ansi(t.text.trim());
    let [x1, y1, x2, y2] = t.bbox;
    let (bw, bh) = ((x2 - x1).max(1.0) * scale, (y2 - y1).max(1.0) * scale);
    if text.is_empty() {
        return Vec::new();
    }
    let size = bh * 0.8;
    let stretch = 100.0 * bw / (size * AVG_CHAR_WIDTH * text.len() as f32);
    // The baseline sits a little above the box's bottom, where descenders go.
    let (x, y) = (x1 * scale, h - y2 * scale + bh * 0.2);
    let mut op = format!("\nBT 3 Tr /F0 {size:.2} Tf {stretch:.1} Tz 1 0 0 1 {x:.2} {y:.2} Tm (")
        .into_bytes();
    for b in text {
        match b {
            b'(' | b')' | b'\\' => op.extend_from_slice(&[b'\\', b]),
            0x20..=0x7e => op.push(b),
            _ => op.extend_from_slice(format!("\\{b:03o}").as_bytes()),
        }
    }
    op.extend_from_slice(b") Tj ET");
    op
}

/// Text in WinAnsiEncoding (Latin-1 plus a few typographic signs); other characters become `?`.
pub(crate) fn win_ansi(s: &str) -> Vec<u8> {
    s.chars()
        .map(|c| match c {
            '€' => 0x80,
            '‚' => 0x82,
            '„' => 0x84,
            '…' => 0x85,
            '•' => 0x95,
            '‘' => 0x91,
            '’' => 0x92,
            '“' => 0x93,
            '”' => 0x94,
            '–' => 0x96,
            '—' => 0x97,
            'œ' => 0x9c,
            'Œ' => 0x8c,
            'Š' => 0x8a,
            'š' => 0x9a,
            'Ÿ' => 0x9f,
            '\t' => b' ',
            c if (' '..='~').contains(&c) || ('\u{a0}'..='\u{ff}').contains(&c) => c as u8,
            _ => b'?',
        })
        .collect()
}

/// The pages of a PDF Homy scanned (see [`build`]), without their text: one marked as a Homy
/// scan, or one made before scans were marked. `None` for any other PDF.
pub fn parse(pdf: &[u8]) -> Option<Vec<Page>> {
    if !is_scan(pdf) && !is_unmarked_scan(pdf) {
        return None;
    }
    let head = b"/Subtype /Image /Width ";
    let mut pages = Vec::new();
    let mut at = 0;
    while let Some(i) = find(&pdf[at..], head) {
        let start = at + i;
        let dict_end = start + find(&pdf[start..], b">>\nstream\n")?;
        let dict = std::str::from_utf8(&pdf[start..dict_end]).ok()?;
        let number = |key: &str| -> Option<usize> {
            let rest = &dict[dict.find(key)? + key.len()..];
            rest.split_whitespace().next()?.parse().ok()
        };
        let (width, height, len) = (number("/Width ")?, number("/Height ")?, number("/Length ")?);
        let data = dict_end + b">>\nstream\n".len();
        let jpeg = pdf.get(data..data + len)?.to_vec();
        pages.push(Page {
            jpeg,
            width: width as u32,
            height: height as u32,
            gray: dict.contains("/DeviceGray"),
            text: Vec::new(),
        });
        at = data + len;
    }
    // Every page is one image: as many as the page tree counts.
    let count = {
        let tree = &pdf[find(pdf, b"<< /Type /Pages ")?..];
        let rest = std::str::from_utf8(&tree[..find(tree, b">>")?]).ok()?;
        rest.split("/Count ").nth(1)?.trim().parse::<usize>().ok()?
    };
    (!pages.is_empty() && pages.len() == count).then_some(pages)
}

/// A scan Homy made before its scans carried a producer: the same layout, with images only (no
/// font, no document info).
fn is_unmarked_scan(pdf: &[u8]) -> bool {
    pdf.starts_with(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>")
        && find(pdf, b"/Im0 Do Q").is_some()
        && find(pdf, b"/Font").is_none()
        && find(pdf, b"/Producer").is_none()
        && find(pdf, b"/Root 1 0 R >>\nstartxref").is_some()
}

/// A PDF Homy made with [`build`].
pub fn is_scan(pdf: &[u8]) -> bool {
    find(pdf, format!("<< /Producer ({PRODUCER}) >>").as_bytes()).is_some()
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::DynamicImage;

    #[test]
    fn builds_a_pdf_that_pdf_readers_open() {
        let page = |w, h, gray: bool| {
            let img = if gray {
                DynamicImage::new_luma8(w, h)
            } else {
                DynamicImage::new_rgb8(w, h)
            };
            Page {
                jpeg: crate::scan::jpeg(&img, 80),
                width: w,
                height: h,
                gray,
                text: Vec::new(),
            }
        };
        let pdf = build(&[page(100, 141, true), page(200, 100, false)]);
        assert!(pdf.starts_with(b"%PDF-1.4"));
        let doc = lopdf_free_check(&pdf);
        assert_eq!(doc, 2);
        // The same reader the documents app uses for text layers accepts it.
        assert!(pdf_extract::extract_text_from_mem(&pdf).is_ok());
    }

    #[test]
    fn the_text_layer_is_found_and_scans_read_back() {
        let img = DynamicImage::new_luma8(1000, 1414);
        let page = Page {
            jpeg: crate::scan::jpeg(&img, 80),
            width: 1000,
            height: 1414,
            gray: true,
            text: vec![
                TextBox {
                    text: "Contrat de bail (résumé)".into(),
                    bbox: [100.0, 100.0, 700.0, 140.0],
                },
                TextBox {
                    text: "Loyer: 1’850 € par mois \\ 漢".into(),
                    bbox: [100.0, 200.0, 800.0, 240.0],
                },
            ],
        };
        let pdf = build(std::slice::from_ref(&page));
        assert_eq!(lopdf_free_check(&pdf), 1);
        let text = pdf_extract::extract_text_from_mem(&pdf).unwrap();
        assert!(text.contains("Contrat de bail (résumé)"), "{text}");
        assert!(text.contains("1’850 € par mois"), "{text}");

        // Homy knows its own scans, and gets their pages back as they were.
        let back = parse(&pdf).unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].jpeg, page.jpeg);
        assert_eq!(
            (back[0].width, back[0].height, back[0].gray),
            (1000, 1414, true)
        );
        let two = build(&[back[0].clone(), back[0].clone()]);
        assert_eq!(parse(&two).unwrap().len(), 2);
        // Any other PDF isn't one.
        assert!(parse(b"%PDF-1.4 something else").is_none());
    }

    /// A scan as Homy wrote them before they were marked: no font, no producer.
    fn unmarked(pages: &[Page]) -> Vec<u8> {
        let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = Vec::new();
        let mut object = |out: &mut Vec<u8>, body: &[u8]| {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", offsets.len()).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        };
        object(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>");
        let kids: String = (0..pages.len())
            .map(|i| format!("{} 0 R ", 3 + 3 * i))
            .collect();
        object(
            &mut out,
            format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()).as_bytes(),
        );
        for (i, p) in pages.iter().enumerate() {
            object(
                &mut out,
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595.00 842.00] \
                     /Resources << /XObject << /Im0 {} 0 R >> >> /Contents {} 0 R >>",
                    4 + 3 * i,
                    5 + 3 * i
                )
                .as_bytes(),
            );
            let mut img = format!(
                "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray \
                 /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
                p.width,
                p.height,
                p.jpeg.len()
            )
            .into_bytes();
            img.extend_from_slice(&p.jpeg);
            img.extend_from_slice(b"\nendstream");
            object(&mut out, &img);
            let draw = "q 595.00 0 0 842.00 0 0 cm /Im0 Do Q";
            object(
                &mut out,
                format!("<< /Length {} >>\nstream\n{draw}\nendstream", draw.len()).as_bytes(),
            );
        }
        let xref = out.len();
        let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1);
        for o in &offsets {
            table.push_str(&format!("{o:010} 00000 n \n"));
        }
        table.push_str(&format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            offsets.len() + 1
        ));
        out.extend_from_slice(table.as_bytes());
        out
    }

    #[test]
    fn scans_from_before_the_mark_are_known_too() {
        let img = DynamicImage::new_luma8(100, 141);
        let page = Page {
            jpeg: crate::scan::jpeg(&img, 80),
            width: 100,
            height: 141,
            gray: true,
            text: Vec::new(),
        };
        let old = unmarked(&[page.clone(), page.clone()]);
        assert!(!is_scan(&old));
        let back = parse(&old).unwrap();
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].jpeg, page.jpeg);
        // Rebuilt, it is marked.
        assert!(is_scan(&build(&back)));
        // A page whose image went missing isn't taken for a scan.
        let mut cut = old.clone();
        let at = find(&cut, b"/Count 2").unwrap();
        cut[at + 7] = b'3';
        assert!(parse(&cut).is_none());
    }

    /// Count the pages and check every xref offset points at its object.
    fn lopdf_free_check(pdf: &[u8]) -> usize {
        let find = |needle: &[u8]| {
            pdf.windows(needle.len())
                .rposition(|w| w == needle)
                .unwrap()
        };
        let tail = String::from_utf8(pdf[find(b"startxref\n")..].to_vec()).unwrap();
        let start: usize = tail.lines().nth(1).unwrap().parse().unwrap();
        let table = String::from_utf8(pdf[start..].to_vec()).unwrap();
        let entries: Vec<usize> = table
            .lines()
            .skip(3)
            .take_while(|l| l.ends_with(" n "))
            .map(|l| l[..10].parse().unwrap())
            .collect();
        for (i, off) in entries.iter().enumerate() {
            assert!(
                pdf[*off..].starts_with(format!("{} 0 obj", i + 1).as_bytes()),
                "object {}",
                i + 1
            );
        }
        pdf.windows(12).filter(|w| w == b"/Type /Page ").count()
    }
}
