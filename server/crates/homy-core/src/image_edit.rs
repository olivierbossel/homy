//! Editing a picture: the app sends what to do (turn, crop, light), and it is done here on the
//! full-size file, so that nothing is lost to the size of a screen. When and where it was taken
//! stay in it.

use crate::compress::{self, Compression, ImageFormat, KeepExif};
use crate::files_edit::{self, Save, Saved, Target};
use crate::spaces::{Space, Viewer};
use crate::{Error, Result, Stores, documents, photos};
use bytes::Bytes;
use image::{DynamicImage, GenericImageView, ImageEncoder, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

/// Quality of an edited JPEG or WebP: high, as the picture was already compressed once.
const QUALITY: u32 = 92;

/// A part of the picture, as fractions (0 to 1) of its width and height.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize, ToSchema)]
pub struct Crop {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// What to do to a picture, in this order.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize, ToSchema)]
#[serde(default)]
pub struct ImageEdit {
    /// Quarter turns clockwise (0 to 3).
    pub turns: u8,
    /// Mirrored, left to right.
    pub flip: bool,
    /// Degrees clockwise (-45 to 45). What would leave empty corners is cut, keeping the shape.
    pub angle: f32,
    /// The part to keep of the result.
    pub crop: Option<Crop>,
    /// -100 to 100, as the CSS filters `brightness`, `contrast` and `saturate` show it: half as
    /// much light or contrast at -100, half more at 100; no color at -100, twice at 100.
    pub brightness: i16,
    pub contrast: i16,
    pub saturation: i16,
}

/// The picture types that can be edited.
pub fn accepts(mime: &str) -> bool {
    matches!(mime, "image/jpeg" | "image/png" | "image/webp") || crate::heif::is_heif(mime)
}

impl ImageEdit {
    pub fn validate(&self) -> Result<()> {
        let crop_ok = self.crop.is_none_or(|c| {
            [c.x, c.y, c.width, c.height].iter().all(|v| v.is_finite())
                && c.x >= 0.0
                && c.y >= 0.0
                && c.width > 0.0
                && c.height > 0.0
                && c.x + c.width <= 1.001
                && c.y + c.height <= 1.001
        });
        let light = [self.brightness, self.contrast, self.saturation];
        if self.turns > 3
            || !self.angle.is_finite()
            || self.angle.abs() > 45.0
            || !crop_ok
            || light.iter().any(|v| v.abs() > 100)
        {
            return Err(Error::validation("This edit can't be applied."));
        }
        Ok(())
    }

    /// Apply it to an upright picture. Blocking.
    pub fn apply(&self, img: DynamicImage) -> DynamicImage {
        let mut img = match self.turns {
            1 => img.rotate90(),
            2 => img.rotate180(),
            3 => img.rotate270(),
            _ => img,
        };
        if self.flip {
            img = img.fliph();
        }
        img = if self.angle == 0.0 {
            match self.crop {
                Some(c) => {
                    let (x, y, w, h) = pixels(c, img.width() as f32, img.height() as f32);
                    img.crop_imm(x, y, w, h)
                }
                None => img,
            }
        } else {
            DynamicImage::ImageRgba8(self.straighten(&img))
        };
        if (self.brightness, self.contrast, self.saturation) == (0, 0, 0) {
            return img;
        }
        let mut img = img.to_rgba8();
        self.light(&mut img);
        DynamicImage::ImageRgba8(img)
    }

    /// Turn it by `angle` around its middle, and keep the largest part of its shape that has no
    /// empty corner, then the crop of that.
    fn straighten(&self, img: &DynamicImage) -> RgbaImage {
        let src = img.to_rgba8();
        let (w, h) = (src.width() as f32, src.height() as f32);
        let (sin, cos) = self.angle.to_radians().sin_cos();
        let zoom = cos + sin.abs() * (w / h).max(h / w);
        let (cw, ch) = (w / zoom, h / zoom);
        let whole = Crop {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        };
        let (x0, y0, out_w, out_h) = pixels(self.crop.unwrap_or(whole), cw, ch);
        RgbaImage::from_fn(out_w, out_h, |x, y| {
            // From the middle of the result, turned back into the picture.
            let dx = (x0 + x) as f32 + 0.5 - cw / 2.0;
            let dy = (y0 + y) as f32 + 0.5 - ch / 2.0;
            let sx = (dx * cos + dy * sin + w / 2.0 - 0.5).clamp(0.0, w - 1.0);
            let sy = (-dx * sin + dy * cos + h / 2.0 - 0.5).clamp(0.0, h - 1.0);
            between(&src, sx, sy)
        })
    }

    fn light(&self, img: &mut RgbaImage) {
        let b = 1.0 + f32::from(self.brightness) / 200.0;
        let c = 1.0 + f32::from(self.contrast) / 200.0;
        let s = 1.0 + f32::from(self.saturation) / 100.0;
        // Light and contrast change each color by itself: one table for all.
        let table: Vec<f32> = (0..=255u8)
            .map(|v| {
                let lit = (f32::from(v) * b).min(255.0);
                ((lit - 127.5) * c + 127.5).clamp(0.0, 255.0)
            })
            .collect();
        for p in img.pixels_mut() {
            let [r, g, b, a] = p.0;
            let (r, g, b) = (
                table[usize::from(r)],
                table[usize::from(g)],
                table[usize::from(b)],
            );
            let grey = 0.213 * r + 0.715 * g + 0.072 * b;
            let mix = |v: f32| (grey + (v - grey) * s).round().clamp(0.0, 255.0) as u8;
            p.0 = [mix(r), mix(g), mix(b), a];
        }
    }
}

/// A crop in pixels of a `w`×`h` picture, never empty and never outside.
fn pixels(c: Crop, w: f32, h: f32) -> (u32, u32, u32, u32) {
    let (max_w, max_h) = ((w.floor() as u32).max(1), (h.floor() as u32).max(1));
    let x = ((c.x * w).round() as u32).min(max_w - 1);
    let y = ((c.y * h).round() as u32).min(max_h - 1);
    let width = ((c.width * w).round() as u32).clamp(1, max_w - x);
    let height = ((c.height * h).round() as u32).clamp(1, max_h - y);
    (x, y, width, height)
}

/// The color at a point between pixels.
fn between(img: &RgbaImage, x: f32, y: f32) -> Rgba<u8> {
    let (x0, y0) = (x as u32, y as u32);
    let (x1, y1) = (
        (x0 + 1).min(img.width() - 1),
        (y0 + 1).min(img.height() - 1),
    );
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let (a, b) = (img.get_pixel(x0, y0).0, img.get_pixel(x1, y0).0);
    let (c, d) = (img.get_pixel(x0, y1).0, img.get_pixel(x1, y1).0);
    Rgba(std::array::from_fn(|i| {
        let top = f32::from(a[i]) * (1.0 - fx) + f32::from(b[i]) * fx;
        let low = f32::from(c[i]) * (1.0 - fx) + f32::from(d[i]) * fx;
        (top * (1.0 - fy) + low * fy).round() as u8
    }))
}

/// An edited picture, as a file.
#[derive(Debug)]
pub struct Edited {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    pub ext: &'static str,
}

/// Edit a picture file. PNG and WebP stay what they are; the others become JPEG. Blocking.
pub fn edit(bytes: &[u8], mime: &str, e: &ImageEdit) -> std::result::Result<Edited, String> {
    let exif = photos::read_exif(bytes);
    let img = e.apply(photos::upright(bytes, mime, exif.as_ref())?);
    let kept = exif
        .as_ref()
        .and_then(|e| compress::kept_exif(e, KeepExif::All));
    let clear = img.color().has_alpha() && img.pixels().any(|(_, _, p)| p.0[3] < 255);
    let mut out = Vec::new();
    match mime {
        "image/png" => {
            let mut enc = image::codecs::png::PngEncoder::new(&mut out);
            if let Some(block) = kept {
                enc.set_exif_metadata(block).map_err(|e| e.to_string())?;
            }
            let img = if clear {
                img
            } else {
                DynamicImage::ImageRgb8(img.to_rgb8())
            };
            img.write_with_encoder(enc).map_err(|e| e.to_string())?;
            Ok(Edited {
                bytes: out,
                mime: "image/png",
                ext: "png",
            })
        }
        "image/webp" => {
            let c = Compression {
                format: ImageFormat::Webp,
                quality: QUALITY,
                ..Compression::default()
            };
            let bytes = if !clear && compress::encoders().webp {
                compress::with_ffmpeg(&img, &c, "webp")?
            } else {
                img.write_with_encoder(image::codecs::webp::WebPEncoder::new_lossless(&mut out))
                    .map_err(|e| e.to_string())?;
                out
            };
            Ok(Edited {
                bytes,
                mime: "image/webp",
                ext: "webp",
            })
        }
        _ => {
            let mut enc =
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, QUALITY as u8);
            if let Some(block) = kept {
                enc.set_exif_metadata(block).map_err(|e| e.to_string())?;
            }
            DynamicImage::ImageRgb8(img.to_rgb8())
                .write_with_encoder(enc)
                .map_err(|e| e.to_string())?;
            Ok(Edited {
                bytes: out,
                mime: "image/jpeg",
                ext: "jpg",
            })
        }
    }
}

/// `name` with the extension of the file it now is.
fn renamed(name: &str, from: &str, e: &Edited) -> String {
    if from == e.mime {
        return name.to_string();
    }
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    format!("{stem}.{}", e.ext)
}

/// The item's picture, edited: its file and the name for it. Checks who may.
pub async fn render(
    db: &PgPool,
    storage: &Stores,
    v: &Viewer,
    t: Target,
    name: Option<&str>,
    e: ImageEdit,
) -> Result<(String, &'static str, Bytes)> {
    e.validate()?;
    let (file, filename, mime) = files_edit::file_of(db, v, t).await?;
    if !accepts(&mime) {
        return Err(Error::validation("This kind of picture can't be edited."));
    }
    let bytes = crate::files::content(db, storage, v.household_id, file)
        .await?
        .bytes;
    let from = mime.clone();
    let done = homy_jobs::blocking(move || edit(&bytes, &mime, &e))
        .await
        .map_err(Error::internal)?
        .map_err(|e| {
            tracing::warn!("cannot edit a picture: {e}");
            Error::validation("This picture can't be read.")
        })?;
    let name = renamed(name.unwrap_or(&filename), &from, &done);
    Ok((name, done.mime, Bytes::from(done.bytes)))
}

/// Edit the item's picture in place; what it was becomes a version.
pub async fn save(
    db: &PgPool,
    storage: &Stores,
    v: &Viewer,
    t: Target,
    base: Option<Uuid>,
    e: ImageEdit,
) -> Result<Saved> {
    // Before the work: someone may have changed it, or it can't be.
    files_edit::check(db, v, t, base).await?;
    if let Target::Photo(id) = t {
        let kind: String = sqlx::query_scalar("SELECT kind FROM photos WHERE id = $1")
            .bind(id)
            .fetch_one(db)
            .await?;
        if kind != "photo" {
            return Err(Error::validation(
                "A Live Photo is only saved as a copy: its motion would no longer fit.",
            ));
        }
    }
    let (filename, mime, bytes) = render(db, storage, v, t, None, e).await?;
    files_edit::save(
        db,
        storage,
        v,
        t,
        Save {
            base,
            filename,
            mime: mime.into(),
            bytes,
            autosave: false,
        },
    )
    .await
}

/// Edit a photo or a document into a new one beside it, called `name`.
pub async fn copy(
    db: &PgPool,
    storage: &Stores,
    v: &Viewer,
    t: Target,
    name: &str,
    e: ImageEdit,
) -> Result<Uuid> {
    let (filename, mime, bytes) = render(db, storage, v, t, Some(name), e).await?;
    match t {
        Target::Photo(id) => {
            let (space, album): (Uuid, Option<Uuid>) =
                sqlx::query_as("SELECT space_id, home_album_id FROM photos WHERE id = $1")
                    .bind(id)
                    .fetch_one(db)
                    .await?;
            let made = photos::upload(
                db,
                storage,
                v,
                photos::NewPhoto {
                    filename,
                    mime: Some(mime.into()),
                    bytes,
                    space: Some(Space::Id(space)),
                },
            )
            .await?;
            // Beside the first one: its date too, which not every format holds.
            sqlx::query(
                "UPDATE photos n SET taken_at = o.taken_at, lat = o.lat, lon = o.lon,
                        place_city = o.place_city, place_country = o.place_country
                 FROM photos o WHERE n.id = $1 AND o.id = $2",
            )
            .bind(made.id)
            .bind(id)
            .execute(db)
            .await?;
            if album.is_some() {
                photos::file_photos(
                    db,
                    v,
                    photos::FilePhotos {
                        photo_ids: vec![made.id],
                        album_id: album,
                        pattern: None,
                    },
                )
                .await?;
            }
            Ok(made.id)
        }
        Target::Document(id) => {
            let d = documents::get_document(db, v, id).await?;
            let made = documents::upload(
                db,
                storage,
                v,
                documents::NewDocument {
                    title: Some(
                        filename
                            .rsplit_once('.')
                            .map_or(filename.clone(), |(s, _)| s.into()),
                    ),
                    filename,
                    mime: Some(mime.into()),
                    bytes,
                    folder_id: d.folder_id,
                    tags: d.tags,
                    kind: Some(d.kind),
                    space: Some(Space::Id(d.space_id)),
                },
            )
            .await?;
            Ok(made.id)
        }
        Target::File(_) => Err(Error::validation("A file is copied where Files says.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// Four colors: red, green / blue, white.
    fn four(w: u32, h: u32) -> DynamicImage {
        DynamicImage::ImageRgba8(RgbaImage::from_fn(w, h, |x, y| {
            Rgba(match (x < w / 2, y < h / 2) {
                (true, true) => [255, 0, 0, 255],
                (false, true) => [0, 255, 0, 255],
                (true, false) => [0, 0, 255, 255],
                (false, false) => [255, 255, 255, 255],
            })
        }))
    }
    fn at(img: &DynamicImage, x: f32, y: f32) -> [u8; 3] {
        let p = img.get_pixel(
            (x * img.width() as f32) as u32,
            (y * img.height() as f32) as u32,
        );
        [p.0[0], p.0[1], p.0[2]]
    }

    #[test]
    fn turned_then_mirrored_then_cropped() {
        let e = ImageEdit {
            turns: 1,
            ..Default::default()
        };
        let out = e.apply(four(80, 40));
        assert_eq!((out.width(), out.height()), (40, 80));
        // Clockwise: the bottom left corner is at the top left.
        assert_eq!(at(&out, 0.25, 0.25), [0, 0, 255]);
        let e = ImageEdit {
            turns: 1,
            flip: true,
            crop: Some(Crop {
                x: 0.0,
                y: 0.0,
                width: 0.5,
                height: 0.5,
            }),
            ..Default::default()
        };
        let out = e.apply(four(80, 40));
        assert_eq!((out.width(), out.height()), (20, 40));
        assert_eq!(at(&out, 0.5, 0.5), [255, 0, 0]);
    }

    #[test]
    fn straightened_without_empty_corners() {
        let white = DynamicImage::ImageRgba8(RgbaImage::from_pixel(300, 200, Rgba([255; 4])));
        for angle in [-45.0, -7.5, 3.0, 45.0] {
            let e = ImageEdit {
                angle,
                ..Default::default()
            };
            let out = e.apply(white.clone());
            assert!(out.width() < 300 && out.height() < 200);
            let ratio = out.width() as f32 / out.height() as f32;
            assert!((ratio - 1.5).abs() < 0.03, "{angle}: {ratio}");
            assert!(out.pixels().all(|(_, _, p)| p.0 == [255; 4]), "{angle}");
        }
        // Clockwise: what is on the left of the middle goes up.
        let e = ImageEdit {
            angle: 45.0,
            ..Default::default()
        };
        assert_eq!(at(&e.apply(four(200, 200)), 0.5, 0.1), [255, 0, 0]);
    }

    #[test]
    fn light_follows_the_filters_of_the_preview() {
        let grey = DynamicImage::ImageRgba8(RgbaImage::from_pixel(4, 4, Rgba([100, 60, 20, 255])));
        let light = |brightness, contrast, saturation| {
            let e = ImageEdit {
                brightness,
                contrast,
                saturation,
                ..Default::default()
            };
            at(&e.apply(grey.clone()), 0.0, 0.0)
        };
        assert_eq!(light(100, 0, 0), [150, 90, 30]);
        assert_eq!(light(-100, 0, 0), [50, 30, 10]);
        let [r, g, b] = light(0, 0, -100);
        assert!(r == g && g == b);
        assert!(light(0, 100, 0)[2] < 20);
    }

    #[test]
    fn formats_and_wrong_edits() {
        let mut png = Vec::new();
        DynamicImage::ImageRgba8(RgbaImage::from_pixel(8, 8, Rgba([9, 9, 9, 100])))
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let out = edit(&png, "image/png", &ImageEdit::default()).unwrap();
        assert_eq!(out.mime, "image/png");
        // What is see-through stays so.
        let back = image::load_from_memory(&out.bytes).unwrap();
        assert_eq!(back.get_pixel(0, 0).0[3], 100);
        assert_eq!(
            renamed(
                "a.heic",
                "image/heic",
                &Edited {
                    bytes: vec![],
                    mime: "image/jpeg",
                    ext: "jpg",
                }
            ),
            "a.jpg"
        );
        for bad in [
            ImageEdit {
                turns: 4,
                ..Default::default()
            },
            ImageEdit {
                angle: f32::NAN,
                ..Default::default()
            },
            ImageEdit {
                brightness: 101,
                ..Default::default()
            },
            ImageEdit {
                crop: Some(Crop {
                    x: 0.6,
                    y: 0.0,
                    width: 0.6,
                    height: 1.0,
                }),
                ..Default::default()
            },
        ] {
            assert!(bad.validate().is_err(), "{bad:?}");
        }
    }
}
