//! Make a straightened page look scanned. The paper's own brightness is estimated at every point
//! (a shrunk copy where the text is wiped out by a maximum filter, then blurred), and each colour
//! channel is divided by it: shadows, uneven light and a colour cast all go, and the paper turns
//! white. A levels curve then cleans the paper and darkens the ink.

use image::{DynamicImage, GrayImage, Luma, RgbImage, imageops::FilterType};
use imageproc::{
    contrast::otsu_level,
    filter::gaussian_blur_f32,
    morphology::{Mask, grayscale_dilate},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// How a page is rendered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Colour when the page has coloured ink, grey otherwise.
    #[default]
    Auto,
    Color,
    Gray,
    /// Black and white: smallest files, crisp text.
    Bw,
    /// The straightened photo, untouched (for photos, drawings, or when enhancing goes wrong).
    Original,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Auto => "auto",
            Mode::Color => "color",
            Mode::Gray => "gray",
            Mode::Bw => "bw",
            Mode::Original => "original",
        }
    }

    pub fn parse(s: &str) -> Option<Mode> {
        serde_json::from_value(serde_json::Value::String(s.into())).ok()
    }
}

/// The paper's brightness is estimated on a copy this big on its longest side.
const BACKGROUND: u32 = 200;
/// Anything at least this bright (once the light is evened out) is paper, and turns white.
const WHITE: f32 = 222.0;

/// Enhance a straightened page.
pub fn enhance(page: RgbImage, mode: Mode) -> DynamicImage {
    if mode == Mode::Original {
        return DynamicImage::ImageRgb8(page);
    }
    let flat = even_out(&page);
    let mode = match mode {
        Mode::Auto if colourful(&flat) => Mode::Color,
        Mode::Auto => Mode::Gray,
        m => m,
    };
    match mode {
        Mode::Color => DynamicImage::ImageRgb8(flat),
        Mode::Bw => {
            DynamicImage::ImageLuma8(black_and_white(&DynamicImage::ImageRgb8(flat).to_luma8()))
        }
        _ => DynamicImage::ImageLuma8(DynamicImage::ImageRgb8(flat).to_luma8()),
    }
}

/// Divide each channel by the paper's brightness, then apply the levels curve.
fn even_out(page: &RgbImage) -> RgbImage {
    let (w, h) = page.dimensions();
    let small = image::imageops::resize(
        page,
        (w * BACKGROUND / w.max(h)).max(8),
        (h * BACKGROUND / w.max(h)).max(8),
        FilterType::Triangle,
    );
    let (sw, sh) = small.dimensions();
    let disc = Mask::disk(5);
    let mut background = RgbImage::new(sw, sh);
    for c in 0..3 {
        let channel = GrayImage::from_fn(sw, sh, |x, y| Luma([small.get_pixel(x, y).0[c]]));
        let paper = gaussian_blur_f32(&grayscale_dilate(&channel, &disc), 3.0);
        for (x, y, p) in paper.enumerate_pixels() {
            background.get_pixel_mut(x, y).0[c] = p.0[0];
        }
    }
    let background = image::imageops::resize(&background, w, h, FilterType::Triangle);

    // Ink is mapped to black: the darkest 1% of the evened-out page, at most mid-grey.
    let mut out = RgbImage::new(w, h);
    let mut hist = [0u32; 256];
    for ((o, p), b) in out.pixels_mut().zip(page.pixels()).zip(background.pixels()) {
        for c in 0..3 {
            let v = p.0[c] as f32 * 255.0 / (b.0[c] as f32).max(16.0);
            o.0[c] = v.min(255.0) as u8;
        }
        hist[luma(o.0) as usize] += 1;
    }
    let total = w * h;
    let mut seen = 0;
    let black = hist
        .iter()
        .position(|&n| {
            seen += n;
            seen > total / 100
        })
        .unwrap_or(0)
        .min(110) as f32;
    let scale = 255.0 / (WHITE - black);
    for o in out.pixels_mut() {
        for c in 0..3 {
            o.0[c] = ((o.0[c] as f32 - black) * scale).clamp(0.0, 255.0) as u8;
        }
    }
    out
}

fn luma(p: [u8; 3]) -> u8 {
    ((p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000) as u8
}

/// Whether the evened-out page has coloured ink: a few tenths of a percent of its pixels are
/// clearly saturated and neither white nor black.
fn colourful(page: &RgbImage) -> bool {
    let (mut coloured, mut n) = (0u32, 0u32);
    for p in page.pixels().step_by(3) {
        n += 1;
        let (hi, lo) = (*p.0.iter().max().unwrap(), *p.0.iter().min().unwrap());
        if hi - lo > 60 && hi > 60 && lo < 230 {
            coloured += 1;
        }
    }
    coloured * 1000 > n * 3
}

/// Pure black ink on pure white paper. The light is already even, so one threshold serves the
/// whole page; it stays in a band so a nearly blank page doesn't turn into noise.
fn black_and_white(gray: &GrayImage) -> GrayImage {
    let t = otsu_level(gray).clamp(110, 200);
    GrayImage::from_fn(gray.width(), gray.height(), |x, y| {
        Luma([if gray.get_pixel(x, y).0[0] > t {
            255
        } else {
            0
        }])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    /// Grey paper lit from one side, with a black bar of "text" in the middle.
    fn shaded_page(ink: Rgb<u8>) -> RgbImage {
        RgbImage::from_fn(300, 400, |x, y| {
            if (150..158).contains(&y) && (50..250).contains(&x) {
                ink
            } else {
                let v = 120 + (x * 100 / 300) as u8;
                Rgb([v, v - 5, v - 15])
            }
        })
    }

    #[test]
    fn whitens_shaded_paper_and_keeps_ink() {
        let out = enhance(shaded_page(Rgb([20, 20, 20])), Mode::Auto).to_luma8();
        assert!(out.get_pixel(5, 5).0[0] > 240);
        assert!(out.get_pixel(295, 395).0[0] > 240);
        assert!(out.get_pixel(150, 154).0[0] < 60);
    }

    #[test]
    fn auto_keeps_colour_only_for_coloured_ink() {
        assert!(matches!(
            enhance(shaded_page(Rgb([20, 20, 20])), Mode::Auto),
            DynamicImage::ImageLuma8(_)
        ));
        assert!(matches!(
            enhance(shaded_page(Rgb([200, 30, 30])), Mode::Auto),
            DynamicImage::ImageRgb8(_)
        ));
        assert!(matches!(
            enhance(shaded_page(Rgb([200, 30, 30])), Mode::Gray),
            DynamicImage::ImageLuma8(_)
        ));
    }

    #[test]
    fn black_and_white_has_two_levels() {
        let out = enhance(shaded_page(Rgb([40, 40, 40])), Mode::Bw).to_luma8();
        assert!(out.pixels().all(|p| p.0[0] == 0 || p.0[0] == 255));
        assert_eq!(out.get_pixel(150, 154).0[0], 0);
        assert_eq!(out.get_pixel(5, 5).0[0], 255);
    }

    #[test]
    fn parses_modes() {
        assert_eq!(Mode::parse("bw"), Some(Mode::Bw));
        assert_eq!(Mode::parse("color").map(Mode::as_str), Some("color"));
        assert_eq!(Mode::parse("sepia"), None);
    }
}
