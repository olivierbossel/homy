//! Telling photos of paper (letters, receipts, forms) from other photos with plain image maths, no
//! model: a page is a large area of flat, bright, nearly colourless background covered with small
//! dark strokes. It is a guess, good enough to suggest, not to act on.

use image::{DynamicImage, imageops::FilterType};

/// Longest side of the image measured: small print still leaves strokes.
const SIZE: u32 = 768;
/// Side of the square cells the image is cut into.
const CELL: usize = 16;
/// Share of the image a page must cover: a receipt in the middle of a photo is narrow.
const MIN_PAPER: f32 = 0.12;
/// Share of the page that must be printed.
const MIN_PRINT: f32 = 0.2;
/// How much of its convex outline a page fills: paper has straight edges, a sky or snow doesn't.
const MIN_FILL: f32 = 0.76;

/// The largest patch of an image that looks like paper.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Paper {
    /// Its share of the image.
    pub paper: f32,
    /// The share of it with print.
    pub print: f32,
    /// The share of its convex outline it fills.
    pub fill: f32,
}

impl Paper {
    pub fn is_document(&self) -> bool {
        self.paper >= MIN_PAPER && self.print >= MIN_PRINT && self.fill >= MIN_FILL
    }
}

/// Whether a photo looks like one of a document.
pub fn looks_like_document(img: &DynamicImage) -> bool {
    measure(img).is_document()
}

pub fn measure(img: &DynamicImage) -> Paper {
    let img = if img.width().max(img.height()) > SIZE {
        img.resize(SIZE, SIZE, FilterType::Triangle)
    } else {
        img.clone()
    }
    .to_rgb8();
    let (cols, rows) = (img.width() as usize / CELL, img.height() as usize / CELL);
    let mut cells = Vec::with_capacity(cols * rows);
    for cy in 0..rows {
        for cx in 0..cols {
            let mut luma = [[0f32; CELL]; CELL];
            let mut chroma = [[0f32; CELL]; CELL];
            for (y, x) in (0..CELL).flat_map(|y| (0..CELL).map(move |x| (y, x))) {
                let p = img
                    .get_pixel((cx * CELL + x) as u32, (cy * CELL + y) as u32)
                    .0
                    .map(f32::from);
                luma[y][x] = 0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2];
                chroma[y][x] = p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]);
            }
            cells.push(cell(&luma, &chroma));
        }
    }
    largest_patch(&cells, cols)
}

/// The largest group of touching paper cells.
fn largest_patch(cells: &[Kind], cols: usize) -> Paper {
    let mut seen = vec![false; cells.len()];
    let mut best = Paper::default();
    for start in 0..cells.len() {
        if seen[start] || cells[start] == Kind::Other {
            continue;
        }
        seen[start] = true;
        let mut patch = vec![start];
        let mut next = 0;
        while let Some(&i) = patch.get(next) {
            next += 1;
            let x = i % cols;
            let around = [
                (x > 0).then(|| i - 1),
                (x + 1 < cols).then_some(i + 1),
                i.checked_sub(cols),
                Some(i + cols).filter(|&j| j < cells.len()),
            ];
            for j in around.into_iter().flatten() {
                if !seen[j] && cells[j] != Kind::Other {
                    seen[j] = true;
                    patch.push(j);
                }
            }
        }
        let share = patch.len() as f32 / cells.len() as f32;
        if share > best.paper {
            let printed = patch.iter().filter(|&&i| cells[i] == Kind::Printed).count();
            best = Paper {
                paper: share,
                print: printed as f32 / patch.len() as f32,
                fill: patch.len() as f32 / outline_area(&patch, cols),
            };
        }
    }
    best
}

/// The area, in cells, of the convex outline around some cells.
fn outline_area(patch: &[usize], cols: usize) -> f32 {
    let mut corners: Vec<(i64, i64)> = patch
        .iter()
        .flat_map(|&i| {
            let (x, y) = ((i % cols) as i64, (i / cols) as i64);
            [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]
        })
        .collect();
    corners.sort_unstable();
    corners.dedup();
    let cross = |o: (i64, i64), a: (i64, i64), b: (i64, i64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    // Andrew's monotone chain: the lower side, then the upper one.
    let half = |points: &mut dyn Iterator<Item = (i64, i64)>| {
        let mut h: Vec<(i64, i64)> = Vec::new();
        for p in points {
            while h.len() >= 2 && cross(h[h.len() - 2], h[h.len() - 1], p) <= 0 {
                h.pop();
            }
            h.push(p);
        }
        h.pop();
        h
    };
    let mut hull = half(&mut corners.iter().copied());
    hull.extend(half(&mut corners.iter().rev().copied()));
    let twice: i64 = (0..hull.len())
        .map(|i| {
            let (a, b) = (hull[i], hull[(i + 1) % hull.len()]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum();
    twice.abs() as f32 / 2.0
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Other,
    Bare,
    Printed,
}

fn cell(luma: &[[f32; CELL]; CELL], chroma: &[[f32; CELL]; CELL]) -> Kind {
    const N: f32 = (CELL * CELL) as f32;
    let mut sorted: Vec<f32> = luma.iter().flatten().copied().collect();
    sorted.sort_by(f32::total_cmp);
    let ground = sorted[CELL * CELL * 85 / 100];
    if ground < 80.0 {
        return Kind::Other;
    }
    // The background around the strokes: flat, and close to grey.
    let (mut flat, mut colour) = (0f32, 0f32);
    for (l, c) in luma.iter().flatten().zip(chroma.iter().flatten()) {
        if (l - ground).abs() <= ground * 0.08 {
            flat += 1.0;
            colour += c;
        }
    }
    if flat / N < 0.3 || colour / flat > ground * 0.4 {
        return Kind::Other;
    }
    let ink = |l: f32| l < ground * 0.8;
    let inked = luma.iter().flatten().filter(|l| ink(**l)).count() as f32 / N;
    // Letters switch between ink and paper many times along a line; an edge does it once.
    let switches: usize = luma
        .iter()
        .map(|row| row.windows(2).filter(|w| ink(w[0]) != ink(w[1])).count())
        .sum();
    if (0.03..=0.5).contains(&inked) && switches >= CELL * 5 / 4 {
        Kind::Printed
    } else {
        Kind::Bare
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    /// A page with lines of short strokes, on a dark table.
    fn page(w: u32, h: u32, printed: bool) -> DynamicImage {
        DynamicImage::ImageRgb8(RgbImage::from_fn(w, h, |x, y| {
            let on_page = (w / 5..w * 4 / 5).contains(&x) && (h / 10..h * 9 / 10).contains(&y);
            let margin = (w / 4..w * 3 / 4).contains(&x) && (h / 7..h * 6 / 7).contains(&y);
            match (on_page, printed && margin && y % 10 < 5 && x % 5 < 2) {
                (false, _) => Rgb([60, 45, 35]),
                (true, true) => Rgb([40, 40, 45]),
                (true, false) => Rgb([235, 232, 225]),
            }
        }))
    }

    #[test]
    fn a_printed_page_is_a_document_a_blank_one_is_not() {
        assert!(looks_like_document(&page(600, 760, true)));
        assert!(!looks_like_document(&page(600, 760, false)));
    }

    #[test]
    fn a_scene_or_a_tiny_image_is_not_a_document() {
        let sky = DynamicImage::ImageRgb8(RgbImage::from_fn(640, 480, |x, y| {
            if y < 200 + (x / 8) % 60 {
                Rgb([210, 220, 235])
            } else {
                Rgb([60, 90, 50])
            }
        }));
        assert!(!looks_like_document(&sky));
        assert!(!looks_like_document(&DynamicImage::new_rgb8(5, 5)));
    }

    #[test]
    fn among_the_demo_photos_only_the_receipt_is_a_document() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../dev/seed/assets/photos");
        let mut found = Vec::new();
        for f in std::fs::read_dir(dir).unwrap() {
            let path = f.unwrap().path();
            if path.extension().is_some_and(|e| e == "jpg")
                && looks_like_document(&image::open(&path).unwrap())
            {
                found.push(path.file_name().unwrap().to_owned());
            }
        }
        assert_eq!(found, ["receipt.jpg"]);
    }

    #[test]
    fn a_square_patch_fills_its_outline_a_cross_does_not() {
        let square = [0, 1, 5, 6];
        assert_eq!(outline_area(&square, 5), 4.0);
        let cross = [2, 7, 10, 11, 12, 13, 14, 17, 22];
        assert!((9.0 / outline_area(&cross, 5)) < MIN_FILL);
    }
}
