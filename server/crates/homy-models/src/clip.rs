//! CLIP: one vector space for images and text. Photo search compares a query's text vector with
//! the photos' image vectors; tags and documents compare a photo with a list of descriptions.
//! Expects a model with `visual.onnx` and `textual.onnx` (OpenAI ViT-B/32 export).

use crate::{Data, Input, ModelError, ModelSpec, Result, Runtime, vision};
use image::{DynamicImage, imageops::FilterType};
use ort::value::TensorElementType;
use std::sync::OnceLock;

const SIZE: u32 = 224;
const MEAN: [f32; 3] = [0.481_454_66, 0.457_827_5, 0.408_210_73];
const STD: [f32; 3] = [0.268_629_54, 0.261_302_6, 0.275_777_1];
const CONTEXT: usize = 77;

/// Resize the shortest side to 224, crop the center, normalize: NCHW planes.
pub fn preprocess(img: &DynamicImage) -> Vec<f32> {
    let (w, h) = (img.width().max(1), img.height().max(1));
    let scale = SIZE as f32 / w.min(h) as f32;
    let (nw, nh) = (
        ((w as f32 * scale).round() as u32).max(SIZE),
        ((h as f32 * scale).round() as u32).max(SIZE),
    );
    let resized = img.resize_exact(nw, nh, FilterType::CatmullRom).to_rgb8();
    let crop = image::imageops::crop_imm(&resized, (nw - SIZE) / 2, (nh - SIZE) / 2, SIZE, SIZE)
        .to_image();
    vision::planes(&crop, 1.0 / 255.0, MEAN, STD)
}

fn tokenizer() -> &'static instant_clip_tokenizer::Tokenizer {
    static T: OnceLock<instant_clip_tokenizer::Tokenizer> = OnceLock::new();
    T.get_or_init(instant_clip_tokenizer::Tokenizer::new)
}

/// CLIP token ids, start and end marked, padded with zeros to 77.
pub fn tokenize(text: &str) -> Vec<i64> {
    let t = tokenizer();
    let mut tokens = Vec::new();
    t.encode(&text.to_lowercase(), &mut tokens);
    tokens.truncate(CONTEXT - 2);
    let mut ids = vec![t.start_of_text().to_u16() as i64];
    ids.extend(tokens.iter().map(|t| t.to_u16() as i64));
    ids.push(t.end_of_text().to_u16() as i64);
    ids.resize(CONTEXT, 0);
    ids
}

fn first(outputs: Vec<crate::Output>) -> Result<Vec<f32>> {
    let mut v = outputs
        .into_iter()
        .next()
        .ok_or_else(|| ModelError::Runtime("the model returned nothing".into()))?
        .data;
    vision::normalize(&mut v);
    Ok(v)
}

impl Runtime {
    /// A photo's CLIP vector (unit length).
    pub async fn clip_image(&self, spec: &ModelSpec, img: &DynamicImage) -> Result<Vec<f32>> {
        let input = Input {
            shape: vec![1, 3, SIZE as i64, SIZE as i64],
            data: Data::F32(preprocess(img)),
        };
        first(self.run(spec, "visual.onnx", vec![input]).await?)
    }

    /// A text's CLIP vector (unit length).
    pub async fn clip_text(&self, spec: &ModelSpec, text: &str) -> Result<Vec<f32>> {
        let ids = tokenize(text);
        let types = self.input_types(spec, "textual.onnx")?;
        let data = match types.first() {
            Some(TensorElementType::Int32) => Data::I32(ids.iter().map(|i| *i as i32).collect()),
            _ => Data::I64(ids),
        };
        let input = Input {
            shape: vec![1, CONTEXT as i64],
            data,
        };
        first(self.run(spec, "textual.onnx", vec![input]).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_marked_and_padded() {
        let ids = tokenize("A dog on the beach");
        assert_eq!(ids.len(), CONTEXT);
        assert_eq!(ids[0], 49406);
        let end = ids.iter().position(|i| *i == 49407).unwrap();
        assert_eq!(end, 6, "{ids:?}");
        assert!(ids[end + 1..].iter().all(|i| *i == 0));
    }

    #[test]
    fn preprocess_crops_to_224() {
        let img = DynamicImage::new_rgb8(640, 480);
        assert_eq!(preprocess(&img).len(), 3 * 224 * 224);
    }
}
