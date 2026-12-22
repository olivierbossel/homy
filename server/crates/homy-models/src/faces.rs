//! Faces: SCRFD finds them (with five landmarks), ArcFace turns each aligned face into a vector;
//! faces of the same person have close vectors. Expects `detection.onnx` and `recognition.onnx`
//! (InsightFace buffalo packs).

use crate::{Data, Input, ModelError, ModelSpec, Output, Result, Runtime, vision};
use image::{DynamicImage, imageops::FilterType};
use vision::Similarity;

const DET_SIZE: u32 = 640;
const STRIDES: [usize; 3] = [8, 16, 32];
const ANCHORS: usize = 2;
const NMS_IOU: f32 = 0.4;
const REC_SIZE: u32 = 112;
/// Where ArcFace expects the eyes, nose and mouth corners in its 112×112 input.
const TEMPLATE: [[f32; 2]; 5] = [
    [38.2946, 51.6963],
    [73.5318, 51.5014],
    [56.0252, 71.7366],
    [41.5493, 92.3655],
    [70.7299, 92.2041],
];

#[derive(Debug, Clone, PartialEq)]
pub struct Detection {
    /// `[x1, y1, x2, y2]` in the image's pixels.
    pub bbox: [f32; 4],
    pub score: f32,
    /// Eyes, nose, mouth corners.
    pub landmarks: [[f32; 2]; 5],
}

#[derive(Debug, Clone)]
pub struct Face {
    pub detection: Detection,
    /// ArcFace vector, unit length.
    pub embedding: Vec<f32>,
}

fn iou(a: &[f32; 4], b: &[f32; 4]) -> f32 {
    let w = (a[2].min(b[2]) - a[0].max(b[0])).max(0.0);
    let h = (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
    let inter = w * h;
    let area = |r: &[f32; 4]| (r[2] - r[0]).max(0.0) * (r[3] - r[1]).max(0.0);
    inter / (area(a) + area(b) - inter).max(1e-6)
}

/// Keep the best detections, dropping those that overlap a better one.
pub fn nms(mut d: Vec<Detection>, threshold: f32) -> Vec<Detection> {
    d.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
    let mut keep: Vec<Detection> = Vec::new();
    for x in d {
        if keep.iter().all(|k| iou(&k.bbox, &x.bbox) < threshold) {
            keep.push(x);
        }
    }
    keep
}

/// Decode SCRFD outputs (scores, boxes and landmarks for strides 8, 16 and 32, in any order)
/// for a `size`×`size` input; coordinates are divided by `scale` back to the image.
pub fn decode(
    outputs: &[Output],
    size: usize,
    scale: f32,
    min_score: f32,
) -> Result<Vec<Detection>> {
    let group = |dim: i64| -> Vec<&Output> {
        let mut g: Vec<&Output> = outputs
            .iter()
            .filter(|o| o.shape.last() == Some(&dim))
            .collect();
        g.sort_by_key(|o| std::cmp::Reverse(o.data.len()));
        g
    };
    let (scores, boxes, kps) = (group(1), group(4), group(10));
    if scores.len() != 3 || boxes.len() != 3 || kps.len() != 3 {
        return Err(ModelError::Runtime(
            "this face detector's outputs are not SCRFD's".into(),
        ));
    }
    let mut found = Vec::new();
    for (i, stride) in STRIDES.iter().enumerate() {
        let side = size / stride;
        let n = side * side * ANCHORS;
        if scores[i].data.len() != n {
            return Err(ModelError::Runtime(
                "unexpected face detector output size".into(),
            ));
        }
        for a in 0..n {
            let score = scores[i].data[a];
            if score < min_score {
                continue;
            }
            let cell = a / ANCHORS;
            let (cx, cy) = (
                ((cell % side) * stride) as f32,
                ((cell / side) * stride) as f32,
            );
            let s = *stride as f32;
            let b = &boxes[i].data[a * 4..a * 4 + 4];
            let k = &kps[i].data[a * 10..a * 10 + 10];
            let mut landmarks = [[0f32; 2]; 5];
            for (j, l) in landmarks.iter_mut().enumerate() {
                *l = [(cx + k[2 * j] * s) / scale, (cy + k[2 * j + 1] * s) / scale];
            }
            found.push(Detection {
                bbox: [
                    (cx - b[0] * s) / scale,
                    (cy - b[1] * s) / scale,
                    (cx + b[2] * s) / scale,
                    (cy + b[3] * s) / scale,
                ],
                score,
                landmarks,
            });
        }
    }
    Ok(nms(found, NMS_IOU))
}

impl Runtime {
    /// Find faces at least `min_score` sure, and describe each one.
    pub async fn faces(
        &self,
        spec: &ModelSpec,
        img: &DynamicImage,
        min_score: f32,
    ) -> Result<Vec<Face>> {
        let (w, h) = (img.width().max(1), img.height().max(1));
        let scale = DET_SIZE as f32 / w.max(h) as f32;
        let (nw, nh) = (
            ((w as f32 * scale) as u32).max(1),
            ((h as f32 * scale) as u32).max(1),
        );
        let resized = img.resize_exact(nw, nh, FilterType::Triangle).to_rgb8();
        let mut canvas = image::RgbImage::new(DET_SIZE, DET_SIZE);
        image::imageops::replace(&mut canvas, &resized, 0, 0);
        let input = Input {
            shape: vec![1, 3, DET_SIZE as i64, DET_SIZE as i64],
            data: Data::F32(vision::planes(&canvas, 1.0, [127.5; 3], [128.0; 3])),
        };
        let outputs = self.run(spec, "detection.onnx", vec![input]).await?;
        let detections = decode(&outputs, DET_SIZE as usize, scale, min_score)?;

        let rgb = img.to_rgb8();
        let mut faces = Vec::with_capacity(detections.len());
        for d in detections {
            let t = Similarity::estimate(&d.landmarks, &TEMPLATE);
            let aligned = vision::warp(&rgb, &t, REC_SIZE);
            let input = Input {
                shape: vec![1, 3, REC_SIZE as i64, REC_SIZE as i64],
                data: Data::F32(vision::planes(&aligned, 1.0, [127.5; 3], [127.5; 3])),
            };
            let mut embedding = self
                .run(spec, "recognition.onnx", vec![input])
                .await?
                .into_iter()
                .next()
                .ok_or_else(|| ModelError::Runtime("the face model returned nothing".into()))?
                .data;
            vision::normalize(&mut embedding);
            faces.push(Face {
                detection: d,
                embedding,
            });
        }
        Ok(faces)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn out(len: usize, dim: i64) -> Output {
        Output {
            name: String::new(),
            shape: vec![(len / dim as usize) as i64, dim],
            data: vec![0.0; len],
        }
    }

    #[test]
    fn decodes_one_face_at_stride_16() {
        let size = 64; // 8×8, 4×4 and 2×2 cells
        let mut outputs = Vec::new();
        for s in STRIDES {
            let n = (size / s) * (size / s) * ANCHORS;
            outputs.push(out(n, 1));
            outputs.push(out(n * 4, 4));
            outputs.push(out(n * 10, 10));
        }
        // Stride 16: cell (1, 2) → center (16, 32); anchor 0.
        let a = (2 * 4 + 1) * ANCHORS;
        outputs[3].data[a] = 0.9;
        outputs[4].data[a * 4..a * 4 + 4].copy_from_slice(&[0.5, 0.5, 0.5, 1.0]);
        outputs[5].data[a * 10..a * 10 + 2].copy_from_slice(&[-0.25, 0.0]);
        // A weaker overlapping one is dropped.
        outputs[3].data[a + 1] = 0.8;
        outputs[4].data[(a + 1) * 4..(a + 1) * 4 + 4].copy_from_slice(&[0.5, 0.5, 0.5, 1.0]);
        // Shuffled order still decodes.
        outputs.reverse();
        let d = decode(&outputs, size, 0.5, 0.5).unwrap();
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].bbox, [16.0, 48.0, 48.0, 96.0]);
        assert_eq!(d[0].landmarks[0], [24.0, 64.0]);
    }

    #[test]
    fn nms_keeps_separate_faces() {
        let det = |x: f32, s: f32| Detection {
            bbox: [x, 0.0, x + 10.0, 10.0],
            score: s,
            landmarks: [[0.0; 2]; 5],
        };
        let kept = nms(vec![det(0.0, 0.6), det(1.0, 0.9), det(50.0, 0.7)], 0.4);
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0].score, 0.9);
    }
}
