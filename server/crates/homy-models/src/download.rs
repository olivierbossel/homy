//! Checked downloads: each file streams into `<name>.part`, its SHA-256 and size are checked, then
//! it is renamed into place. Files already there at their full size are kept.

use crate::{ModelError, ModelFile, ModelSpec, Result, Store};
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Download every missing file of `spec`. `progress` gets the bytes done so far, out of
/// `spec.size()`.
pub async fn download(
    client: &reqwest::Client,
    store: &Store,
    spec: &ModelSpec,
    mut progress: impl FnMut(u64) + Send,
) -> Result<()> {
    tokio::fs::create_dir_all(store.dir(&spec.id)).await?;
    let mut done = 0u64;
    progress(0);
    for f in &spec.files {
        let dest = store.path(&spec.id, &f.name);
        if tokio::fs::metadata(&dest)
            .await
            .is_ok_and(|m| m.len() == f.size)
        {
            done += f.size;
            progress(done);
            continue;
        }
        let part = dest.with_extension("part");
        let result = fetch(client, f, &part, |n| progress(done + n)).await;
        if let Err(e) = result {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(e);
        }
        tokio::fs::rename(&part, &dest).await?;
        done += f.size;
        progress(done);
    }
    Ok(())
}

struct Sink<'a> {
    out: tokio::fs::File,
    hasher: Sha256,
    written: u64,
    file: &'a ModelFile,
}

impl Sink<'_> {
    async fn write(&mut self, chunk: &[u8]) -> Result<()> {
        self.written += chunk.len() as u64;
        if self.written > self.file.size {
            return Err(ModelError::Download(format!(
                "{} is larger than expected",
                self.file.name
            )));
        }
        self.hasher.update(chunk);
        self.out.write_all(chunk).await?;
        Ok(())
    }
}

async fn fetch(
    client: &reqwest::Client,
    f: &ModelFile,
    part: &std::path::Path,
    mut progress: impl FnMut(u64),
) -> Result<()> {
    let mut sink = Sink {
        out: tokio::fs::File::create(part).await?,
        hasher: Sha256::new(),
        written: 0,
        file: f,
    };
    let failed = |e: &dyn std::fmt::Display| ModelError::Download(format!("{}: {e}", f.name));
    if let Some(path) = f.url.strip_prefix("file://") {
        let mut src = tokio::fs::File::open(path).await.map_err(|e| failed(&e))?;
        let mut buf = vec![0u8; 1 << 20];
        loop {
            let n = src.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            sink.write(&buf[..n]).await?;
            progress(sink.written);
        }
    } else {
        let resp = client
            .get(&f.url)
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|e| failed(&e))?;
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            sink.write(&chunk.map_err(|e| failed(&e))?).await?;
            progress(sink.written);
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
    if hex::encode(sink.hasher.finalize()) != f.sha256.to_ascii_lowercase() {
        return Err(ModelError::Checksum(f.name.clone()));
    }
    Ok(())
}
