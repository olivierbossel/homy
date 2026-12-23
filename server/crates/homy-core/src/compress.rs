//! Compressing photos and videos for storage: images re-encoded as JPEG (here) or WebP and AVIF
//! (through ffmpeg, when its encoders are there), videos as H.264 or HEVC. A result is only kept
//! when it is smaller than the original.
//!
//! Every function here blocks: call them from `spawn_blocking`.

use crate::video::Temp;
use image::{DynamicImage, ImageEncoder, imageops::FilterType};
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use utoipa::ToSchema;

/// How the household stores photos and videos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum StorageMode {
    /// As they were uploaded.
    #[default]
    Original,
    /// Re-encoded with the settings below; the original is replaced.
    Compressed,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum ImageFormat {
    #[default]
    Jpeg,
    Webp,
    Avif,
}

/// What a compressed photo keeps of its EXIF (JPEG only: WebP and AVIF keep none).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum KeepExif {
    #[default]
    All,
    NoLocation,
    None,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum VideoCodec {
    #[default]
    H264,
    Hevc,
}

/// The household's choices for compressed storage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct Compression {
    pub mode: StorageMode,
    pub format: ImageFormat,
    /// 50 to 95.
    pub quality: u32,
    /// Longest side of a photo in pixels (2048, 3072 or 4096); `None` keeps the size.
    pub max_side: Option<u32>,
    pub exif: KeepExif,
    pub video_codec: VideoCodec,
    /// Constant rate factor, 18 (best) to 34 (smallest).
    pub video_crf: u32,
    /// Shorter side of a video (720, 1080 or 2160); `None` keeps the size.
    pub video_max: Option<u32>,
    /// Audio bitrate in kbit/s (96, 128 or 192).
    pub audio_kbps: u32,
}

impl Default for Compression {
    fn default() -> Self {
        Self {
            mode: StorageMode::Original,
            format: ImageFormat::Jpeg,
            quality: 82,
            max_side: None,
            exif: KeepExif::All,
            video_codec: VideoCodec::H264,
            video_crf: 23,
            video_max: None,
            audio_kbps: 128,
        }
    }
}

impl Compression {
    pub fn validate(&self) -> Result<(), String> {
        if !(50..=95).contains(&self.quality) {
            return Err("photo quality is 50 to 95".into());
        }
        if self
            .max_side
            .is_some_and(|s| ![2048, 3072, 4096].contains(&s))
        {
            return Err("the longest side is 2048, 3072 or 4096 pixels".into());
        }
        if !(18..=34).contains(&self.video_crf) {
            return Err("video quality (CRF) is 18 to 34".into());
        }
        if self
            .video_max
            .is_some_and(|s| ![720, 1080, 2160].contains(&s))
        {
            return Err("video size is 720p, 1080p or 2160p".into());
        }
        if ![96, 128, 192].contains(&self.audio_kbps) {
            return Err("audio is 96, 128 or 192 kbit/s".into());
        }
        if self.mode == StorageMode::Compressed {
            let e = encoders();
            match self.format {
                ImageFormat::Webp if !e.webp => {
                    return Err("this server's ffmpeg can't write WebP".into());
                }
                ImageFormat::Avif if !e.avif => {
                    return Err("this server's ffmpeg can't write AVIF".into());
                }
                _ => {}
            }
            match self.video_codec {
                VideoCodec::H264 if !e.h264 => {
                    return Err("this server's ffmpeg can't write H.264".into());
                }
                VideoCodec::Hevc if !e.hevc => {
                    return Err("this server's ffmpeg can't write HEVC".into());
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// The encoders this server has (JPEG always; the others through ffmpeg).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
pub struct Encoders {
    pub webp: bool,
    pub avif: bool,
    pub h264: bool,
    pub hevc: bool,
}

/// Which encoders ffmpeg has (checked once).
pub fn encoders() -> Encoders {
    static E: OnceLock<Encoders> = OnceLock::new();
    *E.get_or_init(|| {
        let list = Command::new("ffmpeg")
            .args(["-hide_banner", "-encoders"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        let has = |name: &str| list.split_whitespace().any(|w| w == name);
        Encoders {
            webp: has("libwebp"),
            avif: has("libsvtav1") || has("libaom-av1"),
            h264: has("libx264"),
            hevc: has("libx265"),
        }
    })
}

/// A compressed file.
#[derive(Debug)]
pub struct Encoded {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    pub ext: &'static str,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// An image re-encoded with the household's choices, or `None` when that isn't smaller.
pub fn image(bytes: &[u8], mime: &str, c: &Compression) -> Result<Option<Encoded>, String> {
    let exif = crate::photos::read_exif(bytes);
    let mut img = crate::photos::upright(bytes, mime, exif.as_ref())?;
    if let Some(side) = c.max_side
        && img.width().max(img.height()) > side
    {
        img = img.resize(side, side, FilterType::Lanczos3);
    }
    let (width, height) = (img.width(), img.height());
    let (out, mime, ext) = match c.format {
        ImageFormat::Jpeg => (jpeg(&img, c, exif.as_ref())?, "image/jpeg", "jpg"),
        ImageFormat::Webp => (with_ffmpeg(&img, c, "webp")?, "image/webp", "webp"),
        ImageFormat::Avif => (with_ffmpeg(&img, c, "avif")?, "image/avif", "avif"),
    };
    Ok((out.len() < bytes.len()).then_some(Encoded {
        bytes: out,
        mime,
        ext,
        width: Some(width),
        height: Some(height),
    }))
}

fn jpeg(img: &DynamicImage, c: &Compression, exif: Option<&exif::Exif>) -> Result<Vec<u8>, String> {
    let rgb = img.to_rgb8();
    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, c.quality as u8);
    if let Some(block) = exif.and_then(|e| kept_exif(e, c.exif)) {
        enc.set_exif_metadata(block).map_err(|e| e.to_string())?;
    }
    enc.write_image(
        &rgb,
        rgb.width(),
        rgb.height(),
        image::ExtendedColorType::Rgb8,
    )
    .map_err(|e| e.to_string())?;
    Ok(out)
}

/// The EXIF fields to keep, as a TIFF block: the main image's, without its orientation (the
/// pixels are upright now), its size, the maker's notes, and with `NoLocation` the GPS ones.
pub fn kept_exif(exif: &exif::Exif, keep: KeepExif) -> Option<Vec<u8>> {
    if keep == KeepExif::None {
        return None;
    }
    let mut w = exif::experimental::Writer::new();
    let mut any = false;
    for f in exif.fields() {
        let skip = f.ifd_num != exif::In::PRIMARY
            || matches!(
                f.tag,
                exif::Tag::Orientation
                    | exif::Tag::MakerNote
                    | exif::Tag::PixelXDimension
                    | exif::Tag::PixelYDimension
                    | exif::Tag::ImageWidth
                    | exif::Tag::ImageLength
            )
            || (keep == KeepExif::NoLocation && f.tag.context() == exif::Context::Gps);
        if !skip {
            w.push_field(f);
            any = true;
        }
    }
    if !any {
        return None;
    }
    let mut out = Cursor::new(Vec::new());
    w.write(&mut out, exif.little_endian()).ok()?;
    Some(out.into_inner())
}

/// WebP or AVIF through ffmpeg, from a lossless PNG of the upright image.
fn with_ffmpeg(img: &DynamicImage, c: &Compression, ext: &str) -> Result<Vec<u8>, String> {
    let mut png = Vec::new();
    img.to_rgb8()
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    let input = Temp::with(&png, "png")?;
    let out = Temp::new(ext);
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-v", "error", "-y", "-i"]).arg(&input.0);
    let q = c.quality.to_string();
    if ext == "webp" {
        cmd.args(["-c:v", "libwebp", "-lossless", "0", "-quality", &q]);
    } else {
        let crf = avif_crf(c.quality).to_string();
        let encoder = if has_svt() { "libsvtav1" } else { "libaom-av1" };
        cmd.args(["-c:v", encoder, "-crf", &crf]);
        if encoder == "libaom-av1" {
            // libsvtav1 has no still-picture mode; one frame is enough for it.
            cmd.args(["-still-picture", "1"]);
        }
        cmd.args(["-pix_fmt", "yuv420p", "-frames:v", "1"]);
    }
    cmd.arg(&out.0);
    run(&mut cmd)?;
    std::fs::read(&out.0).map_err(|e| e.to_string())
}

fn has_svt() -> bool {
    static S: OnceLock<bool> = OnceLock::new();
    *S.get_or_init(|| {
        Command::new("ffmpeg")
            .args(["-hide_banner", "-h", "encoder=libsvtav1"])
            .stdin(Stdio::null())
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("libsvtav1"))
    })
}

/// The AV1 CRF (0 best to 63 smallest) for a 50–95 quality.
fn avif_crf(quality: u32) -> u32 {
    let q = quality.clamp(50, 95);
    (63 - (q - 50) * 53 / 45).max(10)
}

/// A video re-encoded with the household's choices, or `None` when that isn't smaller.
pub fn video(bytes: &[u8], ext: &str, c: &Compression) -> Result<Option<Encoded>, String> {
    let input = Temp::with(bytes, ext)?;
    let out = Temp::new("mp4");
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-v", "error", "-y", "-i"]).arg(&input.0).args([
        "-map",
        "0:v:0",
        "-map",
        "0:a:0?",
        "-map_metadata",
        "0",
    ]);
    if let Some(m) = c.video_max {
        // The shorter side at most `m`, either way up.
        let scale = format!("scale='if(gt(iw,ih),-2,min({m},iw))':'if(gt(iw,ih),min({m},ih),-2)'");
        cmd.args(["-vf", &scale]);
    }
    let crf = c.video_crf.to_string();
    match c.video_codec {
        VideoCodec::H264 => cmd.args(["-c:v", "libx264", "-preset", "medium", "-crf", &crf]),
        // Apple players want the `hvc1` tag.
        VideoCodec::Hevc => cmd.args([
            "-c:v", "libx265", "-preset", "medium", "-crf", &crf, "-tag:v", "hvc1",
        ]),
    };
    let audio = format!("{}k", c.audio_kbps);
    cmd.args(["-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", &audio])
        .args(["-movflags", "+faststart+use_metadata_tags", "-f", "mp4"])
        .arg(&out.0);
    run(&mut cmd)?;
    let encoded = std::fs::read(&out.0).map_err(|e| e.to_string())?;
    if encoded.len() >= bytes.len() {
        return Ok(None);
    }
    let probe = crate::video::probe(&out.0)?;
    Ok(Some(Encoded {
        bytes: encoded,
        mime: "video/mp4",
        ext: "mp4",
        width: probe.width,
        height: probe.height,
    }))
}

fn run(cmd: &mut Command) -> Result<(), String> {
    let out = cmd
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("can't run ffmpeg: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(err.lines().last().unwrap_or("ffmpeg failed").to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};

    /// A noisy photo-like JPEG at the best quality, so a re-encode is smaller.
    fn photo(w: u32, h: u32) -> Vec<u8> {
        let img: ImageBuffer<Rgb<u8>, _> = ImageBuffer::from_fn(w, h, |x, y| {
            let n = (x.wrapping_mul(7919) ^ y.wrapping_mul(104729)) % 61;
            Rgb([(x % 256) as u8, (y % 256) as u8, (n * 4) as u8])
        });
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 100)
            .encode_image(&img)
            .unwrap();
        out
    }

    #[test]
    fn validation() {
        let mut c = Compression::default();
        assert!(c.validate().is_ok());
        c.quality = 40;
        assert!(c.validate().is_err());
        c.quality = 80;
        c.max_side = Some(1000);
        assert!(c.validate().is_err());
        c.max_side = Some(2048);
        c.video_crf = 40;
        assert!(c.validate().is_err());
    }

    #[test]
    fn avif_quality_maps_to_crf() {
        assert_eq!(avif_crf(50), 63);
        assert!(avif_crf(82) < 40 && avif_crf(82) > 20);
        assert!(avif_crf(95) >= 10);
    }

    #[test]
    fn a_jpeg_gets_smaller_and_fits_the_longest_side() {
        let c = Compression {
            mode: StorageMode::Compressed,
            quality: 70,
            max_side: Some(2048),
            ..Compression::default()
        };
        let original = photo(2600, 1300);
        let e = image(&original, "image/jpeg", &c).unwrap().unwrap();
        assert!(e.bytes.len() < original.len());
        assert_eq!((e.width, e.height), (Some(2048), Some(1024)));
        assert_eq!(e.mime, "image/jpeg");
    }

    #[test]
    fn a_jpeg_becomes_a_smaller_avif() {
        if !encoders().avif {
            eprintln!("no ffmpeg with an AV1 encoder: skipped");
            return;
        }
        let c = Compression {
            mode: StorageMode::Compressed,
            format: ImageFormat::Avif,
            ..Compression::default()
        };
        let original = photo(800, 600);
        let e = image(&original, "image/jpeg", &c).unwrap().unwrap();
        assert_eq!(e.mime, "image/avif");
        assert!(e.bytes.len() < original.len());
    }

    #[test]
    fn a_video_is_reencoded_smaller() {
        if !crate::video::available() || !encoders().h264 {
            eprintln!("no ffmpeg with libx264: skipped");
            return;
        }
        // Two seconds of a noisy test pattern, nearly lossless, as an original.
        let src = Temp::new("mp4");
        let made = Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
            .arg("testsrc2=size=1280x720:rate=30:duration=2,noise=alls=40:allf=t")
            .args(["-c:v", "libx264", "-crf", "4", "-pix_fmt", "yuv420p"])
            .arg(&src.0)
            .status()
            .unwrap();
        assert!(made.success());
        let original = std::fs::read(&src.0).unwrap();
        let c = Compression {
            mode: StorageMode::Compressed,
            video_crf: 34,
            video_max: Some(720),
            ..Compression::default()
        };
        let e = video(&original, "mp4", &c).unwrap().unwrap();
        assert!(e.bytes.len() < original.len());
        assert_eq!(e.mime, "video/mp4");
        assert_eq!((e.width, e.height), (Some(1280), Some(720)));
    }

    #[test]
    fn location_can_be_left_out_of_the_exif() {
        // EXIF with a date and a GPS position.
        let block = {
            let date = exif::Field {
                tag: exif::Tag::DateTimeOriginal,
                ifd_num: exif::In::PRIMARY,
                value: exif::Value::Ascii(vec![b"2026:05:12 10:00:00".to_vec()]),
            };
            let lat = exif::Field {
                tag: exif::Tag::GPSLatitudeRef,
                ifd_num: exif::In::PRIMARY,
                value: exif::Value::Ascii(vec![b"N".to_vec()]),
            };
            let mut w = exif::experimental::Writer::new();
            w.push_field(&date);
            w.push_field(&lat);
            let mut out = Cursor::new(Vec::new());
            w.write(&mut out, false).unwrap();
            out.into_inner()
        };
        let parsed = exif::Reader::new().read_raw(block).unwrap();
        let has = |b: &[u8], tag| {
            exif::Reader::new()
                .read_raw(b.to_vec())
                .unwrap()
                .get_field(tag, exif::In::PRIMARY)
                .is_some()
        };
        let all = kept_exif(&parsed, KeepExif::All).unwrap();
        assert!(has(&all, exif::Tag::GPSLatitudeRef));
        let no_gps = kept_exif(&parsed, KeepExif::NoLocation).unwrap();
        assert!(has(&no_gps, exif::Tag::DateTimeOriginal));
        assert!(!has(&no_gps, exif::Tag::GPSLatitudeRef));
        assert!(kept_exif(&parsed, KeepExif::None).is_none());
    }

    #[test]
    fn a_result_that_is_not_smaller_is_not_kept() {
        let c = Compression {
            quality: 95,
            ..Compression::default()
        };
        // A tiny, already small JPEG.
        let mut tiny = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut tiny, 10)
            .encode_image(&ImageBuffer::<Rgb<u8>, _>::from_pixel(
                16,
                16,
                Rgb([9, 9, 9]),
            ))
            .unwrap();
        assert!(image(&tiny, "image/jpeg", &c).unwrap().is_none());
    }
}
