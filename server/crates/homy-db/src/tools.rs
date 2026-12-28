//! The Postgres client programs Homy runs: `pg_dump`, `pg_restore` (built-in runtime, a folder
//! named by `HOMY_PG_BIN`, or the `PATH`).

use sqlx::postgres::PgConnectOptions;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::process::Command;

#[derive(Debug, Clone)]
pub struct PgTools {
    /// Folder holding `pg_dump` and `pg_restore`; `None`: found on the `PATH`.
    pub bin: Option<PathBuf>,
}

#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    #[error("{0} not found (set HOMY_PG_BIN to the folder holding it)")]
    Missing(&'static str),
    #[error("{tool} failed: {message}")]
    Failed { tool: &'static str, message: String },
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

/// Where and how to reach a database, for the client programs (password through the
/// environment, never on the command line).
#[derive(Debug, Clone)]
pub struct Target {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: Option<String>,
    pub database: String,
}

impl Target {
    pub fn from_options(o: &PgConnectOptions, password: Option<String>) -> Self {
        Target {
            host: o.get_host().to_string(),
            port: o.get_port(),
            user: o.get_username().to_string(),
            password,
            database: o.get_database().unwrap_or("postgres").to_string(),
        }
    }

    /// From a `postgres://` URL.
    pub fn from_url(url: &str) -> Result<Self, sqlx::Error> {
        let o: PgConnectOptions = url.parse()?;
        let password = url::password_of(url);
        let mut t = Target::from_options(&o, password);
        // A socket folder given as `?host=/path` (libpq style).
        if let Some(socket) = o.get_socket() {
            t.host = socket.display().to_string();
        }
        Ok(t)
    }

    fn apply(&self, cmd: &mut Command) {
        cmd.env("PGHOST", &self.host)
            .env("PGPORT", self.port.to_string())
            .env("PGUSER", &self.user)
            .env("PGDATABASE", &self.database)
            .env_remove("PGPASSFILE")
            .env_remove("PGSERVICE");
        match &self.password {
            Some(p) => cmd.env("PGPASSWORD", p),
            None => cmd.env_remove("PGPASSWORD"),
        };
    }
}

mod url {
    /// The password of a `scheme://user:password@host/...` URL, percent-decoded.
    pub fn password_of(url: &str) -> Option<String> {
        let rest = url.split_once("://")?.1;
        let auth = rest.split(['/', '?']).next()?.rsplit_once('@')?.0;
        let pw = auth.split_once(':')?.1;
        Some(decode(pw))
    }

    fn decode(s: &str) -> String {
        let b = s.as_bytes();
        let mut out = Vec::with_capacity(b.len());
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'%'
                && i + 2 < b.len()
                && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
            {
                out.push(v);
                i += 3;
                continue;
            }
            out.push(b[i]);
            i += 1;
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn passwords_are_read_and_decoded() {
            assert_eq!(
                super::password_of("postgres://homy:p%40ss@localhost:5433/homy").as_deref(),
                Some("p@ss")
            );
            assert_eq!(super::password_of("postgres://homy@localhost/homy"), None);
        }
    }
}

impl PgTools {
    /// The tools of a runtime folder, else `HOMY_PG_BIN`, else the `PATH`.
    pub fn locate(runtime_bin: Option<&Path>) -> Self {
        let bin = runtime_bin
            .map(Path::to_path_buf)
            .or_else(|| std::env::var_os("HOMY_PG_BIN").map(PathBuf::from));
        PgTools { bin }
    }

    fn program(&self, name: &'static str) -> Result<PathBuf, ToolError> {
        let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
        match &self.bin {
            Some(dir) => {
                let p = dir.join(&file);
                if p.is_file() {
                    Ok(p)
                } else {
                    Err(ToolError::Missing(name))
                }
            }
            None => std::env::var_os("PATH")
                .and_then(|paths| {
                    std::env::split_paths(&paths)
                        .map(|d| d.join(&file))
                        .find(|p| p.is_file())
                })
                .ok_or(ToolError::Missing(name)),
        }
    }

    /// The major version of `pg_dump` (17 for "pg_dump (PostgreSQL) 17.12").
    pub async fn dump_major(&self) -> Result<u32, ToolError> {
        let out = Command::new(self.program("pg_dump")?)
            .arg("--version")
            .output()
            .await?;
        let text = String::from_utf8_lossy(&out.stdout);
        major_of(&text).ok_or_else(|| ToolError::Failed {
            tool: "pg_dump",
            message: format!("unexpected version: {}", text.trim()),
        })
    }

    /// `pg_dump -Fc` of the target database into `out`.
    pub async fn dump(&self, target: &Target, out: &Path) -> Result<(), ToolError> {
        let mut cmd = Command::new(self.program("pg_dump")?);
        cmd.arg("--format=custom")
            .arg("--no-owner")
            // The logs tell what happened to this server, not what households keep in it.
            .arg("--exclude-table-data=log_events*")
            .arg("--file")
            .arg(out);
        target.apply(&mut cmd);
        run(cmd, "pg_dump").await
    }

    /// Restore a `pg_dump -Fc` archive into the target database.
    pub async fn restore(&self, target: &Target, dump: &Path) -> Result<(), ToolError> {
        let mut cmd = Command::new(self.program("pg_restore")?);
        cmd.arg("--no-owner")
            .arg("--no-privileges")
            .arg("--exit-on-error")
            .arg("--single-transaction")
            .arg("--dbname")
            .arg(&target.database)
            .arg(dump);
        target.apply(&mut cmd);
        run(cmd, "pg_restore").await
    }

    /// The migration versions recorded in a dump (its `_sqlx_migrations` rows), without
    /// restoring it.
    pub async fn dump_migrations(&self, dump: &Path) -> Result<Vec<i64>, ToolError> {
        let out = Command::new(self.program("pg_restore")?)
            .arg("--data-only")
            .arg("--table=_sqlx_migrations")
            .arg("--file=-")
            .arg(dump)
            .stdin(Stdio::null())
            .output()
            .await?;
        if !out.status.success() {
            return Err(ToolError::Failed {
                tool: "pg_restore",
                message: String::from_utf8_lossy(&out.stderr).trim().to_string(),
            });
        }
        Ok(copy_versions(&String::from_utf8_lossy(&out.stdout)))
    }
}

async fn run(mut cmd: Command, tool: &'static str) -> Result<(), ToolError> {
    let out = cmd.stdin(Stdio::null()).output().await?;
    if out.status.success() {
        return Ok(());
    }
    Err(ToolError::Failed {
        tool,
        message: String::from_utf8_lossy(&out.stderr).trim().to_string(),
    })
}

fn major_of(version: &str) -> Option<u32> {
    version
        .split_whitespace()
        .find(|w| w.chars().next().is_some_and(|c| c.is_ascii_digit()))?
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .ok()
}

/// First column of the rows of a `COPY ... FROM stdin;` block.
fn copy_versions(sql: &str) -> Vec<i64> {
    let mut out = Vec::new();
    let mut in_copy = false;
    for line in sql.lines() {
        if line.starts_with("COPY ") {
            in_copy = true;
        } else if in_copy && line == "\\." {
            in_copy = false;
        } else if in_copy && let Some(v) = line.split('\t').next().and_then(|v| v.parse().ok()) {
            out.push(v);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_parsed() {
        assert_eq!(major_of("pg_dump (PostgreSQL) 17.12"), Some(17));
        assert_eq!(major_of("pg_dump (PostgreSQL) 16beta1"), Some(16));
        let sql = "SET x;\nCOPY public._sqlx_migrations (version, description) FROM stdin;\n1\tinit\n54\tcal\n\\.\n";
        assert_eq!(copy_versions(sql), vec![1, 54]);
    }
}
