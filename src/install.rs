//! `undercar install tools`: gets the programs that agents need and that are missing on this machine.
//! mise downloads them, at the versions and checksums of templates/install. It is fetched for
//! that and deleted afterwards. The programs are linked beside `undercar`, and nothing is replaced.
use crate::{Result, codes::Config, connect, tools};
use sha2::{Digest, Sha256};
use std::{
    fmt::Write,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const VERSIONS: &str = include_str!("templates/install/mise.toml");
const LOCK: &str = include_str!("templates/install/mise.lock");
/// The installer of mise holds the checksums of that version, so its own is enough.
const MISE: &str = "2026.12.15";
const MISE_SUM: &str = "b2a3af04fb22e1f0f299c92032f24980e8bfd34b0db96c295606dcfd2b0122d6";

struct Program {
    /// As `mise.toml` names it.
    name: &'static str,
    command: &'static str,
    what: &'static str,
}

/// What every repository needs, besides Git.
const ALWAYS: [Program; 5] = [
    Program {
        name: "ripgrep",
        command: "rg",
        what: "text search",
    },
    Program {
        name: "ast-grep",
        command: "ast-grep",
        what: "code search by shape",
    },
    Program {
        name: "github-cli",
        command: "gh",
        what: "issues, pull requests and CI on GitHub",
    },
    Program {
        name: "jq",
        command: "jq",
        what: "reading JSON",
    },
    Program {
        name: "prek",
        command: "prek",
        what: "runs hooks before a commit or push",
    },
];

const COVERAGE: Program = Program {
    name: "aqua:taiki-e/cargo-llvm-cov",
    command: "cargo-llvm-cov",
    what: "undercar trace in Rust",
};

enum State {
    Missing,
    /// Undercar installed another version.
    Old,
    Here(PathBuf),
}

struct Place {
    /// All that Undercar installs is in here.
    root: PathBuf,
}

impl Place {
    fn new() -> Result<Self> {
        let root = connect::home()?.join("tools");
        Ok(Self { root })
    }

    /// The folder for links: the one of `undercar`, because that is where a shell found it.
    fn links() -> Result<PathBuf> {
        let own = std::env::current_exe()?;
        let own = own.parent().unwrap_or(Path::new("/")).to_owned();
        let path = std::env::var_os("PATH").unwrap_or_default();
        if std::env::split_paths(&path).any(|p| p == own) {
            return Ok(own);
        }
        let home = std::env::home_dir().ok_or("cannot find a home folder")?;
        Ok(home.join(".local/bin"))
    }

    fn is_ours(&self, link: &Path) -> bool {
        fs::read_link(link).is_ok_and(|to| to.starts_with(&self.root))
    }

    fn state(&self, program: &Program) -> State {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut all: Vec<_> = std::env::split_paths(&path).collect();
        all.extend(Self::links());
        let mut all = all.into_iter().map(|p| p.join(program.command));
        let Some(found) = all.find(|p| p.is_file()) else {
            return State::Missing;
        };
        let current = |p: &Path| {
            fs::read_link(p).is_ok_and(|to| {
                let mut parts = to.components();
                parts.any(|c| c.as_os_str() == version(program.name).as_str())
            })
        };
        match self.is_ours(&found) && !current(&found) {
            true => State::Old,
            false => State::Here(found),
        }
    }

    fn mise(&self, program: &Path) -> Command {
        let mut mise = Command::new(program);
        mise.current_dir(&self.root);
        // Nothing of a mise that the person uses is read or changed.
        for (key, folder) in [
            ("MISE_DATA_DIR", "data"),
            ("MISE_CONFIG_DIR", "config"),
            ("MISE_CACHE_DIR", "cache"),
            ("MISE_STATE_DIR", "state"),
            ("MISE_TRUSTED_CONFIG_PATHS", ""),
        ] {
            mise.env(key, self.root.join(folder));
        }
        mise.env(
            "MISE_CEILING_PATHS",
            self.root.parent().unwrap_or(&self.root),
        );
        mise.env("MISE_YES", "1");
        mise
    }

    /// Fetches mise into a folder that is deleted afterwards.
    fn fetch(&self) -> Result<(tempfile::TempDir, PathBuf)> {
        let folder = tempfile::tempdir()?;
        let script = folder.path().join("install.sh");
        let url = format!("https://github.com/jdx/mise/releases/download/v{MISE}/install.sh");
        let mut curl = Command::new("curl");
        curl.args(["-fsSL", "--proto", "=https", "-o"]);
        done(curl.arg(&script).arg(url), "download mise")?;
        let sum = Sha256::digest(fs::read(&script)?);
        let sum: String = sum.iter().map(|b| format!("{b:02x}")).collect();
        if sum != MISE_SUM {
            return Err("the installer of mise is not the one that was checked".into());
        }
        let program = folder.path().join("mise");
        let mut install = Command::new("sh");
        install.arg(&script).env("MISE_INSTALL_PATH", &program);
        install.env("MISE_VERSION", format!("v{MISE}"));
        install
            .env("MISE_INSTALL_FROM_GITHUB", "1")
            .env("MISE_QUIET", "1");
        done(&mut install, "install mise")?;
        Ok((folder, program))
    }
}

/// Runs a program, and gives what it printed only if it failed.
fn done(command: &mut Command, what: &str) -> Result<String> {
    let out = command.output();
    let out = out.map_err(|e| format!("cannot {what}: {e}"))?;
    if !out.status.success() {
        let error = String::from_utf8_lossy(&out.stderr);
        let lines: Vec<_> = error
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.contains("\r"))
            .collect();
        let last = lines[lines.len().saturating_sub(5)..].join("\n");
        return Err(format!("cannot {what}: {last}").into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

#[cfg(unix)]
fn link_to(program: &str, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(program, link)
}

#[cfg(not(unix))]
fn link_to(_: &str, _: &Path) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

fn version(name: &str) -> String {
    let all = VERSIONS.parse::<toml_edit::DocumentMut>();
    let all = all.expect("mise.toml is part of Undercar");
    all["tools"][name].as_str().unwrap_or_default().to_owned()
}

fn wanted(config: Option<&Config>) -> Vec<Program> {
    let mut all = Vec::from(ALWAYS);
    let trace = tools::find("trace").zip(config);
    let languages = trace.and_then(|(tool, config)| tool.chosen(config));
    if languages.is_some_and(|l| l.iter().any(|l| l == "rust")) {
        all.push(COVERAGE);
    }
    all
}

/// Lists what is missing. `None` if nothing is.
pub fn missing(config: Option<&Config>) -> Result<Option<String>> {
    let place = Place::new()?;
    let mut out = String::new();
    for program in wanted(config) {
        let old = match place.state(&program) {
            State::Here(_) => continue,
            State::Missing => "",
            State::Old => ", in place of an older version",
        };
        let (name, version) = (program.command, version(program.name));
        let _ = writeln!(out, "  {name} {version}: {}{old}", program.what);
    }
    Ok((!out.is_empty()).then_some(out))
}

/// Everything that is wanted, with where it is.
pub fn list(config: Option<&Config>) -> Result<String> {
    let place = Place::new()?;
    let mut out = String::new();
    for program in wanted(config) {
        if let State::Here(path) = place.state(&program) {
            let _ = writeln!(out, "  {} is here: {}", program.command, path.display());
        }
    }
    if let Some(missing) = missing(config)? {
        let _ = write!(
            out,
            "\nmissing:\n{missing}\nThey come from GitHub and are linked in {}\n",
            Place::links()?.display()
        );
    }
    Ok(out)
}

pub fn install(config: Option<&Config>) -> Result<String> {
    let place = Place::new()?;
    let mut all = wanted(config);
    all.retain(|p| !matches!(place.state(p), State::Here(_)));
    if cfg!(not(unix)) {
        return Err(
            "undercar install tools works on macOS and Linux. Install these by hand".into(),
        );
    }
    if all.is_empty() {
        return Ok("Everything is here already.\n".into());
    }
    fs::create_dir_all(&place.root)?;
    fs::write(place.root.join("mise.toml"), VERSIONS)?;
    fs::write(place.root.join("mise.lock"), LOCK)?;
    let (_folder, mise) = place.fetch()?;
    let names = all.iter().map(|p| p.name);
    let mut install = place.mise(&mise);
    install.args(["install", "--locked"]).args(names);
    done(&mut install, "install these programs")?;

    let links = Place::links()?;
    fs::create_dir_all(&links)?;
    let mut out = String::new();
    for program in &all {
        let mut which = place.mise(&mise);
        let from = done(which.args(["which", program.command]), "find a program")?;
        let link = links.join(program.command);
        if place.is_ours(&link) {
            fs::remove_file(&link)?;
        }
        link_to(&from, &link).map_err(|e| format!("cannot link {}: {e}", link.display()))?;
        let version = version(program.name);
        let _ = writeln!(
            out,
            "installed {} {version}: {}",
            program.command,
            link.display()
        );
    }
    let _ = fs::remove_dir_all(place.root.join("cache"));
    let path = std::env::var_os("PATH").unwrap_or_default();
    if !std::env::split_paths(&path).any(|p| p == links) {
        let _ = writeln!(
            out,
            "\n{} is not on the PATH. Add it there, or agents will not find these",
            links.display()
        );
    }
    Ok(out)
}

/// The links and the folder that `install` added.
fn ours() -> Result<Vec<PathBuf>> {
    let place = Place::new()?;
    let folder = Place::links()?;
    let links = ALWAYS.iter().chain([&COVERAGE]);
    let mut all: Vec<_> = links.map(|p| folder.join(p.command)).collect();
    all.retain(|link| place.is_ours(link));
    all.extend(place.root.exists().then_some(place.root));
    Ok(all)
}

pub fn any() -> Result<bool> {
    Ok(!ours()?.is_empty())
}

/// What `remove` takes out.
pub fn installed() -> Result<String> {
    let mut out = String::new();
    for path in ours()? {
        let _ = writeln!(out, "  {}", path.display());
    }
    Ok(match out.is_empty() {
        true => "Undercar has installed nothing here.\n".into(),
        false => format!("installed by Undercar:\n{out}"),
    })
}

/// Takes out what `install` added, and nothing else.
pub fn remove() -> Result<String> {
    let mut out = String::new();
    for path in ours()? {
        match path.is_symlink() {
            true => fs::remove_file(&path)?,
            false => fs::remove_dir_all(&path)?,
        }
        let _ = writeln!(out, "removed {}", path.display());
    }
    Ok(out)
}
