//! Leaving out where a photo or a video was taken, without touching its picture: the file is
//! rewritten with only the metadata known to be harmless (its orientation, date and camera).
//! Whatever isn't understood is dropped, and a file that can't be read is refused, never passed on.
//!
//! Every function here blocks: call them from `spawn_blocking`.

use crate::video::Temp;
use std::io::Cursor;
use std::path::Path;
use std::process::Command;

type Cleaned = Result<Vec<u8>, String>;

/// The EXIF fields kept. A list of what stays, as makers put positions in fields of their own.
const KEPT: &[exif::Tag] = &[
    exif::Tag::Orientation,
    exif::Tag::DateTime,
    exif::Tag::DateTimeOriginal,
    exif::Tag::OffsetTimeOriginal,
    exif::Tag::Make,
    exif::Tag::Model,
    exif::Tag::LensModel,
    exif::Tag::ExposureTime,
    exif::Tag::FNumber,
    exif::Tag::PhotographicSensitivity,
    exif::Tag::FocalLength,
];

/// An image without its location, told by its content: JPEG, PNG or WebP.
pub fn image(bytes: &[u8]) -> Cleaned {
    if bytes.starts_with(&[0xff, 0xd8]) {
        jpeg(bytes)
    } else if bytes.starts_with(PNG) {
        png(bytes)
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        webp(bytes)
    } else {
        Err("can't take the location out of this type of image".into())
    }
}

/// The kept EXIF fields of an image, as a TIFF block.
fn kept(bytes: &[u8]) -> Option<Vec<u8>> {
    let all = crate::photos::read_exif(bytes)?;
    let mut w = exif::experimental::Writer::new();
    let mut any = false;
    for f in all.fields() {
        if f.ifd_num == exif::In::PRIMARY && KEPT.contains(&f.tag) {
            w.push_field(f);
            any = true;
        }
    }
    let mut out = Cursor::new(Vec::new());
    (any && w.write(&mut out, all.little_endian()).is_ok()).then(|| out.into_inner())
}

fn cut_short() -> String {
    "the image is cut short".into()
}

/// Segments of a JPEG up to the end of its main picture: what phones append after it (a second
/// picture, a motion video) has metadata of its own.
fn jpeg(b: &[u8]) -> Cleaned {
    let mut out = vec![0xff, 0xd8];
    if let Some(block) = kept(b).filter(|e| e.len() + 8 <= usize::from(u16::MAX)) {
        out.extend([0xff, 0xe1]);
        out.extend(((block.len() + 8) as u16).to_be_bytes());
        out.extend(b"Exif\0\0");
        out.extend(block);
    }
    let mut i = 2;
    loop {
        if *b.get(i).ok_or_else(cut_short)? != 0xff {
            return Err("not a JPEG".into());
        }
        // Any number of 0xff may come before a marker.
        while *b.get(i + 1).ok_or_else(cut_short)? == 0xff {
            i += 1;
        }
        let marker = b[i + 1];
        if marker == 0xd9 {
            out.extend([0xff, 0xd9]);
            return Ok(out);
        }
        let len = b.get(i + 2..i + 4).ok_or_else(cut_short)?;
        let end = i + 2 + usize::from(u16::from_be_bytes([len[0], len[1]]));
        let segment = b.get(i..end).ok_or_else(cut_short)?;
        let body = segment.get(4..).unwrap_or_default();
        let keep = match marker {
            // JFIF, the color profile (not the index of appended pictures) and Adobe's colors.
            0xe0 => body.starts_with(b"JFIF"),
            0xe2 => body.starts_with(b"ICC_PROFILE"),
            0xee => body.starts_with(b"Adobe"),
            0xe1..=0xef | 0xfe => false,
            _ => true,
        };
        if keep {
            out.extend_from_slice(segment);
        }
        i = end;
        if marker == 0xda {
            // The picture itself, up to the next marker that isn't part of it.
            let from = i;
            loop {
                match (b.get(i), b.get(i + 1)) {
                    (Some(0xff), Some(0x00 | 0xd0..=0xd7)) => i += 2,
                    (Some(0xff), Some(0xff)) => i += 1,
                    (Some(0xff), Some(_)) => break,
                    (Some(_), Some(_)) => i += 1,
                    _ => return Err(cut_short()),
                }
            }
            out.extend_from_slice(&b[from..i]);
        }
    }
}

const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
/// PNG chunks that make the picture and its colors, and those of animations.
const PNG_KEPT: &[&[u8; 4]] = &[
    b"IHDR", b"PLTE", b"IDAT", b"IEND", b"tRNS", b"cHRM", b"gAMA", b"iCCP", b"sBIT", b"sRGB",
    b"cICP", b"bKGD", b"pHYs", b"acTL", b"fcTL", b"fdAT",
];

fn png(b: &[u8]) -> Cleaned {
    let mut out = PNG.to_vec();
    let mut i = PNG.len();
    loop {
        let head = b.get(i..i + 8).ok_or_else(cut_short)?;
        let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let kind: &[u8] = &head[4..8];
        let end = i + 12 + len;
        let chunk = b.get(i..end).ok_or_else(cut_short)?;
        if PNG_KEPT.iter().any(|k| k.as_slice() == kind) {
            out.extend_from_slice(chunk);
        }
        if kind == b"IHDR"
            && let Some(block) = kept(b)
        {
            let mut body = b"eXIf".to_vec();
            body.extend(&block);
            let mut crc = flate2::Crc::new();
            crc.update(&body);
            out.extend((block.len() as u32).to_be_bytes());
            out.extend(body);
            out.extend(crc.sum().to_be_bytes());
        }
        if kind == b"IEND" {
            return Ok(out);
        }
        i = end;
    }
}

fn webp(b: &[u8]) -> Cleaned {
    const EXIF: u8 = 0x08;
    const XMP: u8 = 0x04;
    let block = kept(b);
    let mut out = b[..12].to_vec();
    let mut extended = false;
    let mut i = 12;
    while i + 8 <= b.len() {
        let kind = &b[i..i + 4];
        let len = u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize;
        let data = b.get(i + 8..i + 8 + len).ok_or_else(cut_short)?;
        if [
            b"VP8X", b"VP8 ", b"VP8L", b"ALPH", b"ANIM", b"ANMF", b"ICCP",
        ]
        .iter()
        .any(|k| k.as_slice() == kind)
        {
            let at = out.len();
            out.extend_from_slice(&b[i..i + 8]);
            out.extend_from_slice(data);
            if len % 2 == 1 {
                out.push(0);
            }
            if kind == b"VP8X" && len > 0 {
                extended = true;
                out[at + 8] &= !(EXIF | XMP);
                if block.is_some() {
                    out[at + 8] |= EXIF;
                }
            }
        }
        i += 8 + len + len % 2;
    }
    // Only the extended format holds EXIF.
    if let Some(block) = block.filter(|_| extended) {
        out.extend(b"EXIF");
        out.extend((block.len() as u32).to_le_bytes());
        out.extend(&block);
        if block.len() % 2 == 1 {
            out.push(0);
        }
    }
    let size = (out.len() - 8) as u32;
    out[4..8].copy_from_slice(&size.to_le_bytes());
    Ok(out)
}

/// Copy the picture and the sound of a video, and nothing else, into the file `out`.
pub fn video(bytes: &[u8], ext: &str, out: &Path) -> Result<(), String> {
    if !crate::video::available() {
        return Err("no ffmpeg to take the location out of the video".into());
    }
    let input = Temp::with(bytes, ext)?;
    let format = match ext {
        "webm" => "webm",
        "mov" => "mov",
        "3gp" => "3gp",
        _ => "mp4",
    };
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-v", "error", "-y", "-i"])
        .arg(&input.0)
        .args(["-map", "0:v:0", "-map", "0:a:0?", "-c", "copy", "-dn"])
        .args(["-map_metadata", "-1", "-map_metadata:s:v", "-1"])
        .args(["-map_chapters", "-1"]);
    if format != "webm" {
        cmd.args(["-movflags", "+faststart"]);
    }
    cmd.args(["-f", format]).arg(out);
    crate::video::run(&mut cmd).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ExtendedColorType, ImageEncoder};

    fn ascii(tag: exif::Tag, text: &str) -> exif::Field {
        exif::Field {
            tag,
            ifd_num: exif::In::PRIMARY,
            value: exif::Value::Ascii(vec![text.as_bytes().to_vec()]),
        }
    }

    /// EXIF turned on its side, with a date and a position.
    fn block() -> Vec<u8> {
        let fields = [
            exif::Field {
                tag: exif::Tag::Orientation,
                ifd_num: exif::In::PRIMARY,
                value: exif::Value::Short(vec![6]),
            },
            ascii(exif::Tag::DateTimeOriginal, "2026:05:12 10:00:00"),
            ascii(exif::Tag::GPSLatitudeRef, "N"),
        ];
        let mut w = exif::experimental::Writer::new();
        fields.iter().for_each(|f| w.push_field(f));
        let mut out = Cursor::new(Vec::new());
        w.write(&mut out, false).unwrap();
        out.into_inner()
    }

    const PIXELS: [u8; 16 * 8 * 3] = [90; 16 * 8 * 3];

    fn a_jpeg() -> Vec<u8> {
        let mut out = Vec::new();
        let mut e = image::codecs::jpeg::JpegEncoder::new(&mut out);
        e.set_exif_metadata(block()).unwrap();
        e.write_image(&PIXELS, 16, 8, ExtendedColorType::Rgb8)
            .unwrap();
        out
    }

    /// The picture is the same, upright the same way, dated, and nowhere.
    fn check(before: &[u8], after: &[u8]) {
        let e = crate::photos::read_exif(after).expect("EXIF");
        let has = |t| e.get_field(t, exif::In::PRIMARY).is_some();
        assert!(has(exif::Tag::Orientation) && has(exif::Tag::DateTimeOriginal));
        assert!(!has(exif::Tag::GPSLatitudeRef));
        let pixels = |b: &[u8]| image::load_from_memory(b).unwrap().to_rgb8();
        assert_eq!(pixels(before), pixels(after));
    }

    #[test]
    fn a_jpeg_loses_its_position_only() {
        let before = a_jpeg();
        assert!(
            crate::photos::read_exif(&before)
                .unwrap()
                .get_field(exif::Tag::GPSLatitudeRef, exif::In::PRIMARY)
                .is_some()
        );
        check(&before, &jpeg(&before).unwrap());
    }

    #[test]
    fn xmp_and_what_is_appended_go() {
        let mut b = a_jpeg();
        let xmp = b"http://ns.adobe.com/xap/1.0/\0exif:GPSLatitude=46,12N";
        let mut segment = vec![0xff, 0xe1];
        segment.extend(((xmp.len() + 2) as u16).to_be_bytes());
        segment.extend(xmp);
        b.splice(2..2, segment);
        b.extend(b"a motion video with GPSLatitude");
        let out = jpeg(&b).unwrap();
        assert!(!out.windows(11).any(|w| w == b"GPSLatitude"));
        check(&b, &out);
    }

    #[test]
    fn png_and_webp() {
        let mut p = Vec::new();
        let mut e = image::codecs::png::PngEncoder::new(&mut p);
        e.set_exif_metadata(block()).unwrap();
        e.write_image(&PIXELS, 16, 8, ExtendedColorType::Rgb8)
            .unwrap();
        check(&p, &image(&p).unwrap());

        let mut w = Vec::new();
        let mut e = image::codecs::webp::WebPEncoder::new_lossless(&mut w);
        e.set_exif_metadata(block()).unwrap();
        e.write_image(&PIXELS, 16, 8, ExtendedColorType::Rgb8)
            .unwrap();
        check(&w, &image(&w).unwrap());
    }

    #[test]
    fn what_is_not_understood_is_refused() {
        assert!(image(b"GIF89a").is_err());
        let b = a_jpeg();
        assert!(image(&b[..b.len() / 2]).is_err());
        assert!(image(&[0xff, 0xd8]).is_err());
    }

    #[test]
    fn a_video_loses_its_position() {
        if !crate::video::available() {
            eprintln!("no ffmpeg: skipped");
            return;
        }
        let src = Temp::new("mov");
        let made = Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
            .arg("testsrc2=size=64x48:rate=5:duration=1")
            .args(["-metadata", "location=+46.2044+006.1432/"])
            .args(["-c:v", "libx264", "-pix_fmt", "yuv420p"])
            .arg(&src.0)
            .status()
            .unwrap();
        assert!(made.success());
        assert!(crate::video::probe(&src.0).unwrap().location.is_some());
        let out = Temp::new("mov");
        video(&std::fs::read(&src.0).unwrap(), "mov", &out.0).unwrap();
        let p = crate::video::probe(&out.0).unwrap();
        assert_eq!((p.location, p.width), (None, Some(64)));
        let bytes = std::fs::read(&out.0).unwrap();
        assert!(!bytes.windows(8).any(|w| w == b"+46.2044"));
    }
}
