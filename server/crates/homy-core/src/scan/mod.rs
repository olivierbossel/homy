//! Document scanning: turn a photo of a page into something that looks like it came out of a
//! scanner. [`detect`] finds the page's four corners, [`render`] straightens the page along them
//! (perspective correction), evens out the lighting and applies a colour mode, and [`pdf::build`]
//! binds the pages into one PDF. Everything here is CPU-bound and blocking: call it from
//! `spawn_blocking`.

mod detect;
mod enhance;
pub mod pdf;

pub use detect::detect;
pub use enhance::{Mode, enhance};

use image::{DynamicImage, Rgb, RgbImage};
use imageproc::geometric_transformations::{Interpolation, Projection, warp_into};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// A corner, as a fraction of the image's width (`x`) and height (`y`), from the top left.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// The page's corners, clockwise from the top left: top left, top right, bottom right, bottom left.
pub type Corners = [Point; 4];

/// The whole image: what a page uses when no page outline is found.
pub const FULL: Corners = [
    Point { x: 0.0, y: 0.0 },
    Point { x: 1.0, y: 0.0 },
    Point { x: 1.0, y: 1.0 },
    Point { x: 0.0, y: 1.0 },
];

/// Longest side of a stored original. Phone photos are bigger; this is plenty for a page.
pub const MAX_ORIGINAL: u32 = 3200;
/// Longest side of a finished page (about 200 dpi on A4).
pub const MAX_PAGE: u32 = 2400;
/// Longest side of a preview.
pub const MAX_PREVIEW: u32 = 1000;

/// Check corners sent by a client: four points inside the image that make a convex shape.
pub fn valid(c: &[Point]) -> Option<Corners> {
    let c: Corners = c.try_into().ok()?;
    if c.iter()
        .any(|p| !(0.0..=1.0).contains(&p.x) || !(0.0..=1.0).contains(&p.y))
    {
        return None;
    }
    // Each turn of a convex, clockwise (in image coordinates) shape has the same sign.
    let cross = |i: usize| {
        let (a, b, d) = (c[i], c[(i + 1) % 4], c[(i + 2) % 4]);
        (b.x - a.x) * (d.y - b.y) - (b.y - a.y) * (d.x - b.x)
    };
    (0..4).all(|i| cross(i) > 1e-4).then_some(c)
}

/// Shrink an image so its longest side is at most `max`.
pub fn fit(img: DynamicImage, max: u32) -> DynamicImage {
    if img.width().max(img.height()) <= max {
        img
    } else {
        img.resize(max, max, image::imageops::FilterType::Triangle)
    }
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// The page's true width / height, undoing the perspective (Zhang & He, "Whiteboard scanning
/// and image enhancement", 2007). The camera's focal length can't be recovered reliably from one
/// page (a page tilted about one axis gives none), so a phone's usual one is assumed: about 0.8
/// times the photo's longest side (a 26 mm equivalent lens). `None` when the corners are
/// degenerate; the edge lengths are used then.
fn aspect(px: &[(f32, f32); 4], w: f32, h: f32) -> Option<f32> {
    let m = |p: (f32, f32)| [(p.0 - w / 2.0) as f64, (p.1 - h / 2.0) as f64, 1.0];
    // m1 top left, m2 top right, m3 bottom left, m4 bottom right.
    let (m1, m2, m3, m4) = (m(px[0]), m(px[1]), m(px[3]), m(px[2]));
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (d2, d3) = (dot(cross(m2, m4), m3), dot(cross(m3, m4), m2));
    if d2.abs() < 1e-9 || d3.abs() < 1e-9 {
        return None;
    }
    let k2 = dot(cross(m1, m4), m3) / d2;
    let k3 = dot(cross(m1, m4), m2) / d3;
    let n2 = [k2 * m2[0] - m1[0], k2 * m2[1] - m1[1], k2 - 1.0];
    let n3 = [k3 * m3[0] - m1[0], k3 * m3[1] - m1[1], k3 - 1.0];
    let f2 = (0.8 * w.max(h) as f64).powi(2);
    let r2 = (n2[0].powi(2) + n2[1].powi(2) + f2 * n2[2].powi(2))
        / (n3[0].powi(2) + n3[1].powi(2) + f2 * n3[2].powi(2));
    let r = r2.sqrt() as f32;
    // Anything outside these bounds means the corners don't describe a page.
    (r.is_finite() && (0.1..10.0).contains(&r)).then_some(r)
}

/// Cut the page out of the photo along its corners and straighten it. The result is as big as
/// the page is in the photo, at most `max` on its longest side.
pub fn straighten(img: &RgbImage, corners: &Corners, max: u32) -> RgbImage {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let px = corners.map(|p| (p.x * w, p.y * h));
    let mut width = dist(px[0], px[1]).max(dist(px[3], px[2]));
    let mut height = dist(px[0], px[3]).max(dist(px[1], px[2]));
    if let Some(r) = aspect(&px, w, h) {
        // Keep the page's size in the photo, with its true proportions.
        if r >= width / height {
            width = height * r;
        } else {
            height = width / r;
        }
    }
    let scale = (max as f32 / width.max(height)).min(1.0);
    let (ow, oh) = (
        ((width * scale).round() as u32).max(1),
        ((height * scale).round() as u32).max(1),
    );
    let to = [
        (0.0, 0.0),
        (ow as f32, 0.0),
        (ow as f32, oh as f32),
        (0.0, oh as f32),
    ];
    let mut out = RgbImage::new(ow, oh);
    match Projection::from_control_points(px, to) {
        Some(p) => warp_into(
            img,
            &p,
            Interpolation::Bilinear,
            Rgb([255, 255, 255]),
            &mut out,
        ),
        // Degenerate corners: keep the photo as it is.
        None => return image::imageops::resize(img, ow, oh, image::imageops::FilterType::Triangle),
    }
    out
}

/// Turn an image by a multiple of 90° clockwise.
pub fn rotate(img: DynamicImage, degrees: i32) -> DynamicImage {
    match degrees.rem_euclid(360) {
        90 => img.rotate90(),
        180 => img.rotate180(),
        270 => img.rotate270(),
        _ => img,
    }
}

/// The finished page: straightened, turned and enhanced, at most `max` on its longest side.
pub fn render(
    original: &DynamicImage,
    corners: &Corners,
    rotation: i32,
    mode: Mode,
    max: u32,
) -> DynamicImage {
    let page = straighten(&original.to_rgb8(), corners, max);
    rotate(enhance(page, mode), rotation)
}

/// Encode as JPEG (grey images stay one channel).
pub fn jpeg(img: &DynamicImage, quality: u8) -> Vec<u8> {
    let mut out = Vec::new();
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    let res = match img {
        DynamicImage::ImageLuma8(g) => g.write_with_encoder(enc),
        other => other.to_rgb8().write_with_encoder(enc),
    };
    // Encoding into memory only fails on a zero-sized image, which `straighten` never makes.
    res.expect("JPEG encoding into memory");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn fixture() -> DynamicImage {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/scan/invoice-photo.jpg"
        );
        image::open(path).unwrap()
    }

    #[test]
    fn checks_corners() {
        assert_eq!(valid(&FULL), Some(FULL));
        // Counter-clockwise, out of range, or too few.
        let mut ccw = FULL;
        ccw.swap(1, 3);
        assert_eq!(valid(&ccw), None);
        assert_eq!(valid(&[Point { x: 1.2, y: 0.0 }; 4]), None);
        assert_eq!(valid(&FULL[..3]), None);
    }

    #[test]
    fn straightens_to_the_page_size() {
        let img = RgbImage::from_pixel(400, 300, Rgb([10, 20, 30]));
        let c = [
            Point { x: 0.25, y: 0.0 },
            Point { x: 0.75, y: 0.0 },
            Point { x: 0.75, y: 1.0 },
            Point { x: 0.25, y: 1.0 },
        ];
        let out = straighten(&img, &c, 2400);
        assert_eq!(out.dimensions(), (200, 300));
        assert_eq!(out.get_pixel(100, 150), &Rgb([10, 20, 30]));
        assert_eq!(straighten(&img, &c, 150).dimensions(), (100, 150));
    }

    #[test]
    fn rotates_by_quarter_turns() {
        let img = DynamicImage::new_rgb8(4, 2);
        assert_eq!(rotate(img.clone(), 90).width(), 2);
        assert_eq!(rotate(img.clone(), -90).width(), 2);
        assert_eq!(rotate(img, 180).width(), 4);
    }

    #[test]
    fn renders_the_fixture_as_a_clean_page() {
        let photo = fixture();
        let corners = detect(&photo).expect("the page is found");
        let page = render(&photo, &corners, 0, Mode::Auto, MAX_PAGE);
        // The page is portrait, like the sheet in the photo (1000 x 1414 before the distortion).
        let ratio = page.height() as f32 / page.width() as f32;
        assert!((1.3..1.55).contains(&ratio), "ratio {ratio}");
        // The shadow is gone: the paper is white in both the lit and the shaded corner.
        let g = page.to_luma8();
        let (w, h) = g.dimensions();
        // No table along the sides either.
        for (x, y) in [
            (w - 40, 40),
            (40, h - 40),
            (w / 2, h / 2),
            (2, h / 2),
            (w / 2, h - 3),
        ] {
            assert!(
                g.get_pixel(x, y).0[0] > 235,
                "paper at {x},{y}: {:?}",
                g.get_pixel(x, y)
            );
        }
        // A page of black text on white paper comes out grey, not colour.
        assert!(matches!(page, DynamicImage::ImageLuma8(_)));
    }
}
