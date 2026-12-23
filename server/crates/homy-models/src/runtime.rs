//! Loads downloaded models with ONNX Runtime and runs them in the blocking pool, a few at a time.

use crate::{ModelError, ModelSpec, Result, Store};
use ort::{
    session::Session,
    value::{Tensor, TensorElementType, ValueType},
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;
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
    sessions: Mutex<HashMap<PathBuf, Shared>>,
    permits: Semaphore,
    threads: usize,
}

fn env() -> Result<&'static ort::environment::Environment> {
    static ENV: OnceLock<std::result::Result<ort::environment::Environment, String>> =
        OnceLock::new();
    ENV.get_or_init(|| {
        ort::init()
            .with_name("homy")
            .build()
            .map_err(|e| e.to_string())
    })
    .as_ref()
    .map_err(|e| ModelError::Runtime(e.clone()))
}

fn rt(e: impl std::fmt::Display) -> ModelError {
    ModelError::Runtime(e.to_string())
}

impl Runtime {
    /// `parallel` models run at once, each with `threads` threads.
    pub fn new(store: Store, parallel: usize, threads: usize) -> Self {
        Self {
            store,
            sessions: Mutex::new(HashMap::new()),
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
        let session = Session::builder(env()?)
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

    /// Forget a model's loaded sessions (before deleting its files).
    pub fn unload(&self, id: &str) {
        let dir = self.store.dir(id);
        self.sessions
            .lock()
            .unwrap()
            .retain(|p, _| !p.starts_with(&dir));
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
