//! CLIP: one vector space for images and text. Photo search compares a query's text vector with
//! the photos' image vectors; tags and documents compare a photo with a list of descriptions.
//! Expects a model with `visual.onnx` and `textual.onnx` (OpenAI ViT-B/32 export), or both in one
//! `model.onnx` (the transformers export, such as TinyCLIP).

use crate::{Data, Input, ModelError, ModelSpec, Result, Runtime, vision};
use image::{DynamicImage, imageops::FilterType};
use ort::value::TensorElementType;
use std::sync::OnceLock;

const SIZE: u32 = 224;
const MEAN: [f32; 3] = [0.481_454_66, 0.457_827_5, 0.408_210_73];
const STD: [f32; 3] = [0.268_629_54, 0.261_302_6, 0.275_777_1];
const CONTEXT: usize = 77;
/// The file of a model that holds both halves.
const COMBINED: &str = "model.onnx";
/// The start and end marks: the text half's input when only the image matters.
const NO_TEXT: [i64; 2] = [49406, 49407];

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
    let mut ids = marked(text);
    ids.resize(CONTEXT, 0);
    ids
}

/// CLIP token ids, start and end marked.
fn marked(text: &str) -> Vec<i64> {
    let t = tokenizer();
    let mut tokens = Vec::new();
    t.encode(&text.to_lowercase(), &mut tokens);
    tokens.truncate(CONTEXT - 2);
    let mut ids = vec![t.start_of_text().to_u16() as i64];
    ids.extend(tokens.iter().map(|t| t.to_u16() as i64));
    ids.push(t.end_of_text().to_u16() as i64);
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
    /// Run a model that holds both halves; `output` is the vector wanted.
    async fn clip_combined(
        &self,
        spec: &ModelSpec,
        pixels: Vec<f32>,
        ids: Vec<i64>,
        output: &str,
    ) -> Result<Vec<f32>> {
        let n = ids.len();
        let inputs = self
            .input_names(spec, COMBINED)?
            .iter()
            .map(|name| match name.as_str() {
                "pixel_values" => Ok(Input {
                    shape: vec![1, 3, SIZE as i64, SIZE as i64],
                    data: Data::F32(pixels.clone()),
                }),
                "input_ids" => Ok(Input {
                    shape: vec![1, n as i64],
                    data: Data::I64(ids.clone()),
                }),
                "attention_mask" => Ok(Input {
                    shape: vec![1, n as i64],
                    data: Data::I64(vec![1; n]),
                }),
                other => Err(ModelError::Runtime(format!("unknown input {other}"))),
            })
            .collect::<Result<Vec<_>>>()?;
        let mut outputs = self.run(spec, COMBINED, inputs).await?;
        outputs.retain(|o| o.name == output);
        first(outputs)
    }

    /// A photo's CLIP vector (unit length).
    pub async fn clip_image(&self, spec: &ModelSpec, img: &DynamicImage) -> Result<Vec<f32>> {
        if spec.file(COMBINED).is_some() {
            return self
                .clip_combined(spec, preprocess(img), NO_TEXT.to_vec(), "image_embeds")
                .await;
        }
        let input = Input {
            shape: vec![1, 3, SIZE as i64, SIZE as i64],
            data: Data::F32(preprocess(img)),
        };
        first(self.run(spec, "visual.onnx", vec![input]).await?)
    }

    /// A text's CLIP vector (unit length).
    pub async fn clip_text(&self, spec: &ModelSpec, text: &str) -> Result<Vec<f32>> {
        if spec.file(COMBINED).is_some() {
            let blank = vec![0.0; (3 * SIZE * SIZE) as usize];
            return self
                .clip_combined(spec, blank, marked(text), "text_embeds")
                .await;
        }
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

    /// Runs the default model when `HOMY_TEST_CLIP_DIR` names a folder holding its `model.onnx`
    /// and `dog.jpg`, a photo of a dog.
    #[tokio::test]
    async fn the_default_model_knows_a_dog() {
        let Ok(dir) = std::env::var("HOMY_TEST_CLIP_DIR") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        let spec = crate::Catalog::builtin()
            .default_for(crate::Capability::Tags)
            .unwrap()
            .clone();
        let root = std::env::temp_dir().join(format!("homy-clip-{}", std::process::id()));
        std::fs::create_dir_all(root.join(&spec.id)).unwrap();
        std::fs::copy(dir.join(COMBINED), root.join(&spec.id).join(COMBINED)).unwrap();
        let rt = Runtime::new(crate::Store::new(&root), 1, 2);
        rt.self_test(&spec).await.unwrap();
        let img = image::open(dir.join("dog.jpg")).unwrap();
        let photo = rt.clip_image(&spec, &img).await.unwrap();
        let mut score = Vec::new();
        for t in ["a photo of a dog", "a photo of a cat", "a photo of a car"] {
            let text = rt.clip_text(&spec, t).await.unwrap();
            score.push(vision::dot(&photo, &text));
        }
        println!("{score:?}");
        assert!(score[0] > score[1] && score[0] > score[2], "{score:?}");
        assert!(score[0] as f64 > spec.search_min.unwrap(), "{score:?}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn preprocess_crops_to_224() {
        let img = DynamicImage::new_rgb8(640, 480);
        assert_eq!(preprocess(&img).len(), 3 * 224 * 224);
    }
}
