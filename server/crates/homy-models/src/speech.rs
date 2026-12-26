//! Speech to text with Whisper: `encoder.onnx`, a merged `decoder.onnx` (with and without its
//! past in one file), the words it knows (`vocabulary.json`, its `tokenizer.json`) and what it must
//! never write (`generation.json`, its `generation_config.json`).

use crate::audio::RATE;
use crate::{ModelError, ModelSpec, Result, Runtime, audio};
use ort::{
    session::{Session, SessionInputValue},
    value::{DynValue, Tensor, ValueType},
};
use rustfft::{FftPlanner, num_complex::Complex};
use serde::Deserialize;
use std::collections::HashMap;
use std::f32::consts::PI;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

pub(crate) const ENCODER: &str = "encoder.onnx";
pub(crate) const DECODER: &str = "decoder.onnx";
const VOCABULARY: &str = "vocabulary.json";
const GENERATION: &str = "generation.json";

/// The model listens to 30 seconds at a time.
const WINDOW: usize = 30 * RATE;
/// A longer recording is cut at its quietest moment in the last seconds of a window.
const CUT_WITHIN: usize = 6 * RATE;
const FFT: usize = 400;
const HOP: usize = 160;
const FRAMES: usize = WINDOW / HOP;
/// How likely a language must be to be believed. A word or two ("Oui.") sounds like many languages.
const SURE: f32 = 0.75;
/// Words said in 30 seconds never take more tokens than this.
const MAX_TOKENS: usize = 224;
/// Loaded, the model takes a few hundred MB: it goes once nobody has spoken for a while.
const KEEP: Duration = Duration::from_secs(300);

fn failed(e: impl std::fmt::Display) -> ModelError {
    ModelError::Runtime(e.to_string())
}

impl Runtime {
    /// The words said in a recording (16 kHz mono), in the language they were said in. Empty when
    /// nobody speaks. `hint` is the language to expect (`fr`) when the recording doesn't tell.
    pub async fn transcribe(
        &self,
        spec: &ModelSpec,
        samples: Vec<f32>,
        hint: Option<&str>,
    ) -> Result<String> {
        if audio::silent(&samples) {
            return Ok(String::new());
        }
        let said = self.listen(spec, samples, hint).await;
        self.unload_after(&spec.id, KEEP);
        said
    }

    pub(crate) async fn listen(
        &self,
        spec: &ModelSpec,
        samples: Vec<f32>,
        hint: Option<&str>,
    ) -> Result<String> {
        let hint = hint.map(|l| format!("<|{l}|>"));
        let vocabulary = self.store().path(&spec.id, VOCABULARY);
        let generation = self.store().path(&spec.id, GENERATION);
        self.with_sessions(spec, [ENCODER, DECODER], move |[encoder, decoder]| {
            let words = Words::load(&vocabulary, &generation)?;
            let mut said: Vec<String> = Vec::new();
            for part in windows(&samples) {
                if audio::silent(part) {
                    continue;
                }
                let text = transcribe_window(encoder, decoder, &words, part, hint.as_deref())?;
                if !text.is_empty() {
                    said.push(text);
                }
            }
            Ok(said.join(" "))
        })
        .await
    }
}

/// The recording in parts of at most 30 seconds, cut between words when it can.
fn windows(samples: &[f32]) -> Vec<&[f32]> {
    let mut parts = Vec::new();
    let mut rest = samples;
    while rest.len() > WINDOW {
        const STEP: usize = RATE / 10;
        let from = WINDOW - CUT_WITHIN;
        let quietest = rest[from..WINDOW]
            .as_chunks::<STEP>()
            .0
            .iter()
            .map(|c| c.iter().map(|s| s * s).sum::<f32>())
            .enumerate()
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(CUT_WITHIN, |(i, _)| i * STEP + STEP / 2);
        let (part, after) = rest.split_at(from + quietest);
        parts.push(part);
        rest = after;
    }
    if !rest.is_empty() {
        parts.push(rest);
    }
    parts
}

// ---------------------------------------------------------------- words

/// The model's tokens as bytes, and which ones stand for something else than words.
struct Words {
    bytes: Vec<Vec<u8>>,
    /// End of the text; the tokens after it are commands and times.
    end: usize,
    start: i64,
    transcribe: i64,
    no_times: i64,
    /// Nobody speaks.
    nothing: Option<usize>,
    languages: HashMap<String, i64>,
    never: Vec<usize>,
    never_first: Vec<usize>,
}

#[derive(Deserialize)]
struct TokenizerFile {
    model: TokenizerModel,
    added_tokens: Vec<AddedToken>,
}
#[derive(Deserialize)]
struct TokenizerModel {
    vocab: HashMap<String, usize>,
}
#[derive(Deserialize)]
struct AddedToken {
    id: usize,
    content: String,
}
#[derive(Deserialize)]
struct Generation {
    decoder_start_token_id: i64,
    eos_token_id: usize,
    no_timestamps_token_id: i64,
    task_to_id: HashMap<String, i64>,
    lang_to_id: HashMap<String, i64>,
    #[serde(default)]
    suppress_tokens: Vec<usize>,
    #[serde(default)]
    begin_suppress_tokens: Vec<usize>,
}

/// The byte each character of a byte-level vocabulary stands for (GPT-2's table: printable ones
/// are themselves, the others follow from U+0100).
fn byte_of() -> HashMap<char, u8> {
    let mut next = 256u32;
    (0..=255u8)
        .map(|b| {
            let c = match b {
                b'!'..=b'~' | 0xA1..=0xAC | 0xAE..=0xFF => char::from(b),
                _ => {
                    next += 1;
                    char::from_u32(next - 1).unwrap_or_default()
                }
            };
            (c, b)
        })
        .collect()
}

impl Words {
    fn load(vocabulary: &Path, generation: &Path) -> Result<Self> {
        let t: TokenizerFile =
            serde_json::from_slice(&std::fs::read(vocabulary)?).map_err(failed)?;
        let g: Generation = serde_json::from_slice(&std::fs::read(generation)?).map_err(failed)?;
        let table = byte_of();
        let mut bytes = vec![Vec::new(); g.eos_token_id];
        for (token, id) in &t.model.vocab {
            if let Some(b) = bytes.get_mut(*id) {
                *b = token
                    .chars()
                    .filter_map(|c| table.get(&c).copied())
                    .collect();
            }
        }
        Ok(Self {
            bytes,
            end: g.eos_token_id,
            start: g.decoder_start_token_id,
            transcribe: *g
                .task_to_id
                .get("transcribe")
                .ok_or_else(|| failed("the model can't transcribe"))?,
            no_times: g.no_timestamps_token_id,
            nothing: t
                .added_tokens
                .iter()
                .find(|a| matches!(a.content.as_str(), "<|nocaptions|>" | "<|nospeech|>"))
                .map(|a| a.id),
            languages: g.lang_to_id,
            never: g.suppress_tokens,
            never_first: g.begin_suppress_tokens,
        })
    }

    fn text(&self, tokens: &[usize]) -> String {
        let bytes: Vec<u8> = tokens
            .iter()
            .filter_map(|t| self.bytes.get(*t))
            .flatten()
            .copied()
            .collect();
        String::from_utf8_lossy(&bytes).trim().to_string()
    }

    /// The language the scores tell, or the expected one when they are not sure.
    fn language(&self, scores: &[f32], hint: Option<&str>) -> Option<i64> {
        let (best, score) = self
            .languages
            .values()
            .filter_map(|l| Some((*l, *scores.get(*l as usize)?)))
            .max_by(|a, b| a.1.total_cmp(&b.1))?;
        let expected = hint.and_then(|h| self.languages.get(h)).copied();
        Some(match expected {
            Some(e) if (score - log_sum(scores)).exp() < SURE => e,
            _ => best,
        })
    }

    /// The likeliest word, or the end, and the log of its probability.
    fn next(&self, scores: &[f32], first: bool) -> Option<(usize, f32)> {
        let best = scores
            .iter()
            .enumerate()
            .take(self.end + 1)
            .filter(|(i, _)| !self.never.contains(i) && !(first && self.never_first.contains(i)))
            .max_by(|a, b| a.1.total_cmp(b.1))?;
        Some((best.0, best.1 - log_sum(scores)))
    }
}

fn log_sum(scores: &[f32]) -> f32 {
    let top = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    top + scores.iter().map(|s| (s - top).exp()).sum::<f32>().ln()
}

/// How many tokens at the end say again what comes just before them, over and over: what the
/// model falls into on noise or music.
fn stuttered(tokens: &[usize]) -> Option<usize> {
    const TIMES: usize = 5;
    (1..=tokens.len() / TIMES).find_map(|n| {
        let tail = &tokens[tokens.len() - n * TIMES..];
        tail.chunks_exact(n)
            .all(|c| c == &tail[..n])
            .then_some(n * (TIMES - 1))
    })
}

// ---------------------------------------------------------------- the model

fn transcribe_window(
    encoder: &mut Session,
    decoder: &mut Session,
    words: &Words,
    samples: &[f32],
    hint: Option<&str>,
) -> Result<String> {
    let bands = match encoder.inputs().first().map(|i| i.dtype()) {
        Some(ValueType::Tensor { shape, .. }) if shape.len() == 3 && shape[1] > 0 => {
            shape[1] as usize
        }
        _ => 80,
    };
    let mel = Tensor::from_array(([1, bands, FRAMES], log_mel(samples, bands))).map_err(failed)?;
    let sound = {
        let name = encoder.inputs()[0].name().to_string();
        let mut out = encoder.run(ort::inputs![name => mel]).map_err(failed)?;
        let first = out.keys().next().map(str::to_string);
        first
            .and_then(|k| out.remove(k))
            .ok_or_else(|| failed("the model heard nothing"))?
    };

    // Which language is it, and does anybody speak?
    let mut decoding = Decoding::new(decoder, &sound)?;
    let scores = decoding.start(&[words.start])?;
    let language = words
        .language(&scores, hint)
        .ok_or_else(|| failed("the model knows no language"))?;
    let nobody = words
        .nothing
        .and_then(|t| scores.get(t))
        .map_or(0.0, |s| (s - log_sum(&scores)).exp());

    let mut scores = decoding.start(&[words.start, language, words.transcribe, words.no_times])?;
    let mut tokens: Vec<usize> = Vec::new();
    let mut sure = 0.0;
    while tokens.len() < MAX_TOKENS {
        let Some((token, p)) = words.next(&scores, tokens.is_empty()) else {
            break;
        };
        sure += p;
        if token == words.end {
            break;
        }
        tokens.push(token);
        if let Some(n) = stuttered(&tokens) {
            tokens.truncate(tokens.len() - n);
            break;
        }
        scores = decoding.next(token as i64)?;
    }
    // Whisper makes up a sentence for a silence: it is unsure of it, and says nobody speaks.
    if nobody > 0.6 && sure / (tokens.len() + 1) as f32 <= -1.0 {
        return Ok(String::new());
    }
    Ok(words.text(&tokens))
}

/// A run of the decoder over one window, and what it remembers between words.
struct Decoding<'a> {
    session: &'a mut Session,
    sound: &'a DynValue,
    /// Names of the past inputs, with the shape of an empty one.
    past: Vec<(String, [usize; 4])>,
    memory: HashMap<String, DynValue>,
}

impl<'a> Decoding<'a> {
    fn new(session: &'a mut Session, sound: &'a DynValue) -> Result<Self> {
        let past = session
            .inputs()
            .iter()
            .filter(|i| i.name().starts_with("past_key_values."))
            .map(|i| match i.dtype() {
                ValueType::Tensor { shape, .. } if shape.len() == 4 => Ok((
                    i.name().to_string(),
                    [1, shape[1].max(1) as usize, 1, shape[3].max(1) as usize],
                )),
                _ => Err(failed(format!("unexpected input {}", i.name()))),
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            session,
            sound,
            past,
            memory: HashMap::new(),
        })
    }

    /// Start over with these tokens; the scores of what comes next.
    fn start(&mut self, tokens: &[i64]) -> Result<Vec<f32>> {
        self.memory.clear();
        self.run(tokens, false)
    }

    fn next(&mut self, token: i64) -> Result<Vec<f32>> {
        self.run(&[token], true)
    }

    fn run(&mut self, tokens: &[i64], remember: bool) -> Result<Vec<f32>> {
        let mut inputs: Vec<(String, SessionInputValue)> = vec![
            (
                "input_ids".into(),
                Tensor::from_array(([1, tokens.len()], tokens.to_vec()))
                    .map_err(failed)?
                    .into(),
            ),
            ("encoder_hidden_states".into(), self.sound.into()),
            (
                "use_cache_branch".into(),
                Tensor::from_array(([1], vec![remember]))
                    .map_err(failed)?
                    .into(),
            ),
        ];
        for (name, shape) in &self.past {
            inputs.push((
                name.clone(),
                match self.memory.get(name) {
                    Some(v) => v.into(),
                    None => {
                        let zeros = vec![0.0f32; shape.iter().product()];
                        Tensor::from_array((*shape, zeros)).map_err(failed)?.into()
                    }
                },
            ));
        }
        let mut out = self.session.run(inputs).map_err(failed)?;
        let logits = out
            .remove("logits")
            .ok_or_else(|| failed("the model gave no scores"))?;
        let mut fresh = Vec::new();
        for (name, _) in &self.past {
            // What it remembers of the sound comes once, with the first tokens.
            if remember && name.contains(".encoder.") {
                continue;
            }
            if let Some(v) = out.remove(name.replacen("past_key_values", "present", 1)) {
                fresh.push((name.clone(), v));
            }
        }
        drop(out);
        self.memory.extend(fresh);
        let (shape, scores) = logits.try_extract_tensor::<f32>().map_err(failed)?;
        let words = shape.last().map_or(0, |w| *w as usize);
        if words == 0 || scores.len() < words {
            return Err(failed("the model gave no scores"));
        }
        Ok(scores[scores.len() - words..].to_vec())
    }
}

// ---------------------------------------------------------------- the sound as the model wants it

/// The log-mel spectrogram Whisper was trained on, `bands` × 3000, silence after the recording.
fn log_mel(samples: &[f32], bands: usize) -> Vec<f32> {
    let bins = FFT / 2 + 1;
    let filters = mel_filters(bands);
    let hann: Vec<f32> = (0..FFT)
        .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / FFT as f32).cos())
        .collect();
    let fft: Arc<dyn rustfft::Fft<f32>> = FftPlanner::new().plan_fft_forward(FFT);
    // Frames are centered on their sample; the sound is mirrored before its start.
    let at = |i: isize| samples.get(i.unsigned_abs()).copied().unwrap_or(0.0);
    let mut mel = vec![-10.0f32; bands * FRAMES];
    let mut frame = vec![Complex::new(0.0, 0.0); FFT];
    for f in 0..FRAMES.min(samples.len().div_ceil(HOP) + 2) {
        let start = (f * HOP) as isize - (FFT / 2) as isize;
        for (i, (x, w)) in frame.iter_mut().zip(&hann).enumerate() {
            *x = Complex::new(at(start + i as isize) * w, 0.0);
        }
        fft.process(&mut frame);
        for (band, filter) in filters.chunks_exact(bins).enumerate() {
            let power: f32 = filter
                .iter()
                .zip(&frame)
                .filter(|(w, _)| **w > 0.0)
                .map(|(w, x)| w * x.norm_sqr())
                .sum();
            mel[band * FRAMES + f] = power.max(1e-10).log10();
        }
    }
    let top = mel.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    for m in &mut mel {
        *m = (m.max(top - 8.0) + 4.0) / 4.0;
    }
    mel
}

/// Triangular filters on the Slaney mel scale, each of the same area (librosa's default).
fn mel_filters(bands: usize) -> Vec<f32> {
    const BREAK: f32 = 1000.0;
    let step = 200.0 / 3.0;
    let log_step = 6.4f32.ln() / 27.0;
    let to_mel = |hz: f32| {
        if hz < BREAK {
            hz / step
        } else {
            BREAK / step + (hz / BREAK).ln() / log_step
        }
    };
    let to_hz = |mel: f32| {
        if mel < BREAK / step {
            mel * step
        } else {
            BREAK * (log_step * (mel - BREAK / step)).exp()
        }
    };
    let bins = FFT / 2 + 1;
    let top = to_mel(RATE as f32 / 2.0);
    let edges: Vec<f32> = (0..bands + 2)
        .map(|i| to_hz(top * i as f32 / (bands + 1) as f32))
        .collect();
    edges
        .windows(3)
        .flat_map(|e| {
            let (low, mid, high) = (e[0], e[1], e[2]);
            (0..bins).map(move |b| {
                let hz = b as f32 * RATE as f32 / FFT as f32;
                let up = (hz - low) / (mid - low);
                let down = (high - hz) / (high - mid);
                up.min(down).max(0.0) * 2.0 / (high - low)
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filters_are_whispers() {
        // From Whisper's own mel_filters.npz.
        let f = mel_filters(80);
        assert_eq!(f.len(), 80 * 201);
        assert!((f[1] - 0.024_862_6).abs() < 1e-5, "{}", f[1]);
        assert_eq!(f[0], 0.0);
        assert!(
            f.as_chunks::<201>()
                .0
                .iter()
                .all(|b| b.iter().any(|w| *w > 0.0))
        );
    }

    #[test]
    fn a_long_recording_is_cut_where_it_is_quiet() {
        let mut s = vec![0.3; WINDOW + 10 * RATE];
        s[27 * RATE..27 * RATE + RATE / 2].fill(0.0);
        let parts = windows(&s);
        assert_eq!(parts.len(), 2);
        assert!((27 * RATE..=27 * RATE + RATE / 2).contains(&parts[0].len()));
        assert_eq!(parts.iter().map(|p| p.len()).sum::<usize>(), s.len());
        assert_eq!(windows(&s[..RATE]).len(), 1);
        assert!(windows(&[]).is_empty());
    }

    #[test]
    fn stops_when_the_model_repeats_itself() {
        assert_eq!(stuttered(&[1, 2, 3, 4, 5, 6, 7]), None);
        assert_eq!(stuttered(&[9, 4, 4, 4, 4, 4]), Some(4));
        assert_eq!(stuttered(&[9, 1, 2, 1, 2, 1, 2, 1, 2, 1, 2]), Some(8));
    }

    #[test]
    fn expects_the_members_language_when_unsure() {
        let words = Words {
            bytes: vec![],
            end: 0,
            start: 1,
            transcribe: 4,
            no_times: 5,
            nothing: None,
            languages: [("<|fr|>".into(), 2), ("<|ru|>".into(), 3)].into(),
            never: vec![],
            never_first: vec![],
        };
        let unsure = [0.0, 0.0, 0.5, 1.0];
        assert_eq!(words.language(&unsure, Some("<|fr|>")), Some(2));
        assert_eq!(words.language(&unsure, Some("<|xx|>")), Some(3));
        assert_eq!(words.language(&unsure, None), Some(3));
        assert_eq!(
            words.language(&[0.0, 0.0, 0.5, 9.0], Some("<|fr|>")),
            Some(3)
        );
    }

    #[test]
    fn bytes_of_a_vocabulary() {
        let t = byte_of();
        assert_eq!(t.len(), 256);
        assert_eq!(t[&'Ġ'], b' ');
        assert_eq!(t[&'A'], b'A');
        let e: Vec<u8> = "Ã©".chars().map(|c| t[&c]).collect();
        assert_eq!(e, "é".as_bytes());
    }

    #[test]
    fn a_tone_is_loud_in_one_place() {
        let tone: Vec<f32> = (0..RATE)
            .map(|i| (2.0 * PI * 440.0 * i as f32 / RATE as f32).sin())
            .collect();
        let mel = log_mel(&tone, 80);
        let loudest = (0..80)
            .max_by(|a, b| mel[a * FRAMES + 50].total_cmp(&mel[b * FRAMES + 50]))
            .unwrap();
        // 440 Hz: about the eleventh of 80 bands.
        assert!((9..=12).contains(&loudest), "{loudest}");
        // Silence follows, eight orders of magnitude lower.
        assert!((mel[loudest * FRAMES + 50] - mel[loudest * FRAMES + 2000] - 2.0).abs() < 1e-3);
    }

    /// Runs the default model when `HOMY_TEST_VOICE_DIR` names a folder holding its files (as the
    /// catalog names them) and recordings: `<name>.wav` or `.ogg` with what is said in `<name>.txt`.
    /// The first two letters of the name are the language of the member who speaks.
    #[tokio::test]
    async fn the_default_model_understands_speech() {
        let Ok(dir) = std::env::var("HOMY_TEST_VOICE_DIR") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        let spec = crate::Catalog::builtin()
            .default_for(crate::Capability::Voice)
            .unwrap()
            .clone();
        let rt = Runtime::new(crate::Store::new(dir.join("models")), 1, 4);
        println!("self-test {} ms", rt.self_test(&spec).await.unwrap());
        let (mut wrong, mut total) = (0, 0);
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .collect();
        files.sort();
        for f in files {
            if !f.extension().is_some_and(|e| e == "wav" || e == "ogg") {
                continue;
            }
            let said = std::fs::read_to_string(f.with_extension("txt")).unwrap_or_default();
            let samples = audio::decode(&std::fs::read(&f).unwrap(), 600).unwrap();
            let seconds = samples.len() / RATE;
            let start = std::time::Instant::now();
            let name = f.file_name().unwrap().to_string_lossy().into_owned();
            let heard = rt.transcribe(&spec, samples, name.get(..2)).await.unwrap();
            let (a, b) = (plain(&said), plain(&heard));
            let d = distance(&a, &b);
            wrong += d;
            total += a.len();
            println!(
                "{:14} {seconds:3} s in {:5.1?}  {d}/{} {heard}",
                name,
                start.elapsed(),
                a.len()
            );
        }
        println!("{wrong} words wrong of {total}");
        assert!(wrong * 8 <= total, "{wrong}/{total}");
    }

    fn plain(s: &str) -> Vec<String> {
        s.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect()
    }

    fn distance(a: &[String], b: &[String]) -> usize {
        let mut row: Vec<usize> = (0..=b.len()).collect();
        for (i, x) in a.iter().enumerate() {
            let mut before = row[0];
            row[0] = i + 1;
            for (j, y) in b.iter().enumerate() {
                let here = (before + usize::from(x != y))
                    .min(row[j] + 1)
                    .min(row[j + 1] + 1);
                before = row[j + 1];
                row[j + 1] = here;
            }
        }
        row[b.len()]
    }
}
