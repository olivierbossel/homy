//! Open models that run on the Homy server itself (ONNX Runtime): the catalog the installation
//! admin downloads from, the checked downloads into `HOMY_DATA_DIR/models`, and the runtime that
//! loads and runs them. Language models run in llama.cpp, a program this crate downloads, starts and
//! stops ([`Llm`]). Nothing here leaves the server: photos analysed with a local model are never
//! sent anywhere.

pub mod audio;
mod catalog;
pub mod clip;
mod download;
pub mod embed;
pub mod faces;
pub mod hardware;
pub mod llm;
pub mod ocr;
pub mod paper;
mod runtime;
mod speech;
pub mod vision;

pub use catalog::{
    Capability, Catalog, LlmSpec, ModelFile, ModelScore, ModelSpec, ModelTask, ModelTests,
};
pub use download::{download, missing_bytes};
pub use hardware::{Fit, Hardware};
pub use llm::Llm;
pub use runtime::{Data, Input, Output, Runtime};

use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("unknown model: {0}")]
    Unknown(String),
    #[error("invalid model catalog: {0}")]
    Catalog(String),
    #[error("download failed: {0}")]
    Download(String),
    #[error("{0} does not match its checksum")]
    Checksum(String),
    #[error("the model {0} is not downloaded")]
    NotInstalled(String),
    #[error("the download was cancelled")]
    Cancelled,
    #[error("language models can't run on this server: {0}")]
    Unsupported(String),
    #[error("the model failed to run: {0}")]
    Runtime(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, ModelError>;

/// Where downloaded models live: one folder per model, one file per catalog file.
#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn dir(&self, id: &str) -> PathBuf {
        self.root.join(id)
    }

    pub fn path(&self, id: &str, file: &str) -> PathBuf {
        self.dir(id).join(file)
    }

    /// Every file of the model is there, at its full size (checksums are checked on download).
    pub fn installed(&self, spec: &ModelSpec) -> bool {
        spec.files.iter().all(|f| {
            std::fs::metadata(self.path(&spec.id, &f.name)).is_ok_and(|m| m.len() == f.size)
        })
    }

    /// Bytes the model's folder takes, partial downloads included.
    pub fn disk_usage(&self, id: &str) -> u64 {
        std::fs::read_dir(self.dir(id))
            .map(|entries| {
                entries
                    .flatten()
                    .filter_map(|e| e.metadata().ok())
                    .filter(|m| m.is_file())
                    .map(|m| m.len())
                    .sum()
            })
            .unwrap_or(0)
    }

    /// Delete the model's folder (and any partial download).
    pub fn remove(&self, id: &str) -> Result<()> {
        match std::fs::remove_dir_all(self.dir(id)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}
