//! What `undercar sync` sends and fetches. `.undercar.toml` chooses for everyone, and the Git
//! settings of one machine can only take something away.
use crate::{
    Result,
    branch::Notes,
    codes::Config,
    connect,
    import::Person,
    share,
    snapshot::{self, Snapshot},
};
use std::{fmt::Write, fs, io::IsTerminal, path::Path, time::Duration};

/// In the order in which they are synced. Logs name notes, so they come last.
pub const PARTS: [&str; 4] = ["notes", "repos", "github", "logs"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mode {
    Off,
    Fetch,
    Both,
}

impl Mode {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "off" => Some(Self::Off),
            "fetch" => Some(Self::Fetch),
            "both" => Some(Self::Both),
            _ => None,
        }
    }
}

/// What this machine may do with a part: what the repository says, or less.
pub fn mode(root: &Path, config: Option<&Config>, part: &str) -> Result<Mode> {
    let all = config.and_then(|c| c.sync.get(part).copied());
    let all = all.unwrap_or(match part {
        "notes" | "logs" => Mode::Both,
        _ => Mode::Fetch,
    });
    // A misspelled setting would leave sending on, though someone switched it off.
    let names = snapshot::settings(root, "undercar")?;
    let known = |name: &String| {
        format!("undercar.{name}").eq_ignore_ascii_case(share::AGREED)
            || PARTS
                .iter()
                .any(|p| name.eq_ignore_ascii_case(&format!("sync.{p}")))
    };
    if let Some(name) = names.iter().find(|n| !known(n)) {
        let parts = PARTS.map(|p| format!("undercar.sync.{p}")).join(", ");
        return Err(format!(
            "this Undercar does not know the Git setting undercar.{name}. It knows {parts}"
        )
        .into());
    }
    let key = format!("undercar.sync.{part}");
    let set = |n: &String| n.eq_ignore_ascii_case(&format!("sync.{part}"));
    if !names.iter().any(set) {
        return Ok(all);
    }
    // One without a value says nothing that can be followed.
    let own = snapshot::setting(root, &key)?;
    let own = own.and_then(|own| Mode::parse(&own));
    let own = own.ok_or_else(|| format!("the Git setting {key} must be off, fetch or both"))?;
    Ok(all.min(own))
}

/// How a person called `undercar sync`.
pub struct Call {
    /// None means every part that is on.
    pub parts: Vec<String>,
    pub fetch: bool,
    pub dry: bool,
    /// Agrees to share logs, where nobody can answer.
    pub yes: bool,
}

impl Call {
    fn mode(&self, root: &Path, config: Option<&Config>, part: &str) -> Result<Mode> {
        let named = self.parts.iter().any(|p| p == part);
        if !self.parts.is_empty() && !named {
            return Ok(Mode::Off);
        }
        let mode = mode(root, config, part)?;
        // Naming a part fetches it once, but never sends what may not be sent.
        let mode = if named { mode.max(Mode::Fetch) } else { mode };
        Ok(if self.fetch {
            mode.min(Mode::Fetch)
        } else {
            mode
        })
    }

    /// Whether logs may leave this machine. Asks once, and keeps the answer.
    fn agrees(&self, root: &Path, place: &str) -> Result<bool> {
        let known = snapshot::setting(root, share::AGREED)?;
        let there = connect::shown(root, place, true);
        if known.as_deref() == Some(&there) {
            return Ok(true);
        }
        if self.yes {
            share::answer(root, &there)?;
            return Ok(true);
        }
        let refused = known.as_deref() == Some(share::NO);
        let named = !self.parts.is_empty();
        let person = match std::io::stdout().is_terminal() && (!refused || named) {
            true => Person::new().ok(),
            false => None,
        };
        let Some(mut person) = person else {
            println!(
                "{}",
                match refused {
                    true => "no log was sent, as you chose. undercar sync logs asks again",
                    false =>
                        "no log was sent, because nobody agreed to it here. A person agrees with undercar sync logs at a terminal, a script with undercar sync logs --yes",
                }
            );
            return Ok(false);
        };
        person.show(&format!(
            "\nLogs of agents' sessions here can go to {there}, branch undercar/logs. Whoever can read that repository can read them. They name files, notes, programs and models, and hold no code, prompts or output. undercar sync logs --dry-run lists them."
        ))?;
        let yes = person.agrees("Share them from now on?")?;
        share::answer(root, if yes { &there } else { share::NO })?;
        Ok(yes)
    }

    /// Returns whether all of it worked.
    pub fn run(&self, wait: Duration) -> Result<bool> {
        let root = snapshot::root(Path::new("."))?;
        let raw = fs::read_to_string(root.join(".undercar.toml")).ok();
        let config = raw.map(|r| Config::parse(&r)).transpose()?;
        let config = config.as_ref();
        let named = |part: &str| self.parts.iter().any(|p| p == part);
        let modes = PARTS.map(|part| self.mode(&root, config, part));
        let [notes, repos, github, logs] = modes;
        let (notes, repos, github, logs) = (notes?, repos?, github?, logs?);
        let (repos, github) = (repos > Mode::Off, github > Mode::Off);
        if self.dry {
            print!(
                "{}",
                self.plan(&root, config, notes, (repos, github), logs)?
            );
            return Ok(true);
        }

        let mut good = true;
        let own = config.filter(|c| c.branch.is_some());
        if let Some(config) = own.filter(|_| notes > Mode::Off) {
            let mut there = Notes::new(&root, config)?;
            there.send &= notes == Mode::Both;
            let done = there.sync(wait)?;
            print!("{}", done.text);
            good = done.good;
        } else if named("notes") {
            println!("the notes here are part of the code, so there is nothing to sync");
        } else if let Some(config) = own
            && self.parts.is_empty()
            && !root.join(&config.notes).join("CODES.md").is_file()
        {
            println!(
                "the notes are not here, and this did not fetch them, because that is off. undercar sync notes does"
            );
        }
        if repos || github {
            let (text, all) = connect::sync(&Snapshot::worktree()?, repos, github)?;
            print!("{text}");
            good &= all;
        }
        if logs > Mode::Off {
            // Only a committed place counts, because an agent can edit the file.
            let Some(place) = share::place(&root)? else {
                if named("logs") {
                    println!(
                        "logs stay on this machine, because .undercar.toml names no place under [log]"
                    );
                }
                return Ok(good);
            };
            let send = logs == Mode::Both && self.agrees(&root, &place)?;
            print!("{}", share::sync(&root, &place, send)?);
        }
        Ok(good)
    }

    /// What a run would do, from what is on this machine. Asks no server.
    fn plan(
        &self,
        root: &Path,
        config: Option<&Config>,
        notes: Mode,
        (repos, github): (bool, bool),
        logs: Mode,
    ) -> Result<String> {
        let mut out =
            "Nothing was sent or fetched. Without --dry-run this would happen:\n".to_owned();
        let empty = out.len();
        let own = config.filter(|c| c.branch.is_some());
        if let Some(config) = own.filter(|_| notes > Mode::Off) {
            let there = Notes::new(root, config)?;
            let prefix = config.branch.as_deref().unwrap_or_default();
            let origin = Snapshot::worktree()?.has_origin();
            if origin {
                let from = connect::shown(root, "origin", false);
                let _ = writeln!(
                    out,
                    "notes: fetch {prefix}/notes and {prefix}/rules from {from}"
                );
            }
            let files = there.unsent()?;
            if !files.is_empty() {
                let place = connect::shown(root, "origin", true);
                let _ = match origin && there.send && notes == Mode::Both {
                    true => writeln!(out, "notes: send to {place}, branch {prefix}/notes:"),
                    false => writeln!(out, "notes: keep on this machine only:"),
                };
                for file in files {
                    let _ = writeln!(out, "  {file}");
                }
            }
        }
        if repos || github {
            out += &connect::plan(&Snapshot::worktree()?, repos, github)?;
        }
        if logs > Mode::Off
            && let Some(place) = share::place(root)?
        {
            let known = snapshot::setting(root, share::AGREED)?;
            let when = match (logs, known.as_deref()) {
                (Mode::Both, Some(p)) if p == connect::shown(root, &place, true) => "send",
                (Mode::Both, Some(share::NO)) => "keep here, as you chose, instead of sending",
                (Mode::Both, _) => "send, once a person agrees,",
                _ => "keep here instead of sending",
            };
            out += &share::plan(root, &place, when)?;
        }
        if out.len() == empty {
            out += "nothing\n";
        }
        Ok(out)
    }
}
