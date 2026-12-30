//! What agents did with Undercar, one CSV file per session. It names files, notes, tools and
//! programs. Code, prompts, whole commands and output stay out.
use crate::{Result, connect::home, snapshot::Here};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

/// Files of sessions that ended are deleted after this time.
const KEEP: Duration = Duration::from_secs(90 * 24 * 60 * 60);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Event {
    /// The first task or tool call of a session. `tool` is the client.
    Start,
    /// A tool was about to read `target`.
    Open,
    /// A tool was about to change `target`.
    Change,
    /// Something else than the agent wrote `target`, such as a merge, a build or a sync of the notes.
    Renewed,
    /// A shell command. `target` holds the names of its programs.
    Run,
    /// The agent was shown the note `target`, because of the file in `detail`.
    Shown,
    /// The agent was shown the closest tests of the file `target`, or what the note in `detail`
    /// says about the test `target`.
    Hint,
    /// The agent was about to change the function `detail` of `target`.
    Function,
    /// The agent called Undercar itself. `tool` is the call.
    Call,
    /// A test that names the rule `target` ran, or should have. `detail` names the test.
    /// `tool` stands for the version of what the rule names.
    Rule,
    /// The agent wanted to finish. `result` says whether it was held back, `detail` stands for the
    /// version of the files.
    Finish,
    /// Undercar began to send the log to where the logs are collected.
    Share,
    /// The agent heard that `target` also changed on another branch, or conflicts with the main one.
    Elsewhere,
    /// Undercar began to fetch the branches of others.
    Fetch,
    /// How often something happened in the session so far. `tool` says what, `result` how often.
    Count,
    /// Tokens that the model `tool` used in the session so far. `result` holds the numbers, and
    /// `agent` is `helpers` for all subagents together.
    Used,
    /// Undercar gave the agent a text without being asked. `result` is its length in characters.
    Told,
    /// The branch `target` was checked out when the agent pushed or was done.
    Branch,
    /// The agent saved what a person corrected in the guidance `target`. `result` says how many
    /// corrections it holds now.
    Lesson,
    /// A command of the session ran a script that only the runbook `target` says to run.
    Followed,
    /// The skill `target` of this repository was loaded.
    Skill,
    /// What there was to see on the main branch and in the notes. `detail` holds the commits.
    Seen,
    /// The agent saved the note `target`. `detail` stands for its words, so that it is no news to
    /// this agent later.
    Saved,
    /// The agent wrote the file `target`, which did not exist. It has not seen any note about it.
    New,
    /// The agent was asked to save what broke its change, after a helper had looked at it.
    Asked,
    /// The agent was asked for a second look at its repairs. `result` is how many lines changed.
    Unreviewed,
    /// The agent was reminded of the rule or finding `target` when it committed.
    Reminded,
    /// The agent was asked to write down the need behind the branch `target`.
    Unrecorded,
    /// The agent heard that a command ran no test. `detail` stands for the command.
    Untested,
    /// The agent heard that the built file `target` is older than its source. `detail` stands for
    /// the build.
    Outdated,
    /// Undercar could not do its work. `detail` says why.
    Failed,
    /// Written by a newer Undercar.
    #[default]
    #[serde(other)]
    Other,
}

/// One line. Every line names its session and repository, so files can simply be joined.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Row {
    /// In UTC, to the millisecond.
    pub time: String,
    pub session: String,
    pub repository: String,
    /// What `HEAD` was.
    pub commit: String,
    /// Empty for the main agent, or the id of a subagent.
    pub agent: String,
    pub event: Event,
    pub tool: String,
    pub target: String,
    pub result: String,
    /// How long Undercar took.
    pub ms: Option<u64>,
    pub detail: String,
}

impl Row {
    /// How long before this time it was written. `None` if it was written after it.
    pub fn before(&self, time: SystemTime) -> Option<Duration> {
        let then = self.time.parse::<jiff::Timestamp>().ok()?;
        let time = jiff::Timestamp::try_from(time).ok()?;
        Duration::try_from(time.duration_since(then)).ok()
    }

    /// The file that the agent opened, changed or was told about.
    pub fn file(&self) -> Option<&str> {
        let file = matches!(self.event, Event::Open | Event::Change | Event::Shown);
        file.then_some(&self.target)
    }
}

pub fn ms(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

pub fn folder() -> Result<PathBuf> {
    Ok(home()?.join("log"))
}

/// The logs on this machine.
pub fn files(folder: &Path) -> Vec<PathBuf> {
    let all = fs::read_dir(folder).into_iter().flatten().flatten();
    let all = all.map(|e| e.path());
    let mut all: Vec<_> = all
        .filter(|p| p.extension().is_some_and(|e| e == "csv"))
        .collect();
    all.sort();
    all
}

/// The rows of one file. A line that cannot be read is left out and counted.
pub fn parse(raw: &str) -> (Vec<Row>, usize) {
    let mut bad = 0;
    let mut lines = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(raw.as_bytes());
    let rows = lines.deserialize().filter_map(|row| {
        bad += usize::from(row.is_err());
        row.ok()
    });
    let rows = rows.collect();
    (rows, bad)
}

pub fn write(rows: &[Row], header: bool) -> Result<String> {
    let mut out = csv::WriterBuilder::new()
        .has_headers(header)
        .from_writer(Vec::new());
    for row in rows {
        out.serialize(row)?;
    }
    Ok(String::from_utf8(out.into_inner()?)?)
}

/// The file of a session in one checkout.
pub fn name(session: &str, root: &Path) -> String {
    let mut hasher = DefaultHasher::new();
    (session, root).hash(&mut hasher);
    let plain = |c: &char| c.is_ascii_alphanumeric() || *c == '-';
    let start: String = session.chars().filter(plain).take(40).collect();
    format!("{start}-{:016x}.csv", hasher.finish())
}

/// The log of one session in one checkout.
pub struct Log {
    pub here: Here,
    /// What was in it when it was opened.
    pub rows: Vec<Row>,
    session: String,
    path: PathBuf,
    /// Held until this call is written down.
    turn: std::cell::OnceCell<fs::File>,
}

impl Log {
    pub fn open(session: &str, here: Here) -> Result<Self> {
        let path = folder()?.join(name(session, &here.root));
        let raw = match fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("cannot read {}: {e}", path.display()).into()),
        };
        Ok(Self {
            here,
            rows: parse(&raw).0,
            session: session.into(),
            path,
            turn: std::cell::OnceCell::new(),
        })
    }

    /// Waits for calls that run at the same time, and returns what is in the log then. Without
    /// this, each of them would show the same note.
    pub fn turn(&self) -> Result<Vec<Row>> {
        if !self.path.exists() {
            create(&self.path)?;
        }
        // Not the log itself, because some systems let nobody write to a locked file.
        let file = fs::File::create(self.path.with_extension("lock"))?;
        // Where a file cannot be locked, a note that comes twice is better than none.
        let _ = file.lock();
        let _ = self.turn.set(file);
        Ok(parse(&fs::read_to_string(&self.path)?).0)
    }

    pub fn session(&self) -> &str {
        &self.session
    }

    /// Whether the hook has not run in this session yet.
    pub fn starts(&self) -> bool {
        !self.rows.iter().any(|r| r.event == Event::Start)
    }

    pub fn row(&self, event: Event) -> Row {
        Row {
            time: format!("{:.3}", jiff::Timestamp::now()),
            session: self.session.clone(),
            repository: self.here.name.clone(),
            commit: self.here.commit.clone(),
            event,
            ..Row::default()
        }
    }

    /// Tool calls that run together all append to the same file.
    pub fn add(&self, rows: &[Row]) -> Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        // A line break in a name would cut a line in two for everything that reads by line.
        let flat = |s: &String| s.replace(char::is_control, " ");
        let rows = rows.iter().cloned();
        let rows: Vec<_> = rows
            .map(|r| Row {
                target: flat(&r.target),
                tool: flat(&r.tool),
                detail: flat(&r.detail),
                ..r
            })
            .collect();
        if !self.path.exists() {
            create(&self.path)?;
        }
        let mut file = fs::OpenOptions::new().append(true).open(&self.path)?;
        Ok(file.write_all(write(&rows, false)?.as_bytes())?)
    }

    pub fn failed(&self, tool: &str, why: &str, start: Instant) -> Result<()> {
        self.add(&[Row {
            tool: tool.into(),
            detail: why.lines().next().unwrap_or_default().into(),
            ms: Some(ms(start)),
            ..self.row(Event::Failed)
        }])
    }
}

/// Creates a file that already has its header, and deletes old ones.
fn create(path: &Path) -> Result<()> {
    let folder = path.parent().ok_or("expected a folder")?;
    fs::create_dir_all(folder)?;
    for old in fs::read_dir(folder)?.flatten() {
        let age = old.metadata().and_then(|m| m.modified()).ok();
        if age.is_some_and(|t| t.elapsed().is_ok_and(|t| t > KEEP)) {
            let _ = fs::remove_file(old.path());
        }
    }
    let text = write(&[Row::default()], true)?;
    let header = text.lines().next().unwrap_or_default();
    // Only this person can read a temporary file, and it keeps that when it moves.
    let mut new = tempfile::NamedTempFile::new_in(folder)?;
    writeln!(new, "{header}")?;
    match new.persist_noclobber(path) {
        Err(e) if e.error.kind() != std::io::ErrorKind::AlreadyExists => Err(e.error.into()),
        // Another tool call was faster.
        _ => Ok(()),
    }
}

/// The session of the agent that started this program, if one did.
pub fn session() -> Option<String> {
    let names = ["CLAUDE_CODE_SESSION_ID", "CODEX_THREAD_ID"];
    let mut ids = names.iter().filter_map(|n| std::env::var(n).ok());
    ids.find(|id| !id.is_empty())
}

/// Writes down that an agent called Undercar. What a person runs is not logged. This never
/// fails, because the answer matters more than the log.
pub fn call(tool: &str, target: &str, start: Instant, result: std::result::Result<&str, &str>) {
    let Some(session) = session() else { return };
    let Ok(here) = crate::snapshot::here(Path::new(".")) else {
        return;
    };
    // A target can also be words that the agent chose, which stay out.
    let file = target.split([':', '#', '@']).next().unwrap_or_default();
    // The name of a guide or skill is known to be one once it was answered.
    let guide = matches!(tool, "guide" | "skill") && result.is_ok();
    let known =
        guide || crate::codes::Code::parse(target).is_some() || here.root.join(file).is_file();
    let target = if known { target } else { "" };
    let Ok(log) = Log::open(&session, here) else {
        return;
    };
    let _ = match result {
        Err(why) => log.failed(tool, why, start),
        Ok(result) => log.add(&[Row {
            tool: tool.into(),
            target: target.into(),
            result: result.into(),
            ms: Some(ms(start)),
            ..log.row(Event::Call)
        }]),
    };
}

/// Writes down which notes and corrections the agent saved. Like `call`, it never fails.
pub fn saved(root: &Path, done: &crate::branch::Report) {
    let Some(session) = session() else { return };
    let Ok(here) = crate::snapshot::here(root) else {
        return;
    };
    let Ok(log) = Log::open(&session, here) else {
        return;
    };
    let notes = done.saved.iter().map(|(path, words)| Row {
        target: path.clone(),
        detail: words.clone(),
        ..log.row(Event::Saved)
    });
    let rows = done.lessons.iter().map(|(path, times)| Row {
        target: path.clone(),
        result: times.to_string(),
        ..log.row(Event::Lesson)
    });
    let _ = log.add(&notes.chain(rows).collect::<Vec<_>>());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_version_and_a_cut_off_line_do_not_stop_it() {
        let raw = "time,session,event,target,new\nt,s,judged,\"a,b\",x\nt,s,open\n";
        let (rows, bad) = parse(raw);
        assert_eq!((rows.len(), bad), (1, 1));
        assert_eq!((rows[0].event, &*rows[0].target), (Event::Other, "a,b"));
        assert_eq!(parse(&write(&rows, true).unwrap()).0.len(), 1);
    }
}
