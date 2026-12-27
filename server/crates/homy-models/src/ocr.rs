//! Reading text in images (PaddleOCR PP-OCR): a DB detector finds text lines, a CTC recogniser
//! reads each one. Expects `det.onnx`, `rec.onnx` and `dict.txt` (one character per line).
//!
//! Detection is run on the page scaled so its longest side is at most `DET_MAX_SIDE`; each line is
//! cut out of the full-size image along its rotated box, so small print keeps its resolution.

use crate::{Data, Input, ModelError, ModelSpec, Result, Runtime};
use image::{DynamicImage, RgbImage, imageops::FilterType};
use imageproc::point::Point;
use imageproc::region_labelling::{Connectivity, connected_components};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// Longest side the detector sees. Larger finds smaller print, at a cost.
const DET_MAX_SIDE: u32 = 1600;
const DET_MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const DET_STD: [f32; 3] = [0.229, 0.224, 0.225];
/// A pixel is text above this probability.
const DET_THRESHOLD: f32 = 0.3;
/// A region is a line when its mean probability is above this.
const BOX_THRESHOLD: f32 = 0.6;
/// How far a region grows back to the line's real size (DB shrinks text regions).
const UNCLIP_RATIO: f32 = 1.5;
/// Recognised text below this confidence is dropped.
const REC_THRESHOLD: f32 = 0.5;
/// Widest line image the recogniser gets.
const REC_MAX_WIDTH: u32 = 2400;

/// A line of text and where it is, in the image's pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLine {
    pub text: String,
    pub score: f32,
    /// `[x1, y1, x2, y2]`.
    pub bbox: [f32; 4],
}

/// What was read in one image, in reading order.
#[derive(Debug, Clone, Default)]
pub struct OcrPage {
    pub lines: Vec<TextLine>,
}

impl OcrPage {
    /// The text, one line per printed line (pieces on the same line joined by a space).
    pub fn text(&self) -> String {
        reading_order(&self.lines)
            .into_iter()
            .map(|row| {
                row.iter()
                    .map(|l| l.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Group pieces into printed lines (top to bottom), each sorted left to right.
pub fn reading_order(lines: &[TextLine]) -> Vec<Vec<&TextLine>> {
    let mut sorted: Vec<&TextLine> = lines.iter().collect();
    let cy = |l: &TextLine| (l.bbox[1] + l.bbox[3]) / 2.0;
    let h = |l: &TextLine| (l.bbox[3] - l.bbox[1]).max(1.0);
    sorted.sort_by(|a, b| cy(a).total_cmp(&cy(b)));
    let mut rows: Vec<Vec<&TextLine>> = Vec::new();
    for l in sorted {
        let joins = rows.last().is_some_and(|row| {
            let last = row[row.len() - 1];
            (cy(l) - cy(last)).abs() < 0.5 * h(l).min(h(last))
        });
        if joins {
            rows.last_mut().unwrap().push(l);
        } else {
            rows.push(vec![l]);
        }
    }
    for row in &mut rows {
        row.sort_by(|a, b| a.bbox[0].total_cmp(&b.bbox[0]));
    }
    rows
}

/// A rotated text box: top-left, top-right, bottom-right, bottom-left.
pub type Quad = [[f32; 2]; 4];

/// Decode a recogniser output (`steps` × `classes` probabilities): best class per step, repeats
/// and blanks (class 0) removed. Class `i` is `dict[i - 1]`; the class after the dictionary is a
/// space. Returns the text and its mean confidence.
pub fn ctc_decode(probs: &[f32], classes: usize, dict: &[String]) -> (String, f32) {
    let mut text = String::new();
    let mut scores = Vec::new();
    let mut prev = 0usize;
    for step in probs.chunks(classes) {
        let (best, p) =
            step.iter().enumerate().fold(
                (0, f32::MIN),
                |b, (i, p)| if *p > b.1 { (i, *p) } else { b },
            );
        if best != 0 && best != prev {
            match dict.get(best - 1) {
                Some(c) => text.push_str(c),
                None => text.push(' '),
            }
            scores.push(p);
        }
        prev = best;
    }
    let score = if scores.is_empty() {
        0.0
    } else {
        scores.iter().sum::<f32>() / scores.len() as f32
    };
    (text.trim().to_string(), score)
}

/// Order four corners as top-left, top-right, bottom-right, bottom-left.
pub fn order_quad(mut p: [[f32; 2]; 4]) -> Quad {
    p.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let (mut left, mut right) = ([p[0], p[1]], [p[2], p[3]]);
    left.sort_by(|a, b| a[1].total_cmp(&b[1]));
    right.sort_by(|a, b| a[1].total_cmp(&b[1]));
    [left[0], right[0], right[1], left[1]]
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// Grow a rectangle by `d` on every side.
fn grow(q: &Quad, d: f32) -> Quad {
    let c = [
        q.iter().map(|p| p[0]).sum::<f32>() / 4.0,
        q.iter().map(|p| p[1]).sum::<f32>() / 4.0,
    ];
    // Unit vectors along the width (tl→tr) and the height (tl→bl).
    let w = dist(q[0], q[1]).max(1e-3);
    let h = dist(q[0], q[3]).max(1e-3);
    let u = [(q[1][0] - q[0][0]) / w, (q[1][1] - q[0][1]) / w];
    let v = [(q[3][0] - q[0][0]) / h, (q[3][1] - q[0][1]) / h];
    let (hw, hh) = (w / 2.0 + d, h / 2.0 + d);
    let at = |su: f32, sv: f32| {
        [
            c[0] + su * hw * u[0] + sv * hh * v[0],
            c[1] + su * hw * u[1] + sv * hh * v[1],
        ]
    };
    [at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)]
}

/// Find text boxes in a `w`×`h` probability map. Boxes are in map pixels.
pub fn boxes(prob: &[f32], w: u32, h: u32) -> Vec<(Quad, f32)> {
    let mask = image::GrayImage::from_fn(w, h, |x, y| {
        image::Luma([u8::from(prob[(y * w + x) as usize] > DET_THRESHOLD)])
    });
    let labels = connected_components(&mask, Connectivity::Eight, image::Luma([0u8]));
    let mut regions: HashMap<u32, (Vec<Point<i32>>, f32)> = HashMap::new();
    for (x, y, l) in labels.enumerate_pixels() {
        if l.0[0] == 0 {
            continue;
        }
        let r = regions.entry(l.0[0]).or_default();
        r.0.push(Point::new(x as i32, y as i32));
        r.1 += prob[(y * w + x) as usize];
    }
    let mut out = Vec::new();
    for (points, sum) in regions.into_values() {
        if points.len() < 6 {
            continue;
        }
        let score = sum / points.len() as f32;
        if score < BOX_THRESHOLD {
            continue;
        }
        let rect = imageproc::geometry::min_area_rect(&points);
        // Pixel centers to pixel edges: a one-pixel-wide region is one pixel wide.
        let q = order_quad(rect.map(|p| [p.x as f32 + 0.5, p.y as f32 + 0.5]));
        let q = grow(&q, 0.5);
        let (bw, bh) = (dist(q[0], q[1]), dist(q[0], q[3]));
        if bw.min(bh) < 3.0 {
            continue;
        }
        let d = bw * bh * UNCLIP_RATIO / (2.0 * (bw + bh));
        out.push((grow(&q, d), score));
    }
    out
}

/// Bilinear sample, clamped at the edges.
fn sample(img: &RgbImage, x: f32, y: f32) -> [f32; 3] {
    let (w, h) = (img.width() as i64, img.height() as i64);
    let (x, y) = (
        x.clamp(0.0, (w - 1) as f32) as f64,
        y.clamp(0.0, (h - 1) as f32) as f64,
    );
    let (x0, y0) = (x.floor() as i64, y.floor() as i64);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = ((x - x0 as f64) as f32, (y - y0 as f64) as f32);
    let p = |x: i64, y: i64| img.get_pixel(x as u32, y as u32).0;
    let (a, b, c, d) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
    std::array::from_fn(|i| {
        let top = a[i] as f32 * (1.0 - fx) + b[i] as f32 * fx;
        let bottom = c[i] as f32 * (1.0 - fx) + d[i] as f32 * fx;
        top * (1.0 - fy) + bottom * fy
    })
}

/// Cut a line out along its box, `height` pixels high, as BGR planes normalised to [-1, 1].
/// Returns the planes and the width.
fn line_input(img: &RgbImage, q: &Quad, height: u32) -> (Vec<f32>, u32) {
    let (mut w, mut h) = (dist(q[0], q[1]), dist(q[0], q[3]));
    // Upright text that is much taller than wide is read turned a quarter.
    let q = if h >= 1.5 * w {
        std::mem::swap(&mut w, &mut h);
        [q[3], q[0], q[1], q[2]]
    } else {
        *q
    };
    let width = ((height as f32 * w / h.max(1.0)).ceil() as u32).clamp(8, REC_MAX_WIDTH);
    let n = (width * height) as usize;
    let mut planes = vec![0f32; 3 * n];
    for v in 0..height {
        for u in 0..width {
            let (s, t) = (
                (u as f32 + 0.5) / width as f32,
                (v as f32 + 0.5) / height as f32,
            );
            let x = q[0][0] + s * (q[1][0] - q[0][0]) + t * (q[3][0] - q[0][0]);
            let y = q[0][1] + s * (q[1][1] - q[0][1]) + t * (q[3][1] - q[0][1]);
            let px = sample(img, x, y);
            let i = (v * width + u) as usize;
            for (c, ch) in [2usize, 1, 0].into_iter().enumerate() {
                planes[c * n + i] = (px[ch] / 255.0 - 0.5) / 0.5;
            }
        }
    }
    (planes, width)
}

/// The detector's input: BGR planes, sides multiples of 32. Returns the planes, their size and
/// the scale from image to input.
fn det_input(img: &RgbImage) -> (Vec<f32>, u32, u32, f32) {
    let (w, h) = img.dimensions();
    let scale = (DET_MAX_SIDE as f32 / w.max(h) as f32).min(1.0);
    let round = |v: f32| (((v / 32.0).round() as u32) * 32).max(32);
    let (dw, dh) = (round(w as f32 * scale), round(h as f32 * scale));
    let resized = image::imageops::resize(img, dw, dh, FilterType::Triangle);
    let n = (dw * dh) as usize;
    let mut planes = vec![0f32; 3 * n];
    for (i, p) in resized.pixels().enumerate() {
        for (c, ch) in [2usize, 1, 0].into_iter().enumerate() {
            planes[c * n + i] = (p.0[ch] as f32 / 255.0 - DET_MEAN[c]) / DET_STD[c];
        }
    }
    (planes, dw, dh, dw as f32 / w as f32)
}

/// Dictionaries, read once per model folder.
fn dict(rt: &Runtime, spec: &ModelSpec) -> Result<Arc<Vec<String>>> {
    static CACHE: OnceLock<Mutex<HashMap<std::path::PathBuf, Arc<Vec<String>>>>> = OnceLock::new();
    let path = rt.store().path(&spec.id, "dict.txt");
    let cache = CACHE.get_or_init(Default::default);
    if let Some(d) = cache.lock().unwrap().get(&path) {
        return Ok(d.clone());
    }
    let text = std::fs::read_to_string(&path)?;
    let d: Arc<Vec<String>> = Arc::new(
        text.lines()
            .map(|l| l.trim_end_matches('\r').to_string())
            .collect(),
    );
    cache.lock().unwrap().insert(path, d.clone());
    Ok(d)
}

impl Runtime {
    /// Read the text in an image.
    pub async fn ocr(&self, spec: &ModelSpec, img: &DynamicImage) -> Result<OcrPage> {
        let dict = dict(self, spec)?;
        let rgb = img.to_rgb8();
        let (planes, dw, dh, scale) = det_input(&rgb);
        let out = self
            .run(
                spec,
                "det.onnx",
                vec![Input {
                    shape: vec![1, 3, dh as i64, dw as i64],
                    data: Data::F32(planes),
                }],
            )
            .await?;
        let map = out
            .into_iter()
            .next()
            .ok_or_else(|| ModelError::Runtime("the detector returned nothing".into()))?;
        let (mw, mh) = match map.shape.as_slice() {
            [.., h, w] => (*w as u32, *h as u32),
            _ => return Err(ModelError::Runtime("unexpected detector output".into())),
        };
        if map.data.len() < (mw * mh) as usize {
            return Err(ModelError::Runtime("unexpected detector output".into()));
        }
        let (sx, sy) = (dw as f32 / mw as f32 / scale, dh as f32 / mh as f32 / scale);
        let height = match self.input_shape(spec, "rec.onnx")?.get(2) {
            Some(h) if *h > 0 => *h as u32,
            _ => 48,
        };

        let mut lines = Vec::new();
        for (q, _) in boxes(&map.data, mw, mh) {
            let q: Quad = q.map(|p| [p[0] * sx, p[1] * sy]);
            let (planes, width) = line_input(&rgb, &q, height);
            let out = self
                .run(
                    spec,
                    "rec.onnx",
                    vec![Input {
                        shape: vec![1, 3, height as i64, width as i64],
                        data: Data::F32(planes),
                    }],
                )
                .await?;
            let Some(o) = out.into_iter().next() else {
                continue;
            };
            let classes = *o.shape.last().unwrap_or(&0) as usize;
            if classes == 0 {
                continue;
            }
            let (text, score) = ctc_decode(&o.data, classes, &dict);
            if text.is_empty() || score < REC_THRESHOLD {
                continue;
            }
            let xs = q.map(|p| p[0]);
            let ys = q.map(|p| p[1]);
            let min = |v: [f32; 4]| v.into_iter().fold(f32::MAX, f32::min);
            let max = |v: [f32; 4]| v.into_iter().fold(f32::MIN, f32::max);
            lines.push(TextLine {
                text,
                score,
                bbox: [min(xs), min(ys), max(xs), max(ys)],
            });
        }
        let lines = reading_order(&lines)
            .into_iter()
            .flatten()
            .cloned()
            .collect();
        Ok(OcrPage { lines })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, bbox: [f32; 4]) -> TextLine {
        TextLine {
            text: text.into(),
            score: 1.0,
            bbox,
        }
    }

    #[test]
    fn ctc_drops_blanks_and_repeats() {
        let dict: Vec<String> = ["a", "b"].iter().map(|s| s.to_string()).collect();
        // classes: blank, a, b, space
        let step = |c: usize| {
            let mut v = vec![0.0; 4];
            v[c] = 0.9;
            v
        };
        let probs: Vec<f32> = [1, 1, 0, 1, 3, 2, 2].into_iter().flat_map(step).collect();
        let (text, score) = ctc_decode(&probs, 4, &dict);
        assert_eq!(text, "aa b");
        assert!((score - 0.9).abs() < 1e-6);
    }

    #[test]
    fn pieces_are_read_in_order() {
        let page = OcrPage {
            lines: vec![
                line("84.50", [300.0, 52.0, 380.0, 78.0]),
                line("Total", [10.0, 50.0, 90.0, 80.0]),
                line("Facture", [10.0, 0.0, 120.0, 30.0]),
            ],
        };
        assert_eq!(page.text(), "Facture\nTotal 84.50");
    }

    #[test]
    fn quads_are_ordered() {
        let q = order_quad([[10.0, 5.0], [0.0, 0.0], [0.0, 5.0], [10.0, 0.0]]);
        assert_eq!(q, [[0.0, 0.0], [10.0, 0.0], [10.0, 5.0], [0.0, 5.0]]);
    }

    #[test]
    fn a_text_region_becomes_a_grown_box() {
        let (w, h) = (40u32, 20u32);
        let mut prob = vec![0f32; (w * h) as usize];
        for y in 8..12 {
            for x in 5..35 {
                prob[(y * w + x) as usize] = 0.9;
            }
        }
        let found = boxes(&prob, w, h);
        assert_eq!(found.len(), 1);
        let (q, score) = found[0];
        assert!((score - 0.9).abs() < 1e-6);
        // 30×4 grows by 30·4·1.5 / (2·34) ≈ 2.6 on each side.
        assert!(q[0][0] < 3.0 && q[1][0] > 37.0, "{q:?}");
        assert!(q[0][1] < 6.0 && q[3][1] > 14.0, "{q:?}");
    }

    /// Reads a real page with PaddleOCR models when `HOMY_TEST_OCR_DIR` names a folder holding
    /// `det.onnx`, `rec.onnx`, `dict.txt` and `facture.png` (see the self-hosting docs).
    #[tokio::test]
    async fn reads_a_french_invoice() {
        let Ok(dir) = std::env::var("HOMY_TEST_OCR_DIR") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        let root = std::env::temp_dir().join(format!("homy-ocr-{}", std::process::id()));
        let model_dir = root.join("ocr");
        std::fs::create_dir_all(&model_dir).unwrap();
        let mut files = Vec::new();
        for name in ["det.onnx", "rec.onnx", "dict.txt"] {
            let to = model_dir.join(name);
            if !to.exists() {
                std::fs::copy(dir.join(name), &to).unwrap();
            }
            files.push(crate::ModelFile {
                name: name.into(),
                url: "file:///unused".into(),
                sha256: "0".repeat(64),
                size: std::fs::metadata(&to).unwrap().len(),
                test_shape: None,
            });
        }
        let spec = ModelSpec {
            llm: None,
            tests: None,
            id: "ocr".into(),
            name: "OCR".into(),
            description: String::new(),
            capabilities: vec![crate::Capability::Ocr],
            default_for: vec![],
            tag_min: None,
            search_min: None,
            query_prefix: String::new(),
            passage_prefix: String::new(),
            license: String::new(),
            license_url: String::new(),
            commercial_use: true,
            source: String::new(),
            files,
        };
        let rt = Runtime::new(crate::Store::new(&root), 1, 4);
        for image in ["facture.png", "facture-tilt.jpg"] {
            let Ok(img) = image::open(dir.join(image)) else {
                continue;
            };
            let text = rt.ocr(&spec, &img).await.unwrap().text();
            println!("{image}:\n{text}");
            for want in ["Facture", "Électricité", "84.50", "31.12.2026", "échéance"] {
                assert!(text.contains(want), "{want} not in {text}");
            }
        }
    }
}
