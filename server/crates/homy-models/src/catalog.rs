//! The curated list of models an installation can download.

use crate::{ModelError, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use utoipa::ToSchema;

/// What a local model can be used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = ModelCapability)]
pub enum Capability {
    /// Find faces and recognise the same person.
    Faces,
    /// Search photos by description (image and text embeddings).
    ImageSearch,
    /// Tag things and animals in photos.
    Tags,
    /// Tell documents and receipts apart from photos.
    Documents,
    /// Read the text in scans and photos of documents.
    Ocr,
    /// Search documents by meaning (text embeddings).
    Embeddings,
    /// Write down what is said (speech to text).
    Voice,
    /// Understand and write text, look at pictures and use tools: the assistant, reading documents,
    /// sorting transactions, describing photos.
    Language,
}

/// How a language model runs.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct LlmSpec {
    /// Memory it takes while it works, in bytes: weights, pictures and `context`.
    pub memory: u64,
    /// Bytes of weights read for each word written: what its speed depends on. Less than the file
    /// for mixture-of-experts models.
    pub active: u64,
    /// Tokens it can keep in mind at once.
    pub context: u32,
    /// Its place among the language models by how well it did Homy's tasks: higher is better.
    pub quality: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ModelFile {
    /// File name in the model's folder.
    pub name: String,
    /// `https://`, `http://` or `file://` source.
    pub url: String,
    /// Lowercase hex SHA-256 of the file.
    pub sha256: String,
    pub size: u64,
    /// Input shape for the self-test (dynamic dimensions otherwise become 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_shape: Option<Vec<i64>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ModelSpec {
    pub id: String,
    pub name: String,
    pub description: String,
    pub capabilities: Vec<Capability>,
    /// What households use it for until they choose otherwise: the server downloads it by itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub default_for: Vec<Capability>,
    pub license: String,
    pub license_url: String,
    /// The license allows commercial use.
    pub commercial_use: bool,
    /// Where the model comes from.
    pub source: String,
    /// The share a tag needs to be kept (a small model is less sure of its weak guesses).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag_min: Option<f32>,
    /// The least similarity between a search and a photo or text it finds: each model has its own scale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search_min: Option<f64>,
    /// What a text model wants before a search.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub query_prefix: String,
    /// What a text model wants before a text to find.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub passage_prefix: String,
    /// Language models only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub llm: Option<LlmSpec>,
    pub files: Vec<ModelFile>,
}

impl ModelSpec {
    /// Total download size.
    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    pub fn file(&self, name: &str) -> Option<&ModelFile> {
        self.files.iter().find(|f| f.name == name)
    }

    /// What names the vectors a text model makes. The number goes up when `embed` makes them another
    /// way, so stored ones are made again.
    pub fn vectors(&self) -> String {
        format!("local:{}:1", self.id)
    }

    pub fn can(&self, c: Capability) -> bool {
        self.capabilities.contains(&c)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalog {
    pub models: Vec<ModelSpec>,
    /// The program that runs language models (llama.cpp), as an archive per platform (see
    /// [`crate::llm::platform`]). A catalog without it uses the built-in one.
    #[serde(default)]
    pub runner: BTreeMap<String, ModelFile>,
}

fn safe_name(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('.')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

impl Catalog {
    /// The catalog that ships with Homy.
    pub fn builtin() -> Self {
        let c: Catalog = serde_json::from_str(include_str!("catalog.json"))
            .expect("the built-in model catalog is valid JSON");
        c.validate().expect("the built-in model catalog is valid");
        c
    }

    /// A catalog from a JSON file (`HOMY_MODEL_CATALOG`), for air-gapped installs and tests. File
    /// sources without a scheme are relative to the catalog's folder.
    pub fn from_file(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)?;
        let mut c: Catalog =
            serde_json::from_str(&text).map_err(|e| ModelError::Catalog(e.to_string()))?;
        let base = path
            .parent()
            .unwrap_or(Path::new("."))
            .canonicalize()
            .map_err(|e| ModelError::Catalog(format!("{}: {e}", path.display())))?;
        for f in c
            .models
            .iter_mut()
            .flat_map(|m| &mut m.files)
            .chain(c.runner.values_mut())
        {
            if !f.url.contains("://") {
                f.url = format!("file://{}", base.join(&f.url).display());
            }
        }
        if c.runner.is_empty() {
            c.runner = Self::builtin().runner;
        }
        c.validate()?;
        Ok(c)
    }

    pub fn get(&self, id: &str) -> Option<&ModelSpec> {
        self.models.iter().find(|m| m.id == id)
    }

    /// The model households use for `c` until they choose another.
    pub fn default_for(&self, c: Capability) -> Option<&ModelSpec> {
        self.models.iter().find(|m| m.default_for.contains(&c))
    }

    fn validate(&self) -> Result<()> {
        let mut ids = std::collections::HashSet::new();
        for m in &self.models {
            let bad = |why: &str| Err(ModelError::Catalog(format!("{}: {why}", m.id)));
            if !safe_name(&m.id) || m.id.contains('.') {
                return bad("the id may only use letters, digits, - and _");
            }
            if !ids.insert(&m.id) {
                return bad("the id is used twice");
            }
            if m.files.is_empty() || m.capabilities.is_empty() {
                return bad("a model needs files and capabilities");
            }
            if m.default_for.iter().any(|c| !m.can(*c)) {
                return bad("it can't be the default for what it can't do");
            }
            if m.can(Capability::Language)
                && (m.llm.is_none() || m.file(crate::llm::WEIGHTS).is_none())
            {
                return bad("a language model needs `llm` and a file model.gguf");
            }
            for f in &m.files {
                f.validate().or_else(bad)?;
            }
        }
        for (platform, f) in &self.runner {
            f.validate()
                .map_err(|why| ModelError::Catalog(format!("runner {platform}: {why}")))?;
        }
        Ok(())
    }
}

impl ModelFile {
    fn validate(&self) -> std::result::Result<(), &'static str> {
        if !safe_name(&self.name) {
            return Err("a file name may only use letters, digits, ., - and _");
        }
        if self.sha256.len() != 64 || !self.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("a file needs its SHA-256");
        }
        if !["https://", "http://", "file://"]
            .iter()
            .any(|s| self.url.starts_with(s))
        {
            return Err("a file needs an http(s) or file URL");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_catalog_is_valid() {
        let c = Catalog::builtin();
        let clip = c.get("clip-vit-b-32").unwrap();
        assert!(clip.can(Capability::ImageSearch));
        assert!(clip.size() > 500_000_000);
        assert!(c.models.iter().any(|m| m.can(Capability::Faces)));
        // What runs out of the box stays a small download, half of it to understand speech.
        let defaults: Vec<_> = c
            .models
            .iter()
            .filter(|m| !m.default_for.is_empty())
            .collect();
        assert!(defaults.iter().map(|m| m.size()).sum::<u64>() < 550_000_000);
        for cap in [
            Capability::ImageSearch,
            Capability::Tags,
            Capability::Documents,
            Capability::Faces,
            Capability::Ocr,
            Capability::Embeddings,
            Capability::Voice,
        ] {
            assert!(c.default_for(cap).is_some(), "{cap:?}");
        }
        let ocr = c.get("paddleocr-latin").unwrap();
        assert!(ocr.can(Capability::Ocr) && ocr.file("dict.txt").is_some());
    }

    #[test]
    fn rejects_unsafe_names_and_missing_checksums() {
        let file = |name: &str, sha: &str| ModelFile {
            name: name.into(),
            url: "https://example.com/m.onnx".into(),
            sha256: sha.into(),
            size: 1,
            test_shape: None,
        };
        let spec = |id: &str, f: ModelFile| ModelSpec {
            id: id.into(),
            name: "M".into(),
            description: String::new(),
            capabilities: vec![Capability::Tags],
            default_for: vec![],
            tag_min: None,
            search_min: None,
            query_prefix: String::new(),
            passage_prefix: String::new(),
            llm: None,
            license: "MIT".into(),
            license_url: String::new(),
            commercial_use: true,
            source: String::new(),
            files: vec![f],
        };
        let ok = "a".repeat(64);
        assert!(
            Catalog {
                models: vec![spec("m", file("m.onnx", &ok))],
                runner: BTreeMap::new(),
            }
            .validate()
            .is_ok()
        );
        for c in [
            spec("../m", file("m.onnx", &ok)),
            spec("m", file("../m.onnx", &ok)),
            spec("m", file("m.onnx", "abc")),
        ] {
            assert!(
                Catalog {
                    models: vec![c],
                    runner: BTreeMap::new()
                }
                .validate()
                .is_err()
            );
        }
        let mut c = spec("m", file("m.onnx", &ok));
        c.default_for = vec![Capability::Faces];
        assert!(
            Catalog {
                models: vec![c],
                runner: BTreeMap::new()
            }
            .validate()
            .is_err()
        );
    }
}
