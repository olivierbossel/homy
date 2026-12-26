//! Checked downloads: each file streams into `<name>.part`, its SHA-256 and size are checked, then
//! it is renamed into place. Files already there at their full size are kept, and a download that
//! stopped half-way goes on from where it was.

use crate::{ModelError, ModelFile, ModelSpec, Result, Store};
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

/// How often a broken connection is taken up again before the download fails.
const ATTEMPTS: u32 = 5;
/// Without a byte for this long, a connection counts as broken.
const STALLED: Duration = Duration::from_secs(60);

fn part(dest: &Path) -> PathBuf {
    let mut name = dest.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    dest.with_file_name(name)
}

async fn len(path: &Path) -> Option<u64> {
    tokio::fs::metadata(path).await.ok().map(|m| m.len())
}

/// What is still to download of `spec`, in bytes.
pub async fn missing_bytes(store: &Store, spec: &ModelSpec) -> u64 {
    let mut missing = 0;
    for f in &spec.files {
        let dest = store.path(&spec.id, &f.name);
        if len(&dest).await != Some(f.size) {
            missing += f.size - len(&part(&dest)).await.unwrap_or(0).min(f.size);
        }
    }
    missing
}

/// Download every missing file of `spec`. `progress` gets the bytes done so far, out of
/// `spec.size()`. When the future is dropped or fails, what is there stays, to go on from.
pub async fn download(
    client: &reqwest::Client,
    store: &Store,
    spec: &ModelSpec,
    mut progress: impl FnMut(u64) + Send,
) -> Result<()> {
    let mut done = 0u64;
    progress(0);
    for f in &spec.files {
        let dest = store.path(&spec.id, &f.name);
        download_file(client, f, &dest, |n| progress(done + n)).await?;
        done += f.size;
        progress(done);
    }
    Ok(())
}

/// Download one file to `dest`, unless it is already there at its full size.
pub(crate) async fn download_file(
    client: &reqwest::Client,
    f: &ModelFile,
    dest: &Path,
    mut progress: impl FnMut(u64) + Send,
) -> Result<()> {
    if len(dest).await == Some(f.size) {
        return Ok(());
    }
    if let Some(dir) = dest.parent() {
        tokio::fs::create_dir_all(dir).await?;
    }
    let part = part(dest);
    // A partial file that turns out wrong at the end is started over once.
    let resumed = len(&part).await.is_some_and(|n| n > 0);
    match fetch(client, f, &part, &mut progress).await {
        Err(ModelError::Checksum(_)) if resumed => fetch(client, f, &part, &mut progress).await?,
        r => r?,
    }
    tokio::fs::rename(&part, dest).await?;
    Ok(())
}

struct Sink<'a> {
    out: tokio::fs::File,
    hasher: Sha256,
    written: u64,
    file: &'a ModelFile,
}

impl<'a> Sink<'a> {
    /// Opens `part` and hashes what it already holds.
    async fn open(part: &Path, file: &'a ModelFile) -> Result<Self> {
        let out = tokio::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(part)
            .await?;
        if out.metadata().await?.len() > file.size {
            out.set_len(0).await?;
        }
        let mut s = Self {
            out,
            hasher: Sha256::new(),
            written: 0,
            file,
        };
        let mut buf = vec![0u8; 1 << 20];
        loop {
            let n = s.out.read(&mut buf).await?;
            if n == 0 {
                return Ok(s);
            }
            s.hasher.update(&buf[..n]);
            s.written += n as u64;
        }
    }

    async fn restart(&mut self) -> Result<()> {
        self.out.set_len(0).await?;
        self.out.rewind().await?;
        self.hasher = Sha256::new();
        self.written = 0;
        Ok(())
    }

    async fn write(&mut self, chunk: &[u8]) -> Result<()> {
        if self.written + chunk.len() as u64 > self.file.size {
            // Nothing to go on from: this is another file.
            self.restart().await?;
            return Err(ModelError::Download(format!(
                "{} is larger than expected",
                self.file.name
            )));
        }
        self.written += chunk.len() as u64;
        self.hasher.update(chunk);
        self.out.write_all(chunk).await?;
        Ok(())
    }
}

/// Why a try stopped: for good, or worth another one from where it was.
enum Stop {
    Final(ModelError),
    Retry(ModelError),
}

impl From<ModelError> for Stop {
    fn from(e: ModelError) -> Self {
        Self::Final(e)
    }
}

impl From<std::io::Error> for Stop {
    fn from(e: std::io::Error) -> Self {
        Self::Final(e.into())
    }
}

async fn fetch(
    client: &reqwest::Client,
    f: &ModelFile,
    part: &Path,
    progress: &mut (impl FnMut(u64) + Send),
) -> Result<()> {
    let mut sink = Sink::open(part, f).await?;
    progress(sink.written);
    let mut attempt = 1;
    while sink.written < f.size {
        let before = sink.written;
        let result = match f.url.strip_prefix("file://") {
            Some(path) => copy(path, &mut sink, progress).await,
            None => get(client, &mut sink, progress).await,
        };
        // Kept, so that a stop at any point goes on from here.
        sink.out.flush().await?;
        match result {
            Ok(()) => break,
            Err(Stop::Final(e)) => return Err(e),
            Err(Stop::Retry(e)) => {
                if sink.written > before {
                    attempt = 1;
                } else if attempt == ATTEMPTS {
                    return Err(e);
                }
                tracing::debug!(file = %f.name, attempt, "download interrupted: {e}");
                tokio::time::sleep(Duration::from_secs(1 << attempt)).await;
                attempt += 1;
            }
        }
    }
    sink.out.flush().await?;
    sink.out.sync_all().await?;
    if sink.written != f.size {
        return Err(ModelError::Download(format!(
            "{} is {} bytes, expected {}",
            f.name, sink.written, f.size
        )));
    }
    if hex::encode(std::mem::take(&mut sink.hasher).finalize()) != f.sha256.to_ascii_lowercase() {
        drop(sink);
        let _ = tokio::fs::remove_file(part).await;
        return Err(ModelError::Checksum(f.name.clone()));
    }
    Ok(())
}

fn failed(f: &ModelFile, e: impl std::fmt::Display) -> ModelError {
    ModelError::Download(format!("{}: {e}", f.name))
}

async fn copy(
    path: &str,
    sink: &mut Sink<'_>,
    progress: &mut (impl FnMut(u64) + Send),
) -> std::result::Result<(), Stop> {
    let mut src = tokio::fs::File::open(path)
        .await
        .map_err(|e| failed(sink.file, e))?;
    src.seek(std::io::SeekFrom::Start(sink.written)).await?;
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = src.read(&mut buf).await?;
        if n == 0 {
            return Ok(());
        }
        sink.write(&buf[..n]).await?;
        progress(sink.written);
    }
}

async fn get(
    client: &reqwest::Client,
    sink: &mut Sink<'_>,
    progress: &mut (impl FnMut(u64) + Send),
) -> std::result::Result<(), Stop> {
    let f = sink.file;
    let mut req = client.get(&f.url);
    if sink.written > 0 {
        req = req.header(reqwest::header::RANGE, format!("bytes={}-", sink.written));
    }
    let resp = tokio::time::timeout(STALLED, req.send())
        .await
        .map_err(|_| Stop::Retry(failed(f, "no answer")))?
        .map_err(|e| Stop::Retry(failed(f, e)))?;
    let status = resp.status();
    if status.is_server_error() || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Err(Stop::Retry(failed(f, status)));
    }
    if !status.is_success() {
        return Err(Stop::Final(failed(f, status)));
    }
    if sink.written > 0 && status != reqwest::StatusCode::PARTIAL_CONTENT {
        // This server only sends whole files.
        sink.restart().await?;
    }
    let mut stream = resp.bytes_stream();
    loop {
        match tokio::time::timeout(STALLED, stream.next()).await {
            Err(_) => return Err(Stop::Retry(failed(f, "the connection stalled"))),
            Ok(None) if sink.written < f.size => {
                return Err(Stop::Retry(failed(f, "the connection was cut")));
            }
            Ok(None) => return Ok(()),
            Ok(Some(Err(e))) => return Err(Stop::Retry(failed(f, e))),
            Ok(Some(Ok(chunk))) => {
                sink.write(&chunk).await?;
                progress(sink.written);
            }
        }
    }
}
