//! `homy-server setup`: asks for the main settings in the terminal and writes `homy.toml`.

use crate::options::{File, OPTIONS, switch};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

/// Asks each question with what is set now, and returns the new file.
pub fn ask(
    input: &mut impl BufRead,
    out: &mut impl Write,
    current: &File,
    data_dir: &Path,
) -> std::io::Result<File> {
    let mut file = current.clone();
    writeln!(
        out,
        "Homy's settings. Press Enter to keep what is between brackets.\n"
    )?;
    let port_ok = |v: &str| v.parse::<u16>().is_ok_and(|p| p > 0);
    let who_ok =
        |v: &str| matches!(v, "network" | "computer") || v.parse::<std::net::IpAddr>().is_ok();
    let switch_ok = |v: &str| !v.is_empty() && switch(v).is_some();
    let dir = data_dir.display().to_string();
    let name = crate::discovery::computer_name();
    type Check<'a> = &'a dyn Fn(&str) -> bool;
    let questions: [(&str, &str, &str, Check); 6] = [
        ("data-dir", "Folder for everything Homy keeps", &dir, &|v| {
            !v.is_empty()
        }),
        ("port", "Port for browsers and apps", "8787", &port_ok),
        (
            "listen",
            "Who can connect: network, or computer (only this one)",
            "network",
            &who_ok,
        ),
        ("name", "Name the apps show", &name, &|v| !v.is_empty()),
        (
            "discovery",
            "Let the apps find it on the home network (on, off)",
            "on",
            &switch_ok,
        ),
        (
            "tunnel",
            "Let the apps reach it from anywhere (on, off)",
            "off",
            &switch_ok,
        ),
    ];
    for (option, question, default, valid) in questions {
        let now = file
            .options
            .get(option)
            .map_or(default, String::as_str)
            .to_string();
        loop {
            write!(out, "{question} [{now}]: ")?;
            out.flush()?;
            let mut line = String::new();
            if input.read_line(&mut line)? == 0 {
                return Err(std::io::ErrorKind::UnexpectedEof.into());
            }
            let answer = match line.trim() {
                "" => now.clone(),
                a => a.to_string(),
            };
            if valid(&answer) {
                file.options.insert(option.into(), answer);
                break;
            }
            writeln!(out, "  \"{answer}\" doesn't work here.")?;
        }
    }
    // Read from any folder later: a relative one would move with it.
    let dir = std::path::absolute(&file.options["data-dir"])?;
    file.options
        .insert("data-dir".into(), dir.display().to_string());
    Ok(file)
}

impl File {
    /// As TOML, in the order of the options.
    pub fn to_toml(&self) -> String {
        let mut text = String::from("# Homy's settings (docs/self-hosting.md).\n");
        for o in OPTIONS {
            if let Some(v) = self.options.get(o.name) {
                text += &format!("{} = {}\n", o.name, toml::Value::String(v.clone()));
            }
        }
        if !self.env.is_empty() {
            text += "\n[env]\n";
            for (k, v) in &self.env {
                let (k, v) = (
                    toml::Value::String(k.clone()),
                    toml::Value::String(v.clone()),
                );
                text += &format!("{k} = {v}\n");
            }
        }
        text
    }

    /// Readable by its owner only: it may hold keys.
    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let partial: PathBuf = path.with_extension("partial");
        let mut options = std::fs::OpenOptions::new();
        options.create(true).truncate(true).write(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options
            .open(&partial)?
            .write_all(self.to_toml().as_bytes())?;
        std::fs::rename(partial, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(answers: &str, current: &File) -> (std::io::Result<File>, String) {
        let mut out = Vec::new();
        let r = ask(
            &mut answers.as_bytes(),
            &mut out,
            current,
            Path::new("/srv/homy"),
        );
        (r, String::from_utf8(out).unwrap())
    }

    #[test]
    fn enter_keeps_and_a_wrong_answer_is_asked_again() {
        let current = File::parse("port = 9000\n[env]\nOPENAI_API_KEY = 'k\"1'").unwrap();
        let (file, said) = run("\nhello\n9001\ncomputer\nMaison\n\non\n", &current);
        let file = file.unwrap();
        assert_eq!(file.options["port"], "9001");
        assert_eq!(file.options["listen"], "computer");
        assert_eq!(file.options["discovery"], "on");
        assert_eq!(file.options["tunnel"], "on");
        assert!(said.contains("[9000]") && said.contains("\"hello\" doesn't work"));
        // What it doesn't ask about stays, and the file reads back the same.
        assert_eq!(file.env["OPENAI_API_KEY"], "k\"1");
        assert_eq!(File::parse(&file.to_toml()).unwrap(), file);
    }

    #[test]
    fn nothing_is_kept_when_it_is_cut_short() {
        assert!(run("/data\n", &File::default()).0.is_err());
    }

    #[test]
    fn windows_paths_survive() {
        let mut f = File::default();
        f.options
            .insert("data-dir".into(), r"C:\Users\Zoé\Homy".into());
        assert_eq!(File::parse(&f.to_toml()).unwrap(), f);
    }
}
