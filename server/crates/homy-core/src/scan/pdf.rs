//! A minimal PDF of JPEG pages: each page shows one image (DCTDecode, so the JPEG bytes go in as
//! they are) filling a page of the image's proportions, 842 pt (A4's height) on its longest side.

use std::fmt::Write as _;

/// One page: a JPEG and its size in pixels.
pub struct Page {
    pub jpeg: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// One channel (DeviceGray) rather than three.
    pub gray: bool,
}

const LONG_SIDE_PT: f32 = 842.0;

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
    // 1: catalog, 2: page tree, then three objects per page: page, image, contents.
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
                 /Resources << /XObject << /Im0 {image} 0 R >> >> /Contents {contents} 0 R >>"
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
        let draw = format!("q {w:.2} 0 0 {h:.2} 0 0 cm /Im0 Do Q");
        object(
            &mut out,
            format!("<< /Length {} >>\nstream\n{draw}\nendstream", draw.len()).as_bytes(),
        );
    }
    let xref = out.len();
    let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1);
    for o in &offsets {
        let _ = writeln!(table, "{o:010} 00000 n ");
    }
    let _ = write!(
        table,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        offsets.len() + 1
    );
    out.extend_from_slice(table.as_bytes());
    out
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
            }
        };
        let pdf = build(&[page(100, 141, true), page(200, 100, false)]);
        assert!(pdf.starts_with(b"%PDF-1.4"));
        let doc = lopdf_free_check(&pdf);
        assert_eq!(doc, 2);
        // The same reader the documents app uses for text layers accepts it.
        assert!(pdf_extract::extract_text_from_mem(&pdf).is_ok());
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
