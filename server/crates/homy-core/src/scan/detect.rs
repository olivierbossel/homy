//! Find the page in a photo. The photo is shrunk, and two outlines are tried: the edges (Canny),
//! which find a page on any background, and the bright areas (Otsu), which find white paper on a
//! darker table when its edges are faint. Each outline's convex hull is reduced to the biggest
//! four-cornered shape inside it; the biggest shape that fills most of its hull and a good part
//! of the photo is the page.

use super::{Corners, Point};
use image::{DynamicImage, GrayImage};
use imageproc::{
    contours::{BorderType, find_contours},
    contrast::{ThresholdType, otsu_level, threshold},
    distance_transform::Norm,
    edges::canny,
    filter::gaussian_blur_f32,
    geometry::{approximate_polygon_dp, arc_length, contour_area, convex_hull},
    morphology::{close, dilate},
    point::Point as Px,
};

/// Detection runs on a copy this big on its longest side.
const WORK: u32 = 640;
/// The page fills at least this share of the photo...
const MIN_AREA: f64 = 0.15;
/// ...and at most this share: an outline as big as the photo is its frame, not a page.
const MAX_AREA: f64 = 0.97;
/// How far (in pixels of the shrunk copy) the page's sides are moved inwards.
const INSET: f32 = 3.5;
/// The four-cornered shape fills at least this share of the outline's hull.
const MIN_FILL: f64 = 0.9;

/// The page's corners, or `None` when no page outline stands out (the photo is then used whole).
pub fn detect(img: &DynamicImage) -> Option<Corners> {
    let small = img
        .resize(WORK, WORK, image::imageops::FilterType::Triangle)
        .to_luma8();
    let (w, h) = small.dimensions();
    let blurred = gaussian_blur_f32(&small, 1.5);

    let edges = dilate(&canny(&blurred, 20.0, 60.0), Norm::LInf, 2);
    let bright = close(
        &threshold(&blurred, otsu_level(&blurred), ThresholdType::Binary),
        Norm::LInf,
        3,
    );
    let best = [edges, bright]
        .iter()
        .flat_map(candidates)
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    let q = order(best.0).map(|p| (p.x as f32, p.y as f32));
    // The outline runs along the edge's outer side (the edges were thickened to close gaps), a
    // few pixels into the table: move each side inwards so none of the table shows.
    let (cx, cy) = (
        q.iter().map(|p| p.0).sum::<f32>() / 4.0,
        q.iter().map(|p| p.1).sum::<f32>() / 4.0,
    );
    let (w, h) = (w as f32, h as f32);
    Some(q.map(|(x, y)| {
        let (dx, dy) = (cx - x, cy - y);
        let len = (dx * dx + dy * dy).sqrt().max(1.0);
        let step = INSET * std::f32::consts::SQRT_2 / len;
        Point {
            x: ((x + dx * step) / w).clamp(0.0, 1.0),
            y: ((y + dy * step) / h).clamp(0.0, 1.0),
        }
    }))
}

/// Four-cornered outlines in a mask, with their area.
fn candidates(mask: &GrayImage) -> Vec<([Px<i32>; 4], f64)> {
    let total = mask.width() as f64 * mask.height() as f64;
    find_contours::<i32>(mask)
        .into_iter()
        .filter(|c| c.border_type == BorderType::Outer && c.parent.is_none() && c.points.len() > 8)
        .filter_map(|c| {
            let hull = convex_hull(c.points);
            let hull_area = contour_area(&hull);
            if hull_area < MIN_AREA * total {
                return None;
            }
            let quad = largest_quad(&hull)?;
            let area = contour_area(&quad);
            (area / hull_area >= MIN_FILL && area <= MAX_AREA * total).then_some((quad, area))
        })
        .collect()
}

/// The biggest quadrilateral with its corners on the hull. The hull is simplified first, which
/// leaves a handful of points, so trying every four of them is cheap.
fn largest_quad(hull: &[Px<i32>]) -> Option<[Px<i32>; 4]> {
    if hull.len() < 4 {
        return None;
    }
    let mut pts = approximate_polygon_dp(hull, 0.01 * arc_length(hull, true), true);
    if pts.len() > 24 {
        pts = approximate_polygon_dp(hull, 0.03 * arc_length(hull, true), true);
    }
    if pts.len() < 4 {
        pts = hull.to_vec();
    }
    let n = pts.len().min(40);
    let mut best: Option<([Px<i32>; 4], f64)> = None;
    for i in 0..n {
        for j in i + 1..n {
            for k in j + 1..n {
                for l in k + 1..n {
                    let q = [pts[i], pts[j], pts[k], pts[l]];
                    let a = contour_area(&q);
                    if best.is_none_or(|(_, b)| a > b) {
                        best = Some((q, a));
                    }
                }
            }
        }
    }
    best.map(|(q, _)| q)
}

/// Put corners in the order top left, top right, bottom right, bottom left. Around their centre,
/// with y pointing down, the angle grows clockwise; the top left corner is the one nearest the
/// photo's top left.
fn order(q: [Px<i32>; 4]) -> [Px<i32>; 4] {
    let cx = q.iter().map(|p| p.x as f64).sum::<f64>() / 4.0;
    let cy = q.iter().map(|p| p.y as f64).sum::<f64>() / 4.0;
    let mut q = q.to_vec();
    q.sort_by(|a, b| {
        let ang = |p: &Px<i32>| (p.y as f64 - cy).atan2(p.x as f64 - cx);
        ang(a).total_cmp(&ang(b))
    });
    let first = (0..4).min_by_key(|&i| q[i].x + q[i].y).unwrap_or(0);
    q.rotate_left(first);
    [q[0], q[1], q[2], q[3]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Luma, RgbImage};

    #[test]
    fn orders_corners_clockwise_from_the_top_left() {
        let p = |x, y| Px::new(x, y);
        let got = order([p(90, 95), p(10, 5), p(5, 90), p(100, 10)]);
        assert_eq!(got, [p(10, 5), p(100, 10), p(90, 95), p(5, 90)]);
    }

    #[test]
    fn finds_the_page_in_the_fixture() {
        let c = detect(&crate::scan::tests::fixture()).expect("page found");
        // Where the fixture was drawn: an A4 sheet seen by a 1350 px focal length camera tilted
        // by 30° and rolled by 7°, on a 1600x1200 photo.
        let want = [(505., 133.), (1199., 218.), (1016., 942.), (508., 880.)];
        for (got, (x, y)) in c.iter().zip(want) {
            let (gx, gy) = (got.x * 1600.0, got.y * 1200.0);
            assert!(
                (gx - x).abs() < 12.0 && (gy - y).abs() < 12.0,
                "corner {gx},{gy} expected near {x},{y}"
            );
        }
    }

    #[test]
    fn finds_nothing_in_a_flat_image_or_a_full_page() {
        let flat = DynamicImage::ImageLuma8(GrayImage::from_pixel(400, 300, Luma([128])));
        assert_eq!(detect(&flat), None);
        // An already cropped page: text on white, no outline.
        let mut page = RgbImage::from_pixel(300, 400, image::Rgb([250, 250, 250]));
        for y in (40..360).step_by(20) {
            for x in 30..270 {
                page.put_pixel(x, y, image::Rgb([20, 20, 20]));
            }
        }
        assert_eq!(detect(&DynamicImage::ImageRgb8(page)), None);
    }
}
