//! Speech recordings as samples: voice messages from chat apps (Ogg Opus) and what the app's
//! microphone records (WAV). Everything becomes 16 kHz mono, which speech models listen to.

use ogg::PacketReader;
use opus_decoder::OpusDecoder;
use std::io::Cursor;

/// Samples per second of a decoded recording.
pub const RATE: usize = 16_000;

/// The longest Opus packet, 120 ms.
const PACKET: usize = RATE * 120 / 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AudioError {
    /// Not Ogg Opus nor 16-bit WAV at 16 kHz, or damaged.
    #[error("this recording can't be read")]
    Unreadable,
    #[error("this recording is too long")]
    TooLong,
}

type Result<T> = std::result::Result<T, AudioError>;

/// The samples of a recording of at most `seconds`.
pub fn decode(bytes: &[u8], seconds: usize) -> Result<Vec<f32>> {
    let max = seconds * RATE;
    let samples = match bytes {
        [b'O', b'g', b'g', b'S', ..] => opus(bytes, max)?,
        [b'R', b'I', b'F', b'F', ..] => read_wav(bytes)?,
        _ => return Err(AudioError::Unreadable),
    };
    if samples.len() > max {
        return Err(AudioError::TooLong);
    }
    Ok(samples)
}

fn opus(bytes: &[u8], max: usize) -> Result<Vec<f32>> {
    let mut reader = PacketReader::new(Cursor::new(bytes));
    let head = match reader.read_packet() {
        Ok(Some(p)) if p.data.starts_with(b"OpusHead") && p.data.len() >= 19 => p.data,
        _ => return Err(AudioError::Unreadable),
    };
    // What the encoder put before the sound, counted at 48 kHz.
    let skip = usize::from(u16::from_le_bytes([head[10], head[11]])) * RATE / 48_000;
    let mut decoder = OpusDecoder::new(RATE as u32, 1).map_err(|_| AudioError::Unreadable)?;
    let mut block = [0.0f32; PACKET];
    let mut out = Vec::new();
    let mut tags = true;
    // A recording cut short or damaged half-way still says what comes before.
    while let Ok(Some(packet)) = reader.read_packet() {
        if std::mem::take(&mut tags) || packet.data.is_empty() {
            continue;
        }
        if let Ok(n) = decoder.decode_float(&packet.data, &mut block, false) {
            out.extend_from_slice(&block[..n.min(PACKET)]);
        }
        if out.len() > max + skip {
            return Err(AudioError::TooLong);
        }
    }
    if out.len() <= skip {
        return Err(AudioError::Unreadable);
    }
    out.drain(..skip);
    Ok(out)
}

/// 16-bit PCM at 16 kHz; several channels are mixed.
fn read_wav(bytes: &[u8]) -> Result<Vec<f32>> {
    let u16_at = |b: &[u8], i: usize| b.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |b: &[u8], i: usize| {
        b.get(i..i + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    };
    if bytes.get(8..12) != Some(b"WAVE") {
        return Err(AudioError::Unreadable);
    }
    let mut at = 12;
    let mut channels = 0;
    while let (Some(id), Some(size)) = (bytes.get(at..at + 4), u32_at(bytes, at + 4)) {
        let body = &bytes[at + 8..];
        let body = &body[..size.min(body.len())];
        match id {
            b"fmt " => {
                let ok = u16_at(body, 0) == Some(1)
                    && u32_at(body, 4) == Some(RATE)
                    && u16_at(body, 14) == Some(16);
                channels = usize::from(u16_at(body, 2).filter(|_| ok).unwrap_or(0));
                if channels == 0 {
                    return Err(AudioError::Unreadable);
                }
            }
            b"data" if channels > 0 => {
                return Ok(body
                    .chunks_exact(2 * channels)
                    .map(|frame| {
                        let sum: f32 = frame
                            .as_chunks()
                            .0
                            .iter()
                            .map(|s| f32::from(i16::from_le_bytes(*s)))
                            .sum();
                        sum / channels as f32 / 32768.0
                    })
                    .collect());
            }
            _ => {}
        }
        // Chunks are padded to an even size.
        at = at.saturating_add(8 + size + size % 2);
    }
    Err(AudioError::Unreadable)
}

/// A WAV file of 16 kHz mono samples.
pub fn wav(samples: &[f32]) -> Vec<u8> {
    let data = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(RATE as u32).to_le_bytes());
    out.extend_from_slice(&(RATE as u32 * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    out
}

/// Whether anything in the recording is loud enough to be speech.
pub fn silent(samples: &[f32]) -> bool {
    let loudest = samples
        .chunks(RATE / 10)
        .map(|c| c.iter().map(|s| s * s).sum::<f32>() / c.len() as f32)
        .fold(0.0, f32::max);
    loudest.sqrt() < 0.002
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Ajoute du lait à la liste de courses", as Telegram and WhatsApp send voice messages.
    const VOICE: &[u8] = include_bytes!("../tests/voice.ogg");

    #[test]
    fn reads_a_voice_message() {
        let samples = decode(VOICE, 60).unwrap();
        let seconds = samples.len() as f32 / RATE as f32;
        assert!((1.5..4.0).contains(&seconds), "{seconds} s");
        assert!(!silent(&samples));
        assert!(samples.iter().all(|s| s.abs() <= 1.5));
        assert_eq!(decode(VOICE, 1), Err(AudioError::TooLong));
        // Cut short on the way: what arrived is read.
        let half = decode(&VOICE[..VOICE.len() * 2 / 3], 60);
        assert!(half.is_ok_and(|s| s.len() < samples.len()));
    }

    #[test]
    fn reads_the_wav_it_writes() {
        let tone: Vec<f32> = (0..RATE).map(|i| (i as f32 * 0.17).sin() * 0.5).collect();
        let file = wav(&tone);
        let back = decode(&file, 2).unwrap();
        assert_eq!(back.len(), tone.len());
        assert!(back.iter().zip(&tone).all(|(a, b)| (a - b).abs() < 1e-3));
        assert_eq!(decode(&file, 0), Err(AudioError::TooLong));
    }

    #[test]
    fn refuses_what_is_not_a_recording() {
        assert_eq!(decode(b"", 9), Err(AudioError::Unreadable));
        assert_eq!(decode(b"%PDF-1.7", 9), Err(AudioError::Unreadable));
        assert_eq!(decode(b"OggS", 9), Err(AudioError::Unreadable));
        assert_eq!(decode(b"RIFF\0\0\0\0WAVE", 9), Err(AudioError::Unreadable));
        // Another rate than what the app records.
        let mut other = wav(&[0.0; 100]);
        other[24..28].copy_from_slice(&44_100u32.to_le_bytes());
        assert_eq!(decode(&other, 9), Err(AudioError::Unreadable));
        // A chunk that says it is bigger than any file.
        let mut huge = wav(&[0.0; 4]);
        huge[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode(&huge, 9).is_ok_and(|s| s.is_empty()) || decode(&huge, 9).is_err());
    }

    #[test]
    fn silence() {
        assert!(silent(&[0.0; 3200]));
        assert!(silent(&[]));
        let mut word = vec![0.0; 16_000];
        word[8000..9600].fill(0.1);
        assert!(!silent(&word));
    }
}
