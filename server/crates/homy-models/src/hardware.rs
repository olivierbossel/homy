//! What this server has to run language models with, and which of them suit it.

use crate::{Capability, Catalog, ModelSpec};
use serde::Serialize;
use utoipa::ToSchema;

pub const GB: u64 = 1_000_000_000;

/// Kept free for the system, Postgres and Homy itself.
const KEPT: u64 = 4 * GB;
/// The share of the memory a model may take on a server with plenty of it.
const SHARE: f64 = 0.7;
/// Weights an ordinary processor reads per word before answers get slow to watch.
const CPU_ACTIVE: u64 = 3 * GB;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Gpu {
    pub name: String,
    /// Its own memory. `None`: it uses the server's (Apple silicon).
    pub memory: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Hardware {
    /// The processor, e.g. "Apple M3 Pro".
    pub cpu: String,
    pub cores: usize,
    /// Memory in bytes, or what the container may use of it.
    pub memory: u64,
    /// The graphics card models run on. Those built into ordinary processors are not faster than
    /// the processor and don't count.
    pub gpu: Option<Gpu>,
    /// Runs in a container on a Mac, which can't use the Mac's graphics processor.
    pub mac_container: bool,
    /// Why language models can't run here at all.
    pub unsupported: Option<String>,
}

/// How well a language model suits this server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Fit {
    /// The best one that runs well here.
    Recommended,
    Good,
    /// It runs, but answers take a while.
    Slow,
    /// Not enough memory.
    TooBig,
}

impl Hardware {
    pub fn detect() -> Self {
        let mut memory = 0;
        let mut cpu = String::new();
        if let Ok(mut s) = sysinfo::System::new() {
            s.refresh_memory();
            s.refresh_cpu_all();
            memory = s
                .cgroup_limits()
                .map(|c| c.total_memory)
                .filter(|m| *m > 0)
                .map_or(s.total_memory(), |m| m.min(s.total_memory()));
            cpu = s
                .cpus()
                .first()
                .map(|c| c.brand().trim().to_string())
                .unwrap_or_default();
        }
        let kernel = std::fs::read_to_string("/proc/version").unwrap_or_default();
        Self {
            cpu,
            cores: std::thread::available_parallelism().map_or(1, |n| n.get()),
            memory,
            gpu: gpu(),
            mac_container: ["linuxkit", "orbstack"]
                .iter()
                .any(|k| kernel.to_lowercase().contains(k)),
            unsupported: crate::llm::unsupported(),
        }
    }

    /// Memory a model may take.
    fn usable(&self) -> u64 {
        (self.memory.saturating_sub(KEPT)).min((self.memory as f64 * SHARE) as u64)
    }

    /// The total memory a server needs for a model that takes `memory`.
    pub fn needed(memory: u64) -> u64 {
        (memory + KEPT).max((memory as f64 / SHARE).ceil() as u64)
    }

    /// How `spec` would do here, apart from the others. `None`: not a language model.
    fn alone(&self, spec: &ModelSpec) -> Option<Fit> {
        let llm = spec.llm.as_ref()?;
        let own = self.gpu.as_ref().map(|g| g.memory);
        Some(match own {
            _ if self.unsupported.is_some() => Fit::TooBig,
            // All of it on the graphics card.
            Some(Some(vram)) if vram >= llm.memory => Fit::Good,
            _ if llm.memory > self.usable() + own.flatten().unwrap_or(0) => Fit::TooBig,
            Some(None) => Fit::Good,
            _ if llm.active <= CPU_ACTIVE => Fit::Good,
            _ => Fit::Slow,
        })
    }

    /// The language model to choose here: the best of those that run well, else the lightest that
    /// runs at all.
    pub fn recommended<'a>(&self, catalog: &'a Catalog) -> Option<&'a ModelSpec> {
        let fits = |fit: Fit| {
            catalog
                .models
                .iter()
                .filter(move |m| m.can(Capability::Language) && self.alone(m) == Some(fit))
        };
        fits(Fit::Good)
            .max_by_key(|m| m.llm.as_ref().map(|l| l.quality))
            .or_else(|| fits(Fit::Slow).min_by_key(|m| m.llm.as_ref().map(|l| l.active)))
    }

    /// How `spec` suits this server. `None`: not a language model.
    pub fn fit(&self, catalog: &Catalog, spec: &ModelSpec) -> Option<Fit> {
        let fit = self.alone(spec)?;
        Some(match self.recommended(catalog) {
            Some(r) if r.id == spec.id => Fit::Recommended,
            _ => fit,
        })
    }
}

/// Free bytes on the disk that holds `dir`, or will.
pub fn free_space(dir: &std::path::Path) -> Option<u64> {
    let dir = dir.ancestors().find_map(|d| d.canonicalize().ok())?;
    let disks = sysinfo::Disks::new_with_refreshed_list().ok()?;
    disks
        .iter()
        .filter(|d| dir.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| d.available_space())
}

/// Apple silicon runs models on its graphics processor, with the Mac's memory.
#[cfg(target_os = "macos")]
fn gpu() -> Option<Gpu> {
    cfg!(target_arch = "aarch64").then(|| Gpu {
        name: "Apple".into(),
        memory: None,
    })
}

/// A graphics card with memory of its own that the container or service may use.
#[cfg(target_os = "linux")]
fn gpu() -> Option<Gpu> {
    if !render_node() {
        return None;
    }
    nvidia().or_else(sysfs)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn gpu() -> Option<Gpu> {
    None
}

/// Whether this process can open a graphics card.
pub(crate) fn render_node() -> bool {
    std::fs::read_dir("/dev/dri")
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| {
            e.file_name().to_string_lossy().starts_with("renderD")
                && std::fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(e.path())
                    .is_ok()
        })
}

#[cfg(target_os = "linux")]
fn nvidia() -> Option<Gpu> {
    let out = std::process::Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    parse_nvidia(&String::from_utf8_lossy(&out.stdout))
}

#[cfg(any(target_os = "linux", test))]
fn parse_nvidia(out: &str) -> Option<Gpu> {
    out.lines()
        .filter_map(|l| {
            let (name, mib) = l.rsplit_once(',')?;
            Some(Gpu {
                name: name.trim().into(),
                memory: Some(mib.trim().parse::<u64>().ok()? << 20),
            })
        })
        .max_by_key(|g| g.memory)
}

/// AMD cards tell their memory in sysfs. Processors with graphics set little aside for them.
#[cfg(target_os = "linux")]
fn sysfs() -> Option<Gpu> {
    std::fs::read_dir("/sys/class/drm")
        .ok()?
        .flatten()
        .filter_map(|e| {
            let dir = e.path().join("device");
            let memory: u64 = std::fs::read_to_string(dir.join("mem_info_vram_total"))
                .ok()?
                .trim()
                .parse()
                .ok()?;
            let name = std::fs::read_to_string(dir.join("product_name")).unwrap_or_default();
            Some(Gpu {
                name: match name.trim() {
                    "" => "AMD".into(),
                    n => n.into(),
                },
                memory: Some(memory),
            })
        })
        .filter(|g| g.memory > Some(3 * GB))
        .max_by_key(|g| g.memory)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LlmSpec;

    fn server(gb: u64, gpu: Option<Gpu>) -> Hardware {
        Hardware {
            cpu: "Test".into(),
            cores: 4,
            memory: gb * GB,
            gpu,
            mac_container: false,
            unsupported: None,
        }
    }

    fn apple() -> Option<Gpu> {
        Some(Gpu {
            name: "Apple".into(),
            memory: None,
        })
    }

    fn card(gb: u64) -> Option<Gpu> {
        Some(Gpu {
            name: "Card".into(),
            memory: Some(gb * GB),
        })
    }

    /// Language models of 3, 6, 10 and 22 GB, the last one a mixture of experts.
    fn catalog() -> Catalog {
        let mut c = Catalog::builtin();
        let mut base = c.models.remove(0);
        base.capabilities = vec![Capability::Language];
        c.models = [("s", 3, 2), ("m", 6, 5), ("l", 10, 9), ("xl", 22, 2)]
            .iter()
            .enumerate()
            .map(|(i, (id, memory, active))| {
                let mut m = base.clone();
                m.id = (*id).into();
                m.llm = Some(LlmSpec {
                    memory: memory * GB,
                    active: active * GB,
                    context: 8192,
                    quality: i as u8,
                });
                m
            })
            .collect();
        c
    }

    fn fits(h: &Hardware) -> Vec<Fit> {
        let c = catalog();
        c.models.iter().map(|m| h.fit(&c, m).unwrap()).collect()
    }

    #[test]
    fn advice_follows_the_memory_and_the_graphics() {
        use Fit::*;
        assert_eq!(fits(&server(4, None)), [TooBig; 4]);
        assert_eq!(
            fits(&server(8, None)),
            [Recommended, TooBig, TooBig, TooBig]
        );
        assert_eq!(fits(&server(16, None)), [Recommended, Slow, Slow, TooBig]);
        assert_eq!(
            fits(&server(16, apple())),
            [Good, Good, Recommended, TooBig]
        );
        assert_eq!(fits(&server(36, apple())), [Good, Good, Good, Recommended]);
        // Few of its weights are read per word, so a processor does well with the big one.
        assert_eq!(fits(&server(64, None)), [Good, Slow, Slow, Recommended]);
        // A card with enough memory of its own spares the server's.
        assert_eq!(
            fits(&server(8, card(12))),
            [Good, Good, Recommended, TooBig]
        );
    }

    #[test]
    fn homy_recommends_what_did_best_and_fits() {
        let c = Catalog::builtin();
        let best = |gb, gpu| server(gb, gpu).recommended(&c).map(|m| m.id.as_str());
        assert_eq!(best(8, None), None);
        assert_eq!(best(8, apple()), None);
        assert_eq!(best(12, None), Some("qwen3-5-4b"));
        for gb in [16, 24, 36, 128] {
            assert_eq!(best(gb, None), Some("gemma-4-e4b"), "{gb}");
            assert_eq!(best(gb, apple()), Some("gemma-4-e4b"), "{gb}");
        }
    }

    #[test]
    fn nothing_suits_a_system_without_a_runner() {
        let mut h = server(64, None);
        h.unsupported = Some("no".into());
        assert_eq!(fits(&h), [Fit::TooBig; 4]);
        assert!(h.recommended(&catalog()).is_none());
    }

    #[test]
    fn needed_memory_is_what_makes_it_fit() {
        for gb in [3, 6, 10, 22] {
            let h = Hardware {
                memory: Hardware::needed(gb * GB) + 1,
                ..server(0, None)
            };
            assert!(h.usable() >= gb * GB, "{gb}");
        }
    }

    #[test]
    fn reads_nvidia_cards() {
        let g = parse_nvidia("NVIDIA GeForce RTX 3060, 12288\nNVIDIA T400, 2048\n").unwrap();
        assert_eq!(g.name, "NVIDIA GeForce RTX 3060");
        assert_eq!(g.memory, Some(12288 << 20));
        assert!(parse_nvidia("").is_none());
    }

    #[test]
    fn detects_this_machine() {
        let h = Hardware::detect();
        assert!(h.memory > GB && h.cores > 0);
    }
}
