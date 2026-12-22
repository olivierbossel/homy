//! HEIC/HEIF (iPhone photos): browsers other than Safari can't show them and the `image` crate
//! can't decode them, so they are turned into JPEG with a system tool: libheif's `heif-convert`
//! (installed in the Docker image) or, on macOS, `sips`. The result is upright: both tools apply
//! the HEIF rotation, so the EXIF orientation must not be applied again.

use std::path::{Path, PathBuf};
use std::process::Command;

/// HEIC/HEIF media types.
pub const TYPES: &[&str] = &["image/heic", "image/heif"];

pub fn is_heif(mime: &str) -> bool {
    TYPES.contains(&mime)
}

/// A file in the temp directory, removed when dropped.
struct Temp(PathBuf);

impl Temp {
    fn new(ext: &str) -> Self {
        Self(std::env::temp_dir().join(format!("homy-{}.{ext}", crate::new_id())))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn run(cmd: &mut Command, out: &Path) -> bool {
    cmd.stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
        && out.metadata().is_ok_and(|m| m.len() > 0)
}

/// Convert a HEIC/HEIF image to a full-size JPEG. Blocking: call it from `spawn_blocking`.
pub fn to_jpeg(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let input = Temp::new("heic");
    std::fs::write(&input.0, bytes).map_err(|e| e.to_string())?;
    let output = Temp::new("jpg");
    let converted = run(
        Command::new("heif-convert")
            .args(["-q", "90"])
            .arg(&input.0)
            .arg(&output.0),
        &output.0,
    ) || (cfg!(target_os = "macos")
        && run(
            Command::new("sips")
                .args(["-s", "format", "jpeg", "-s", "formatOptions", "90"])
                .arg(&input.0)
                .arg("--out")
                .arg(&output.0),
            &output.0,
        ));
    if !converted {
        return Err(
            "can't read HEIC: install libheif's heif-convert (Debian: libheif-examples)".into(),
        );
    }
    std::fs::read(&output.0).map_err(|e| e.to_string())
}

/// A 96×64 HEIC made with `sips`, for tests.
#[cfg(test)]
pub(crate) const SAMPLE: &[u8] = include_bytes!("../fixtures/sample.heic");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_heic_to_jpeg() {
        let jpeg = match to_jpeg(SAMPLE) {
            Ok(j) => j,
            // No converter on this machine: nothing to test.
            Err(e) if std::env::var_os("CI").is_none() => return eprintln!("skipped: {e}"),
            Err(e) => panic!("{e}"),
        };
        let img = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((img.width(), img.height()), (96, 64));
    }
}
