//! Loads downloaded models with ONNX Runtime and runs them in the blocking pool, a few at a time.

use crate::audio::RATE;
use crate::embed::{TOKENIZER, TextModel, TextRole};
use crate::{Capability, ModelError, ModelSpec, Result, Store};
use ort::{
    session::Session,
    value::{Tensor, TensorElementType, ValueType},
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;

/// Tensor data for one input.
#[derive(Debug, Clone)]
pub enum Data {
    F32(Vec<f32>),
    I64(Vec<i64>),
    I32(Vec<i32>),
}

#[derive(Debug, Clone)]
pub struct Input {
    pub shape: Vec<i64>,
    pub data: Data,
}

/// A float output.
#[derive(Debug, Clone)]
pub struct Output {
    pub name: String,
    pub shape: Vec<i64>,
    pub data: Vec<f32>,
}

type Shared = Arc<Mutex<Session>>;

pub struct Runtime {
    store: Store,
    sessions: Arc<Mutex<HashMap<PathBuf, Shared>>>,
    /// How many times models that don't stay loaded were used (see `unload_after`).
    uses: Arc<AtomicU64>,
    texts: Mutex<HashMap<PathBuf, Arc<TextModel>>>,
    permits: Semaphore,
    threads: usize,
}

fn env(store: &Store) -> Result<&'static ort::environment::Environment> {
    static ENV: OnceLock<std::result::Result<ort::environment::Environment, String>> =
        OnceLock::new();
    ENV.get_or_init(|| {
        init(store)?
            .with_name("homy")
            .build()
            .map_err(|e| e.to_string())
    })
    .as_ref()
    .map_err(|e| ModelError::Runtime(e.clone()))
}

#[cfg(not(feature = "bundled-onnx"))]
fn init(_: &Store) -> std::result::Result<ort::environment::EnvironmentBuilder, String> {
    Ok(ort::init())
}

/// Loads the ONNX Runtime library built into the binary, unpacked next to the models.
#[cfg(feature = "bundled-onnx")]
fn init(store: &Store) -> std::result::Result<ort::environment::EnvironmentBuilder, String> {
    const LIB: &[u8] = include_bytes!(env!(
        "HOMY_ONNXRUNTIME_LIB",
        "set HOMY_ONNXRUNTIME_LIB to the libonnxruntime.so to build with bundled-onnx"
    ));
    let path = unpack(LIB, &store.root().join(".onnxruntime"))
        .map_err(|e| format!("cannot unpack ONNX Runtime: {e}"))?;
    ort::init_from(&path).map_err(|e| format!("cannot load {}: {e}", path.display()))
}

/// Writes `lib` to `<dir>/<sha256>.so` unless it is already there, and drops older versions.
#[cfg(any(feature = "bundled-onnx", test))]
fn unpack(lib: &[u8], dir: &std::path::Path) -> std::io::Result<PathBuf> {
    use sha2::{Digest, Sha256};
    let path = dir.join(format!("{}.so", hex::encode(Sha256::digest(lib))));
    if std::fs::metadata(&path).is_ok_and(|m| m.len() == lib.len() as u64) {
        return Ok(path);
    }
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir)?;
    // Renamed once complete, so a start that stopped half-way leaves no broken library.
    let partial = path.with_extension("partial");
    std::fs::write(&partial, lib)?;
    std::fs::rename(&partial, &path)?;
    Ok(path)
}

fn rt(e: impl std::fmt::Display) -> ModelError {
    ModelError::Runtime(e.to_string())
}

impl Runtime {
    /// `parallel` models run at once, each with `threads` threads.
    pub fn new(store: Store, parallel: usize, threads: usize) -> Self {
        Self {
            store,
            sessions: Arc::default(),
            uses: Arc::default(),
            texts: Mutex::new(HashMap::new()),
            permits: Semaphore::new(parallel.max(1)),
            threads: threads.max(1),
        }
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    fn session(&self, spec: &ModelSpec, file: &str) -> Result<Shared> {
        if !self.store.installed(spec) {
            return Err(ModelError::NotInstalled(spec.id.clone()));
        }
        if spec.file(file).is_none() {
            return Err(ModelError::Unknown(format!("{}/{file}", spec.id)));
        }
        let path = self.store.path(&spec.id, file);
        if let Some(s) = self.sessions.lock().unwrap().get(&path) {
            return Ok(s.clone());
        }
        let session = Session::builder(env(&self.store)?)
            .map_err(rt)?
            .with_intra_threads(self.threads)
            .map_err(rt)?
            // ort picks the most efficient device by default: CoreML on a Mac, whose reduced
            // precision misreads OCR models. The CPU gives the same results everywhere.
            .with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU)
            .map_err(rt)?
            .commit_from_file(&path)
            .map_err(rt)?;
        let shared = Arc::new(Mutex::new(session));
        self.sessions.lock().unwrap().insert(path, shared.clone());
        Ok(shared)
    }

    /// A text model's tokenizer (`file`) and centers, kept once loaded.
    pub(crate) async fn text_model(&self, spec: &ModelSpec, file: &str) -> Result<Arc<TextModel>> {
        if !self.store.installed(spec) {
            return Err(ModelError::NotInstalled(spec.id.clone()));
        }
        if spec.file(file).is_none() {
            return Err(ModelError::Unknown(format!("{}/{file}", spec.id)));
        }
        let path = self.store.path(&spec.id, file);
        if let Some(t) = self.texts.lock().unwrap().get(&path) {
            return Ok(t.clone());
        }
        let from = path.clone();
        let loaded = tokio::task::spawn_blocking(move || TextModel::load(&from))
            .await
            .map_err(rt)??;
        let shared = Arc::new(loaded);
        self.texts.lock().unwrap().insert(path, shared.clone());
        Ok(shared)
    }

    /// Forget a model's loaded sessions (before deleting its files).
    pub fn unload(&self, id: &str) {
        let dir = self.store.dir(id);
        self.texts
            .lock()
            .unwrap()
            .retain(|p, _| !p.starts_with(&dir));
        self.sessions
            .lock()
            .unwrap()
            .retain(|p, _| !p.starts_with(&dir));
    }

    /// Forget the sessions of a large model once it hasn't been used for `idle`.
    pub(crate) fn unload_after(&self, id: &str, idle: Duration) {
        let use_ = self.uses.fetch_add(1, Ordering::Relaxed) + 1;
        let (uses, sessions, dir) = (self.uses.clone(), self.sessions.clone(), self.store.dir(id));
        tokio::spawn(async move {
            tokio::time::sleep(idle).await;
            if uses.load(Ordering::Relaxed) == use_ {
                sessions.lock().unwrap().retain(|p, _| !p.starts_with(&dir));
            }
        });
    }

    /// Run `f` with several files of a model in the blocking pool, as one of the models at work.
    pub(crate) async fn with_sessions<T, F, const N: usize>(
        &self,
        spec: &ModelSpec,
        files: [&str; N],
        f: F,
    ) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce([&mut Session; N]) -> Result<T> + Send + 'static,
    {
        let _permit = self.permits.acquire().await.map_err(rt)?;
        let sessions = files
            .into_iter()
            .map(|file| self.session(spec, file))
            .collect::<Result<Vec<_>>>()?;
        tokio::task::spawn_blocking(move || {
            let mut held: Vec<_> = sessions.iter().map(|s| s.lock().unwrap()).collect();
            let all: Vec<&mut Session> = held.iter_mut().map(|s| &mut **s).collect();
            f(all.try_into().map_err(|_| rt("missing session"))?)
        })
        .await
        .map_err(rt)?
    }

    /// The name of each input of a model file.
    pub fn input_names(&self, spec: &ModelSpec, file: &str) -> Result<Vec<String>> {
        let session = self.session(spec, file)?;
        let s = session.lock().unwrap();
        Ok(s.inputs().iter().map(|i| i.name().to_string()).collect())
    }

    /// The element type of each input of a model file.
    pub fn input_types(&self, spec: &ModelSpec, file: &str) -> Result<Vec<TensorElementType>> {
        let session = self.session(spec, file)?;
        let s = session.lock().unwrap();
        Ok(s.inputs()
            .iter()
            .map(|i| match i.dtype() {
                ValueType::Tensor { ty, .. } => *ty,
                _ => TensorElementType::Float32,
            })
            .collect())
    }

    /// The shape of a model file's first input (`-1` for dynamic dimensions).
    pub fn input_shape(&self, spec: &ModelSpec, file: &str) -> Result<Vec<i64>> {
        let session = self.session(spec, file)?;
        let s = session.lock().unwrap();
        Ok(match s.inputs().first().map(|i| i.dtype()) {
            Some(ValueType::Tensor { shape, .. }) => shape.iter().copied().collect(),
            _ => Vec::new(),
        })
    }

    /// Run one file of a model with `inputs`, in the model's input order.
    pub async fn run(
        &self,
        spec: &ModelSpec,
        file: &str,
        inputs: Vec<Input>,
    ) -> Result<Vec<Output>> {
        let _permit = self.permits.acquire().await.map_err(rt)?;
        let session = self.session(spec, file)?;
        tokio::task::spawn_blocking(move || run_blocking(&session, inputs))
            .await
            .map_err(rt)?
    }

    /// Load every file of the model and run it once on zeros: proves the download is a model this
    /// runtime can execute. Returns the time it took.
    pub async fn self_test(&self, spec: &ModelSpec) -> Result<u64> {
        let start = Instant::now();
        if spec.can(Capability::Voice) {
            // A second of a low note: nothing to write, but every part of the model runs.
            let note = (0..RATE).map(|i| (i as f32 * 0.08).sin() * 0.1).collect();
            self.listen(spec, note, None).await?;
            return Ok(start.elapsed().as_millis() as u64);
        }
        // Other files (an OCR dictionary) are data, not models.
        for f in spec.files.iter().filter(|f| f.name.ends_with(".onnx")) {
            let session = self.session(spec, &f.name)?;
            let hint = f.test_shape.clone();
            let inputs = {
                let s = session.lock().unwrap();
                s.inputs()
                    .iter()
                    .map(|i| zeros(i.dtype(), hint.as_deref()))
                    .collect::<Result<Vec<_>>>()?
            };
            self.run(spec, &f.name, inputs).await?;
        }
        if spec.file(TOKENIZER).is_some() {
            self.embed_texts(spec, &["ping".into()], TextRole::Query)
                .await?;
        }
        Ok(start.elapsed().as_millis() as u64)
    }
}

fn zeros(t: &ValueType, hint: Option<&[i64]>) -> Result<Input> {
    let ValueType::Tensor { ty, shape, .. } = t else {
        return Err(rt("only tensor inputs are supported"));
    };
    let shape: Vec<i64> = match hint {
        Some(h) if h.len() == shape.len() => h.to_vec(),
        _ => shape.iter().map(|d| if *d < 0 { 1 } else { *d }).collect(),
    };
    let n = shape.iter().product::<i64>().max(0) as usize;
    let data = match ty {
        TensorElementType::Float32 => Data::F32(vec![0.0; n]),
        TensorElementType::Int64 => Data::I64(vec![0; n]),
        TensorElementType::Int32 => Data::I32(vec![0; n]),
        other => return Err(rt(format!("unsupported input type {other:?}"))),
    };
    Ok(Input { shape, data })
}

fn run_blocking(session: &Shared, inputs: Vec<Input>) -> Result<Vec<Output>> {
    let mut s = session.lock().unwrap();
    let names: Vec<String> = s.inputs().iter().map(|i| i.name().to_string()).collect();
    if names.len() != inputs.len() {
        return Err(rt(format!(
            "the model takes {} inputs, got {}",
            names.len(),
            inputs.len()
        )));
    }
    let mut values = Vec::with_capacity(inputs.len());
    for (name, input) in names.into_iter().zip(inputs) {
        let shape = input.shape;
        let value: ort::value::DynValue = match input.data {
            Data::F32(v) => Tensor::from_array((shape, v)).map_err(rt)?.into_dyn(),
            Data::I64(v) => Tensor::from_array((shape, v)).map_err(rt)?.into_dyn(),
            Data::I32(v) => Tensor::from_array((shape, v)).map_err(rt)?.into_dyn(),
        };
        values.push((name, value));
    }
    let outputs = s.run(values).map_err(rt)?;
    let mut result = Vec::new();
    for (name, value) in outputs.iter() {
        let Ok((shape, data)) = value.try_extract_tensor::<f32>() else {
            continue;
        };
        result.push(Output {
            name: name.to_string(),
            shape: shape.iter().copied().collect(),
            data: data.to_vec(),
        });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks_the_library_once_and_replaces_an_older_one() {
        let dir = std::env::temp_dir().join(format!("homy-onnx-{}", std::process::id()));
        let old = unpack(b"old", &dir).unwrap();
        assert_eq!(unpack(b"old", &dir).unwrap(), old);
        // Cut short (a full disk): written again.
        std::fs::write(&old, b"o").unwrap();
        assert_eq!(
            std::fs::read(unpack(b"old", &dir).unwrap()).unwrap(),
            b"old"
        );
        let new = unpack(b"new version", &dir).unwrap();
        assert_eq!(std::fs::read(&new).unwrap(), b"new version");
        assert!(!old.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
