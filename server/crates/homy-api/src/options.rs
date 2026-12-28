//! The server's settings, from where they can be given, the first that has one wins:
//! the command line, the environment (and `.env`), `homy.toml`, the default.
//!
//! Everything ends as the environment variables `Config` reads, so an option is one line in
//! [`OPTIONS`]. `homy.toml` holds the options by name, and any other variable under `[env]`:
//!
//! ```toml
//! data-dir = "/srv/homy"
//! port = 8787
//! listen = "network"      # or "computer": only this computer
//!
//! [env]
//! HOMY_SMTP_URL = "smtps://…"
//! ```

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// An option: its name (`--port`, `port` in the file), its variable, and what it is.
pub struct Opt {
    pub name: &'static str,
    pub env: &'static str,
    pub help: &'static str,
}

const fn opt(name: &'static str, env: &'static str, help: &'static str) -> Opt {
    Opt { name, env, help }
}

/// Not variables of their own: `HOMY_BIND` holds both.
const PORT: &str = "port";
const LISTEN: &str = "listen";

pub const OPTIONS: &[Opt] = &[
    opt(
        "data-dir",
        "HOMY_DATA_DIR",
        "the folder Homy keeps everything in",
    ),
    opt(PORT, "", "the one port for browsers and apps (8787)"),
    opt(
        LISTEN,
        "",
        "who can connect: network, computer (only this one), or an address",
    ),
    opt(
        "name",
        "HOMY_NAME",
        "what the apps call this server (the computer's name)",
    ),
    opt(
        "discovery",
        "HOMY_DISCOVERY",
        "on or off: let the apps find it on the home network",
    ),
    opt(
        "tunnel",
        "HOMY_REMOTE_TUNNEL",
        "on or off: let the apps reach it from anywhere",
    ),
    opt(
        "public-url",
        "HOMY_PUBLIC_URL",
        "its address on the internet, if it has one",
    ),
    opt(
        "database-url",
        "DATABASE_URL",
        "your own Postgres, instead of the built-in one",
    ),
    opt(
        "update-backups",
        "HOMY_UPDATE_BACKUPS",
        "database backups kept before updates (5)",
    ),
];

const DEFAULT_PORT: u16 = 8787;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum OptionError {
    #[error("unknown option {0} (see homy-server help)")]
    Unknown(String),
    #[error("{0} needs a value")]
    NoValue(String),
    #[error("invalid {name}: {value}")]
    Invalid { name: String, value: String },
    #[error("cannot read {path}: {message}")]
    File { path: PathBuf, message: String },
}

/// Options by name, as one place gives them.
type Layer = BTreeMap<String, String>;

/// What a command line asks for.
#[derive(Debug, Default, PartialEq)]
pub struct Args {
    /// `serve`, `backup`…, and what follows it.
    pub words: Vec<String>,
    /// `--managed`, `--replace`.
    pub switches: Vec<String>,
    /// `--config`: another `homy.toml`.
    pub config: Option<PathBuf>,
    options: Layer,
}

const SWITCHES: &[&str] = &["managed", "replace", "help", "version"];

impl Args {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Args, OptionError> {
        let mut out = Args::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let Some(rest) = arg.strip_prefix("--") else {
                out.words.push(arg);
                continue;
            };
            if SWITCHES.contains(&rest) {
                out.switches.push(rest.into());
                continue;
            }
            let (name, inline) = match rest.split_once('=') {
                Some((n, v)) => (n, Some(v.to_string())),
                None => (rest, None),
            };
            if name != "config" && !OPTIONS.iter().any(|o| o.name == name) {
                return Err(OptionError::Unknown(arg.clone()));
            }
            let value = inline
                .or_else(|| args.next())
                .ok_or_else(|| OptionError::NoValue(format!("--{name}")))?;
            if name == "config" {
                out.config = Some(value.into());
            } else {
                out.options.insert(name.into(), value);
            }
        }
        Ok(out)
    }

    pub fn has(&self, switch: &str) -> bool {
        self.switches.iter().any(|s| s == switch)
    }
}

/// `homy.toml`.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct File {
    pub options: Layer,
    pub env: BTreeMap<String, String>,
}

impl File {
    pub fn parse(text: &str) -> Result<File, String> {
        let table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let mut file = File::default();
        for (name, value) in table {
            match (name.as_str(), value) {
                ("env", toml::Value::Table(vars)) => {
                    for (k, v) in vars {
                        let v = plain(&v).ok_or_else(|| format!("{k} is not a plain value"))?;
                        file.env.insert(k, v);
                    }
                }
                (_, value) => {
                    if !OPTIONS.iter().any(|o| o.name == name) {
                        return Err(format!("unknown option {name}"));
                    }
                    let v = plain(&value).ok_or_else(|| format!("{name} is not a plain value"))?;
                    file.options.insert(name, v);
                }
            }
        }
        Ok(file)
    }

    /// `None` when there is no such file.
    pub fn read(path: &Path) -> Result<Option<File>, OptionError> {
        let fail = |message: String| OptionError::File {
            path: path.into(),
            message,
        };
        match std::fs::read_to_string(path) {
            Ok(text) => File::parse(&text).map(Some).map_err(fail),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(fail(e.to_string())),
        }
    }
}

/// `on`, `8787` and `"on"` are all fine in the file.
fn plain(v: &toml::Value) -> Option<String> {
    match v {
        toml::Value::String(s) => Some(s.clone()),
        toml::Value::Integer(i) => Some(i.to_string()),
        toml::Value::Boolean(b) => Some(if *b { "on" } else { "off" }.into()),
        _ => None,
    }
}

/// Where `homy.toml` is when nothing says otherwise: the system's folder for settings.
pub fn default_file() -> Option<PathBuf> {
    let dir = |k: &str| {
        std::env::var_os(k)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let base = if cfg!(windows) {
        dir("APPDATA")?.join("Homy")
    } else if cfg!(target_os = "macos") {
        dir("HOME")?.join("Library/Application Support/Homy")
    } else {
        dir("XDG_CONFIG_HOME")
            .or_else(|| Some(dir("HOME")?.join(".config")))?
            .join("homy")
    };
    Some(base.join("homy.toml"))
}

/// The settings of every place, looked up by variable.
pub struct Settings<E> {
    cli: Layer,
    env: E,
    file: File,
    /// The file they were read from, if there is one.
    pub path: Option<PathBuf>,
}

impl<E: Fn(&str) -> Option<String>> Settings<E> {
    /// Reads `--config`, else `HOMY_CONFIG` (empty: no file), else [`default_file`].
    pub fn load(args: &Args, env: E) -> Result<Self, OptionError> {
        let named = args
            .config
            .clone()
            .or_else(|| env("HOMY_CONFIG").map(PathBuf::from));
        let path = match &named {
            Some(p) if p.as_os_str().is_empty() => None,
            Some(p) => Some(p.clone()),
            None => default_file(),
        };
        let file = match &path {
            Some(p) => File::read(p)?,
            None => None,
        };
        // A file asked for by name must be there.
        if let (Some(p), None) = (named.filter(|p| !p.as_os_str().is_empty()), &file) {
            return Err(OptionError::File {
                path: p,
                message: "no such file".into(),
            });
        }
        Ok(Settings {
            cli: args.options.clone(),
            env,
            path: path.filter(|_| file.is_some()),
            file: file.unwrap_or_default(),
        })
    }

    /// The value of a variable, for `Config::from_lookup`.
    pub fn get(&self, var: &str) -> Option<String> {
        if var == "HOMY_BIND" {
            // Checked by `check` first.
            return self.bind().ok();
        }
        let name = OPTIONS.iter().find(|o| o.env == var).map(|o| o.name);
        name.and_then(|n| self.cli.get(n).cloned())
            .or_else(|| (self.env)(var))
            .or_else(|| name.and_then(|n| self.file.options.get(n).cloned()))
            .or_else(|| self.file.env.get(var).cloned())
    }

    /// Whether the options that `Config` doesn't check itself make sense.
    pub fn check(&self) -> Result<(), OptionError> {
        self.bind()?;
        for name in ["discovery", "tunnel"] {
            let var = OPTIONS.iter().find(|o| o.name == name).unwrap().env;
            if let Some(v) = self.get(var).filter(|v| switch(v).is_none()) {
                return Err(OptionError::Invalid {
                    name: name.into(),
                    value: v,
                });
            }
        }
        Ok(())
    }

    /// The address to listen on: port and address each come from the first place that has one.
    fn bind(&self) -> Result<String, OptionError> {
        let invalid = |name: &str, value: &str| OptionError::Invalid {
            name: name.into(),
            value: value.into(),
        };
        let env = (self.env)("HOMY_BIND")
            .or_else(|| self.file.env.get("HOMY_BIND").cloned())
            .filter(|v| !v.trim().is_empty())
            .map(|v| {
                v.trim()
                    .parse::<std::net::SocketAddr>()
                    .map_err(|_| invalid("HOMY_BIND", &v))
            })
            .transpose()?;
        let port = |layer: &Layer| {
            layer
                .get(PORT)
                .map(|v| v.trim().parse::<u16>().map_err(|_| invalid(PORT, v)))
                .transpose()
        };
        let listen = |layer: &Layer| {
            layer
                .get(LISTEN)
                .map(|v| address(v).ok_or_else(|| invalid(LISTEN, v)))
                .transpose()
        };
        let port = port(&self.cli)?
            .or(env.map(|b| b.port()))
            .or(port(&self.file.options)?)
            .unwrap_or(DEFAULT_PORT);
        let ip = listen(&self.cli)?
            .or(env.map(|b| b.ip()))
            .or(listen(&self.file.options)?)
            .unwrap_or(std::net::Ipv4Addr::UNSPECIFIED.into());
        Ok(std::net::SocketAddr::new(ip, port).to_string())
    }
}

fn address(listen: &str) -> Option<std::net::IpAddr> {
    match listen.trim() {
        "network" => Some(std::net::Ipv4Addr::UNSPECIFIED.into()),
        "computer" => Some(std::net::Ipv4Addr::LOCALHOST.into()),
        ip => ip.parse().ok(),
    }
}

/// `on` or `off`, however it is written; empty counts as not set.
pub fn switch(v: &str) -> Option<bool> {
    match v.trim().to_lowercase().as_str() {
        "on" | "true" | "1" | "yes" => Some(true),
        "off" | "false" | "0" | "no" | "" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(
        args: &[&str],
        env: &'static [(&str, &str)],
        file: &str,
    ) -> Settings<impl Fn(&str) -> Option<String>> {
        Settings {
            cli: Args::parse(args.iter().map(|s| s.to_string()))
                .unwrap()
                .options,
            env: move |k: &str| {
                env.iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, v)| v.to_string())
            },
            file: File::parse(file).unwrap(),
            path: None,
        }
    }

    #[test]
    fn the_command_line_wins_then_the_environment_then_the_file() {
        let file = "data-dir = '/file'\nname = 'File'\nport = 1\n[env]\nHOMY_SMTP_URL = 'smtp://x'";
        let s = settings(
            &["serve", "--data-dir", "/cli"],
            &[("HOMY_DATA_DIR", "/env"), ("HOMY_NAME", "Env")],
            file,
        );
        assert_eq!(s.get("HOMY_DATA_DIR").as_deref(), Some("/cli"));
        assert_eq!(s.get("HOMY_NAME").as_deref(), Some("Env"));
        assert_eq!(s.get("HOMY_BIND").as_deref(), Some("0.0.0.0:1"));
        assert_eq!(s.get("HOMY_SMTP_URL").as_deref(), Some("smtp://x"));
        assert_eq!(s.get("HOMY_PUBLIC_URL"), None);
    }

    #[test]
    fn port_and_address_come_from_different_places() {
        let bind = |s: Settings<_>| s.get("HOMY_BIND").unwrap();
        assert_eq!(bind(settings(&[], &[], "")), "0.0.0.0:8787");
        let env = &[("HOMY_BIND", "192.168.1.2:9000")];
        assert_eq!(bind(settings(&["--port=81"], env, "")), "192.168.1.2:81");
        let s = settings(&["--listen", "computer"], &[], "port = 9001");
        assert_eq!(bind(s), "127.0.0.1:9001");
        let s = settings(&["--listen", "::1"], &[], "");
        assert_eq!(bind(s), "[::1]:8787");
    }

    #[test]
    fn mistakes_are_named() {
        let parse = |a: &[&str]| Args::parse(a.iter().map(|s| s.to_string()));
        assert_eq!(
            parse(&["--prot", "1"]).unwrap_err(),
            OptionError::Unknown("--prot".into())
        );
        assert_eq!(
            parse(&["--port"]).unwrap_err(),
            OptionError::NoValue("--port".into())
        );
        for (args, name) in [
            (["--port", "99999"], "port"),
            (["--listen", "everyone"], "listen"),
            (["--discovery", "maybe"], "discovery"),
        ] {
            let e = settings(&args, &[], "").check().unwrap_err();
            assert!(e.to_string().starts_with(&format!("invalid {name}")), "{e}");
        }
        assert!(File::parse("prot = 1").unwrap_err().contains("prot"));
        assert!(
            settings(&["--tunnel", "on"], &[], "discovery = false")
                .check()
                .is_ok()
        );
    }

    #[test]
    fn commands_keep_their_words() {
        let a =
            Args::parse(["restore", "x.tar.gz", "--replace", "--data-dir", "/d"].map(String::from))
                .unwrap();
        assert_eq!(a.words, ["restore", "x.tar.gz"]);
        assert!(a.has("replace") && !a.has("managed"));
        assert_eq!(a.options["data-dir"], "/d");
    }
}
