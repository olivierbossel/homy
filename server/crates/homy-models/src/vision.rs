//! Image maths that needs no model: perceptual hashes, similarity transforms, sampling.

use image::{DynamicImage, GrayImage, RgbImage, imageops::FilterType};

/// A 64-bit perceptual hash (DCT of a 32×32 grayscale, low frequencies against their median).
/// Near-identical pictures differ by a few bits.
pub fn phash(img: &DynamicImage) -> u64 {
    let small: GrayImage = img.resize_exact(32, 32, FilterType::Triangle).to_luma8();
    let px: Vec<f64> = small.pixels().map(|p| p.0[0] as f64).collect();
    // 2D DCT-II, only the 8×8 low-frequency block.
    let n = 32usize;
    let cos: Vec<f64> = (0..8 * n)
        .map(|i| {
            let (u, x) = (i / n, i % n);
            (std::f64::consts::PI * (2 * x + 1) as f64 * u as f64 / (2 * n) as f64).cos()
        })
        .collect();
    let mut rows = vec![0f64; 8 * n]; // rows[u][y] = sum_x px[y][x] cos(u,x)
    for y in 0..n {
        for u in 0..8 {
            rows[u * n + y] = (0..n).map(|x| px[y * n + x] * cos[u * n + x]).sum();
        }
    }
    let mut coef = [0f64; 64];
    for v in 0..8 {
        for u in 0..8 {
            coef[v * 8 + u] = (0..n).map(|y| rows[u * n + y] * cos[v * n + y]).sum();
        }
    }
    let mut ac: Vec<f64> = coef[1..].to_vec();
    ac.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = (ac[31] + ac[32]) / 2.0;
    coef.iter()
        .enumerate()
        .fold(0u64, |h, (i, c)| if *c > median { h | (1 << i) } else { h })
}

/// Bits that differ between two hashes.
pub fn hamming(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

/// L2-normalize in place.
pub fn normalize(v: &mut [f32]) {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n > 0.0 {
        v.iter_mut().for_each(|x| *x /= n);
    }
}

pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Softmax of `scale * x`.
pub fn softmax(x: &[f32], scale: f32) -> Vec<f32> {
    let m = x.iter().copied().fold(f32::MIN, f32::max);
    let e: Vec<f32> = x.iter().map(|v| ((v - m) * scale).exp()).collect();
    let s: f32 = e.iter().sum();
    e.into_iter().map(|v| v / s).collect()
}

/// A similarity transform `p' = [a -b; b a] p + t`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Similarity {
    pub a: f32,
    pub b: f32,
    pub tx: f32,
    pub ty: f32,
}

impl Similarity {
    /// The least-squares similarity taking `src` points onto `dst` points.
    pub fn estimate(src: &[[f32; 2]], dst: &[[f32; 2]]) -> Self {
        let n = src.len().min(dst.len()) as f32;
        let mean = |p: &[[f32; 2]]| {
            let (x, y) = p.iter().fold((0.0, 0.0), |(x, y), q| (x + q[0], y + q[1]));
            (x / n, y / n)
        };
        let (mx, my) = mean(src);
        let (mu, mv) = mean(dst);
        let (mut num_a, mut num_b, mut den) = (0f32, 0f32, 0f32);
        for (s, d) in src.iter().zip(dst) {
            let (x, y, u, v) = (s[0] - mx, s[1] - my, d[0] - mu, d[1] - mv);
            num_a += x * u + y * v;
            num_b += x * v - y * u;
            den += x * x + y * y;
        }
        let (a, b) = if den > 0.0 {
            (num_a / den, num_b / den)
        } else {
            (1.0, 0.0)
        };
        Self {
            a,
            b,
            tx: mu - (a * mx - b * my),
            ty: mv - (b * mx + a * my),
        }
    }

    pub fn apply(&self, p: [f32; 2]) -> [f32; 2] {
        [
            self.a * p[0] - self.b * p[1] + self.tx,
            self.b * p[0] + self.a * p[1] + self.ty,
        ]
    }

    /// The transform going back.
    pub fn inverse(&self) -> Self {
        let d = self.a * self.a + self.b * self.b;
        let (a, b) = (self.a / d, -self.b / d);
        Self {
            a,
            b,
            tx: -(a * self.tx - b * self.ty),
            ty: -(b * self.tx + a * self.ty),
        }
    }
}

/// Bilinear sample of an RGB image at a point (black outside).
fn sample(img: &RgbImage, x: f32, y: f32) -> [f32; 3] {
    let (w, h) = (img.width() as i64, img.height() as i64);
    let (x0, y0) = (x.floor() as i64, y.floor() as i64);
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let px = |xi: i64, yi: i64| -> [f32; 3] {
        if xi < 0 || yi < 0 || xi >= w || yi >= h {
            [0.0; 3]
        } else {
            let p = img.get_pixel(xi as u32, yi as u32).0;
            [p[0] as f32, p[1] as f32, p[2] as f32]
        }
    };
    let (a, b, c, d) = (
        px(x0, y0),
        px(x0 + 1, y0),
        px(x0, y0 + 1),
        px(x0 + 1, y0 + 1),
    );
    let mut out = [0f32; 3];
    for i in 0..3 {
        let top = a[i] * (1.0 - fx) + b[i] * fx;
        let bottom = c[i] * (1.0 - fx) + d[i] * fx;
        out[i] = top * (1.0 - fy) + bottom * fy;
    }
    out
}

/// Warp `img` into a `size`×`size` image where `to_out` maps source points to output points.
pub fn warp(img: &RgbImage, to_out: &Similarity, size: u32) -> RgbImage {
    let back = to_out.inverse();
    RgbImage::from_fn(size, size, |u, v| {
        let p = back.apply([u as f32, v as f32]);
        let s = sample(img, p[0], p[1]);
        image::Rgb([s[0].round() as u8, s[1].round() as u8, s[2].round() as u8])
    })
}

/// NCHW float planes from an RGB image: `(px - mean[c]) / std[c]` with pixels in `0..=255` scaled
/// by `scale` first.
pub fn planes(img: &RgbImage, scale: f32, mean: [f32; 3], std: [f32; 3]) -> Vec<f32> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut out = vec![0f32; 3 * w * h];
    for (x, y, p) in img.enumerate_pixels() {
        let i = y as usize * w + x as usize;
        for c in 0..3 {
            out[c * w * h + i] = (p.0[c] as f32 * scale - mean[c]) / std[c];
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(w: u32, h: u32, shift: u8) -> DynamicImage {
        DynamicImage::ImageRgb8(RgbImage::from_fn(w, h, |x, y| {
            image::Rgb([(x * 255 / w) as u8, (y * 255 / h) as u8, shift])
        }))
    }

    /// Soft shapes, like a picture.
    fn scene(w: u32, h: u32) -> DynamicImage {
        DynamicImage::ImageRgb8(RgbImage::from_fn(w, h, |x, y| {
            let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
            let sun = ((fx - 0.3).powi(2) + (fy - 0.3).powi(2)).sqrt() < 0.15;
            let hill = fy > 0.6 + 0.15 * (fx * 6.0).sin();
            let v = if sun {
                240
            } else if hill {
                60
            } else {
                150
            };
            image::Rgb([v, v, v])
        }))
    }

    #[test]
    fn phash_matches_resized_copies_not_other_pictures() {
        let a = scene(400, 300);
        let resized = a.resize_exact(200, 150, FilterType::Triangle);
        let other = DynamicImage::ImageRgb8(RgbImage::from_fn(400, 300, |x, y| {
            let v = if (x / 40 + y / 40) % 2 == 0 { 255 } else { 0 };
            image::Rgb([v, v, v])
        }));
        assert!(hamming(phash(&a), phash(&resized)) <= 4);
        assert!(hamming(phash(&a), phash(&other)) > 16);
    }

    #[test]
    fn similarity_recovers_a_known_transform() {
        let t = Similarity {
            a: 0.8,
            b: 0.3,
            tx: 5.0,
            ty: -2.0,
        };
        let src = [
            [10.0, 10.0],
            [50.0, 12.0],
            [30.0, 40.0],
            [15.0, 60.0],
            [45.0, 58.0],
        ];
        let dst: Vec<[f32; 2]> = src.iter().map(|p| t.apply(*p)).collect();
        let e = Similarity::estimate(&src, &dst);
        assert!((e.a - t.a).abs() < 1e-4 && (e.b - t.b).abs() < 1e-4);
        assert!((e.tx - t.tx).abs() < 1e-3 && (e.ty - t.ty).abs() < 1e-3);
        let back = e.inverse().apply(e.apply([7.0, 9.0]));
        assert!((back[0] - 7.0).abs() < 1e-3 && (back[1] - 9.0).abs() < 1e-3);
    }

    #[test]
    fn warp_with_identity_keeps_pixels() {
        let img = gradient(16, 16, 9).to_rgb8();
        let id = Similarity {
            a: 1.0,
            b: 0.0,
            tx: 0.0,
            ty: 0.0,
        };
        assert_eq!(warp(&img, &id, 16), img);
    }

    #[test]
    fn softmax_sums_to_one() {
        let p = softmax(&[0.2, 0.3, 0.25], 100.0);
        assert!((p.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        assert!(p[1] > p[2] && p[2] > p[0]);
    }
}
