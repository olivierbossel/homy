//! Videos (and the motion of Live Photos), read with ffmpeg's `ffprobe` and `ffmpeg`, run as
//! subprocesses like the HEIC converter. Without them, videos are still stored and played when
//! the browser can, but get no poster or browser-friendly copy.
//!
//! Every function here blocks: call them from `spawn_blocking`.

use chrono::{DateTime, Utc};
use serde_json::Value;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;

/// Video media types Photos takes.
pub const TYPES: &[&str] = &[
    "video/mp4",
    "video/quicktime",
    "video/x-m4v",
    "video/webm",
    "video/3gpp",
];

/// Codecs every current browser plays in an MP4 or WebM.
const PLAYABLE_CODECS: &[&str] = &["h264", "vp8", "vp9", "av1"];
/// Longest side of the browser-friendly copy.
const MAX_SIDE: u32 = 1920;

pub fn is_video(mime: &str) -> bool {
    TYPES.contains(&mime)
}

/// Whether ffmpeg and ffprobe can be run (checked once).
pub fn available() -> bool {
    static OK: OnceLock<bool> = OnceLock::new();
    *OK.get_or_init(|| {
        ["ffmpeg", "ffprobe"].iter().all(|tool| {
            Command::new(tool)
                .arg("-version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        })
    })
}

/// A file in the temp directory, removed when dropped.
pub struct Temp(pub PathBuf);

impl Temp {
    pub fn new(ext: &str) -> Self {
        Self(std::env::temp_dir().join(format!("homy-{}.{ext}", crate::new_id())))
    }

    /// The bytes written to a new temp file.
    pub fn with(bytes: &[u8], ext: &str) -> Result<Self, String> {
        let t = Self::new(ext);
        std::fs::write(&t.0, bytes).map_err(|e| e.to_string())?;
        Ok(t)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// What ffprobe tells about a video.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Probe {
    pub duration_ms: Option<i32>,
    /// As shown: rotation applied.
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub codec: String,
    /// The container's format names, such as `mov,mp4,m4a,3gp,3g2,mj2`.
    pub container: String,
    pub taken_at: Option<DateTime<Utc>>,
    /// Where it was filmed (latitude, longitude), from the QuickTime location tag.
    pub location: Option<(f64, f64)>,
}

/// An ISO 6709 point such as `+46.2044+006.1432+375.000/`: latitude and longitude.
pub fn parse_iso6709(s: &str) -> Option<(f64, f64)> {
    let s = s.trim().trim_end_matches('/');
    let mut parts = Vec::new();
    let mut start = 0;
    for (i, c) in s.char_indices().skip(1) {
        if c == '+' || c == '-' {
            parts.push(&s[start..i]);
            start = i;
        }
    }
    parts.push(&s[start..]);
    let lat: f64 = parts.first()?.parse().ok()?;
    let lon: f64 = parts.get(1)?.parse().ok()?;
    ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)).then_some((lat, lon))
}

/// Run ffmpeg or ffprobe to its end and give what it prints; when the job it works for is
/// stopped, so is the program.
pub(crate) fn run(cmd: &mut Command) -> Result<Vec<u8>, String> {
    let failed = |e: std::io::Error| format!("can't run ffmpeg: {e}");
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    // Read as it prints, so that it never waits for room to.
    let out = drain(child.stdout.take());
    let err = drain(child.stderr.take());
    let mut wait = Duration::from_millis(2);
    let status = loop {
        if let Some(s) = child.try_wait().map_err(failed)? {
            break s;
        }
        if homy_jobs::killed() {
            let _ = child.kill();
            let _ = child.wait();
            return Err("stopped".into());
        }
        std::thread::sleep(wait);
        wait = (wait * 2).min(Duration::from_millis(100));
    };
    if !status.success() {
        let err = err.join().unwrap_or_default();
        let err = String::from_utf8_lossy(&err);
        return Err(err.lines().last().unwrap_or("ffmpeg failed").to_string());
    }
    Ok(out.join().unwrap_or_default())
}

fn drain(from: Option<impl Read + Send + 'static>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut all = Vec::new();
        if let Some(mut f) = from {
            let _ = f.read_to_end(&mut all);
        }
        all
    })
}

pub fn probe(path: &Path) -> Result<Probe, String> {
    let out = run(Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(path))?;
    let json: Value = serde_json::from_slice(&out).map_err(|e| e.to_string())?;
    Ok(read_probe(&json))
}

/// The probe of ffprobe's JSON.
pub fn read_probe(json: &Value) -> Probe {
    let video = json["streams"]
        .as_array()
        .and_then(|s| s.iter().find(|s| s["codec_type"] == "video"));
    let format = &json["format"];
    let duration = format["duration"]
        .as_str()
        .or_else(|| video.and_then(|v| v["duration"].as_str()))
        .and_then(|d| d.parse::<f64>().ok())
        .map(|d| (d * 1000.0).round() as i32);
    let (mut width, mut height) = match video {
        Some(v) => (
            v["width"].as_u64().map(|w| w as u32),
            v["height"].as_u64().map(|h| h as u32),
        ),
        None => (None, None),
    };
    let rotation = video
        .and_then(|v| {
            v["side_data_list"]
                .as_array()
                .and_then(|l| l.iter().find_map(|d| d["rotation"].as_f64()))
                .or_else(|| v["tags"]["rotate"].as_str().and_then(|r| r.parse().ok()))
        })
        .unwrap_or(0.0);
    if (rotation.abs() as i64) % 180 == 90 {
        std::mem::swap(&mut width, &mut height);
    }
    let tags = &format["tags"];
    let taken_at = [
        tags["com.apple.quicktime.creationdate"].as_str(),
        tags["creation_time"].as_str(),
        video.and_then(|v| v["tags"]["creation_time"].as_str()),
    ]
    .into_iter()
    .flatten()
    .find_map(|t| DateTime::parse_from_rfc3339(t).ok())
    .map(|t| t.with_timezone(&Utc))
    // Cameras without a clock write 1904 or 1970.
    .filter(|t| t.timestamp() > 86_400 * 365);
    Probe {
        duration_ms: duration,
        width,
        height,
        codec: video
            .and_then(|v| v["codec_name"].as_str())
            .unwrap_or("")
            .to_string(),
        container: format["format_name"].as_str().unwrap_or("").to_string(),
        taken_at,
        location: [
            tags["com.apple.quicktime.location.ISO6709"].as_str(),
            tags["location"].as_str(),
        ]
        .into_iter()
        .flatten()
        .find_map(parse_iso6709),
    }
}

/// A JPEG of a frame near the start, upright.
pub fn poster(path: &Path, probe: &Probe) -> Result<Vec<u8>, String> {
    let out = Temp::new("jpg");
    // Half a second in skips black first frames; very short clips use the first.
    let at = if probe.duration_ms.unwrap_or(0) > 1500 {
        "0.5"
    } else {
        "0"
    };
    run(Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-ss", at, "-i"])
        .arg(path)
        .args(["-frames:v", "1", "-q:v", "3", "-f", "image2"])
        .arg(&out.0))?;
    std::fs::read(&out.0).map_err(|e| e.to_string())
}

/// How a browser can play the video.
#[derive(Debug, PartialEq, Eq)]
pub enum Playback {
    /// The file as it is.
    AsIs,
    /// Its streams copied into an MP4 (a QuickTime file with H.264).
    Remux,
    /// Re-encoded to H.264 (HEVC and other codecs).
    Transcode,
}

/// How a browser plays a video with this probe and file extension (ffprobe names MP4 and
/// QuickTime files alike, so the extension tells them apart).
pub fn playback(probe: &Probe, ext: &str) -> Playback {
    let plays_as_is = matches!(ext, "mp4" | "m4v" | "webm");
    match PLAYABLE_CODECS.contains(&probe.codec.as_str()) {
        true if plays_as_is => Playback::AsIs,
        true => Playback::Remux,
        false => Playback::Transcode,
    }
}

/// An MP4 the browser plays, or `None` when the original plays as is. With `convert` off, a video
/// whose codec browsers can't play gets no copy (re-encoding it is the slow part).
pub fn playable(path: &Path, probe: &Probe, convert: bool) -> Result<Option<Vec<u8>>, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let how = playback(probe, &ext);
    if how == Playback::AsIs || (how == Playback::Transcode && !convert) {
        return Ok(None);
    }
    let out = Temp::new("mp4");
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-v", "error", "-y", "-i"])
        .arg(path)
        .args(["-map", "0:v:0", "-map", "0:a:0?"]);
    if how == Playback::Remux {
        cmd.args(["-c", "copy"]);
    } else {
        let scale = format!(
            "scale='if(gt(iw,ih),min({MAX_SIDE},iw),-2)':'if(gt(iw,ih),-2,min({MAX_SIDE},ih))'"
        );
        cmd.args(["-vf", &scale])
            .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "23"])
            .args(["-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "128k"]);
    }
    cmd.args(["-movflags", "+faststart", "-f", "mp4"])
        .arg(&out.0);
    run(&mut cmd)?;
    std::fs::read(&out.0).map(Some).map_err(|e| e.to_string())
}

/// What processing a video gives.
#[derive(Debug)]
pub struct Processed {
    pub probe: Probe,
    pub poster: Vec<u8>,
    pub playable: Option<Vec<u8>>,
}

/// Probe a video, make its poster and, when needed, a copy the browser plays.
pub fn process(bytes: &[u8], ext: &str, convert: bool) -> Result<Processed, String> {
    let input = Temp::with(bytes, ext)?;
    let probe = probe(&input.0)?;
    if probe.codec.is_empty() {
        return Err("no video stream".into());
    }
    let poster = poster(&input.0, &probe)?;
    let playable = playable(&input.0, &probe, convert)?;
    Ok(Processed {
        probe,
        poster,
        playable,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_an_iphone_probe() {
        let p = read_probe(&json!({
            "streams": [
                {"codec_type": "audio", "codec_name": "aac"},
                {"codec_type": "video", "codec_name": "hevc", "width": 1920, "height": 1080,
                 "side_data_list": [{"rotation": -90}]}
            ],
            "format": {"format_name": "mov,mp4,m4a,3gp,3g2,mj2", "duration": "3.016",
                "tags": {"creation_time": "2026-05-12T08:00:00.000000Z",
                         "com.apple.quicktime.creationdate": "2026-05-12T10:00:00+0200",
                         "com.apple.quicktime.location.ISO6709": "+38.7223-009.1393+012.000/"}}
        }));
        assert_eq!(p.duration_ms, Some(3016));
        assert_eq!(p.location, Some((38.7223, -9.1393)));
        assert_eq!((p.width, p.height), (Some(1080), Some(1920)));
        assert_eq!(p.codec, "hevc");
        assert_eq!(
            p.taken_at.unwrap().to_rfc3339(),
            "2026-05-12T08:00:00+00:00"
        );
        assert_eq!(playback(&p, "mov"), Playback::Transcode);
    }

    #[test]
    fn playback_by_codec_and_container() {
        let p = |codec: &str, container: &str| Probe {
            codec: codec.into(),
            container: container.into(),
            ..Default::default()
        };
        let mov = "mov,mp4,m4a,3gp,3g2,mj2";
        assert_eq!(playback(&p("h264", mov), "mov"), Playback::Remux);
        assert_eq!(playback(&p("h264", mov), "mp4"), Playback::AsIs);
        assert_eq!(playback(&p("vp9", "matroska,webm"), "webm"), Playback::AsIs);
        assert_eq!(playback(&p("hevc", mov), "mp4"), Playback::Transcode);
        let epoch = read_probe(&json!({
            "streams": [{"codec_type": "video", "codec_name": "h264"}],
            "format": {"tags": {"creation_time": "1970-01-01T00:00:00Z"}}
        }));
        assert_eq!(epoch.taken_at, None);
        assert_eq!(epoch.location, None);
    }

    #[test]
    fn iso6709_points() {
        assert_eq!(parse_iso6709("+46.2044+006.1432/"), Some((46.2044, 6.1432)));
        assert_eq!(
            parse_iso6709("-33.8688+151.2093+010.5/"),
            Some((-33.8688, 151.2093))
        );
        assert_eq!(parse_iso6709("+95.0+006.1/"), None);
        assert_eq!(parse_iso6709("nowhere"), None);
    }

    /// A 2-second HEVC clip made with ffmpeg; skipped where ffmpeg isn't installed.
    #[test]
    fn processes_a_real_video() {
        if !available() {
            assert!(std::env::var_os("CI").is_none(), "CI needs ffmpeg");
            return eprintln!("skipped: no ffmpeg");
        }
        let clip = Temp::new("mov");
        let made = Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
            .arg("testsrc=size=320x240:rate=10:duration=2")
            .args(["-c:v", "libx265", "-tag:v", "hvc1"])
            .arg(&clip.0)
            .status();
        if !made.is_ok_and(|s| s.success()) {
            return eprintln!("skipped: no libx265");
        }
        let bytes = std::fs::read(&clip.0).unwrap();
        let p = process(&bytes, "mov", true).unwrap();
        assert_eq!((p.probe.width, p.probe.height), (Some(320), Some(240)));
        assert_eq!(p.probe.duration_ms, Some(2000));
        assert!(image::load_from_memory(&p.poster).is_ok());
        let mp4 = p.playable.expect("HEVC is transcoded");
        let again = Temp::with(&mp4, "mp4").unwrap();
        assert_eq!(probe(&again.0).unwrap().codec, "h264");
        // With conversion off, the HEVC original is all there is.
        assert!(process(&bytes, "mov", false).unwrap().playable.is_none());
    }

    #[test]
    fn a_program_prints_more_than_a_pipe_holds() {
        let out = run(Command::new("sh").args(["-c", "head -c 300000 /dev/zero; echo x >&2"]));
        assert_eq!(out.unwrap().len(), 300_000);
        let err = run(Command::new("sh").args(["-c", "echo first >&2; echo last >&2; exit 3"]));
        assert_eq!(err.unwrap_err(), "last");
    }
}
