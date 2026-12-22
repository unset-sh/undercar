//! What an agent sees without asking. A client runs `undercar hook` before each tool call and at
//! the end of a turn, and hands over one JSON object. Most answers are empty.
use crate::{
    Result,
    codes::Code,
    connect::home,
    header::Header,
    links::{Index, Source, Trust},
    report::{self, Role, count, lead, role},
    snapshot::{self, Snapshot},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    fmt::Write as _,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::Write as _,
    path::{Path, PathBuf},
    time::Duration,
};

/// Notes shown for one file. `links` lists all of them.
const NOTES: usize = 3;
/// Files that one tool call can bring up. More than this is a listing, not reading.
const FILES: usize = 3;
/// Files of sessions that ended are deleted after this time.
const KEEP: Duration = Duration::from_secs(14 * 24 * 60 * 60);

fn hash(value: impl Hash) -> String {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// What one session has been told, and what was already wrong when it began. One fact per line,
/// because tool calls that run together all append to it.
struct Session {
    path: PathBuf,
    lines: HashSet<String>,
}

impl Session {
    fn open(id: &str, root: &Path) -> Result<Self> {
        let path = home()?.join("sessions").join(hash((id, root)));
        let raw = match fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("cannot read {}: {e}", path.display()).into()),
        };
        let lines = raw.lines().map(str::to_owned).collect();
        Ok(Self { path, lines })
    }

    fn add(&self, lines: impl IntoIterator<Item = String>) -> Result<()> {
        let folder = self.path.parent().ok_or("expected a folder")?;
        if !self.path.exists() {
            fs::create_dir_all(folder)?;
            for old in fs::read_dir(folder)?.flatten() {
                let age = old.metadata().and_then(|m| m.modified()).ok();
                if age.is_some_and(|t| t.elapsed().is_ok_and(|t| t > KEEP)) {
                    let _ = fs::remove_file(old.path());
                }
            }
        }
        let text: String = lines.into_iter().map(|l| l + "\n").collect();
        let mut file = fs::OpenOptions::new();
        let mut file = file.create(true).append(true).open(&self.path)?;
        Ok(file.write_all(text.as_bytes())?)
    }
}

/// The files that a tool call names and that exist here, as paths from the root.
fn named(input: &Value, cwd: &Path, root: &Path) -> Vec<String> {
    let fields = ["file_path", "relative_path", "notebook_path"];
    let mut words: Vec<&str> = fields.iter().filter_map(|f| input[f].as_str()).collect();
    if let Some(command) = input["command"].as_str() {
        if command.contains("*** Begin Patch") {
            let marks = ["*** Update File: ", "*** Delete File: "];
            let file = |l| marks.iter().find_map(|m| str::strip_prefix(l, m));
            words.extend(command.lines().filter_map(file).map(str::trim));
        } else {
            // Text after << is data, and may name any file.
            let command = command.split("<<").next().unwrap_or_default();
            let gap = |c: char| c.is_whitespace() || "'\"`;|&<>()".contains(c);
            words.extend(command.split(gap).filter(|w| !w.is_empty()));
        }
    }
    let mut out = Vec::new();
    for word in words {
        // Serena names files from the root, and a shell from its own folder.
        let found = [cwd.join(word), root.join(word)];
        let found = found.iter().find(|p| p.is_file());
        let Some(path) = found.and_then(|p| fs::canonicalize(p).ok()) else {
            continue;
        };
        if let Ok(path) = path.strip_prefix(root) {
            let path = path.to_string_lossy().replace('\\', "/");
            if !out.contains(&path) {
                out.push(path);
            }
        }
    }
    out
}

/// The notes that cite a file, in a few lines. `None` if there are none.
fn about(files: &Snapshot, index: &Index, path: &str) -> Option<String> {
    // Opening a note is already reading it.
    if Code::of_file(path).is_some() {
        return None;
    }
    let mut notes: BTreeMap<&str, Vec<&crate::links::Link>> = BTreeMap::new();
    for link in index.to(path) {
        if role(files, &link.from) == Role::Note {
            notes.entry(&link.from).or_default().push(link);
        }
    }
    if notes.is_empty() {
        return None;
    }
    let mut notes: Vec<_> = notes.into_iter().collect();
    // A note that links to a lot says little about this file.
    notes.sort_by_key(|(from, links)| (index.from(from).count() / links.len(), *from));
    let mut out = format!("{} about {path}:\n", count(notes.len(), "Undercar note"));
    for (from, links) in notes.iter().take(NOTES) {
        let text = files.text(from)?;
        let (h, _) = Header::parse(text).ok()?;
        let _ = write!(out, "- {} [{}] {}", h.ata, h.status, h.title);
        if let Some(lead) = lead(text) {
            let _ = write!(out, " {lead}");
        }
        let old = links
            .iter()
            .any(|l| matches!(l.trust, Trust::Changed | Trust::Gone));
        let old = if old {
            ", cites code that has changed since"
        } else {
            ""
        };
        let _ = writeln!(out, " ({from}{old})");
    }
    if notes.len() > NOTES {
        let more = notes.len() - NOTES;
        let _ = writeln!(out, "{more} more: undercar links {path}");
    }
    Some(out)
}

/// What is wrong now: a key that stays the same while lines move, the file, and the words.
fn wrong(files: &Snapshot, index: &Index) -> Vec<(String, Option<String>, String)> {
    let problems = report::problems(files, index).into_iter();
    let mut out: Vec<_> = problems
        .map(|p| (format!("known {}", hash(&p)), None, p))
        .collect();
    for (link, pin) in report::stale(index) {
        // Moved text still says the same, and `repin` can only follow it after a commit.
        if link.trust == Trust::Moved || role(files, &link.from) == Role::Record {
            continue;
        }
        let key = hash((
            &link.from,
            &pin.repo,
            &pin.commit,
            &pin.path,
            pin.lines,
            link.trust == Trust::Gone,
        ));
        let words = format!("{} {}", link.trust, report::cited(link));
        out.push((format!("known {key}"), Some(link.from.clone()), words));
    }
    out
}

fn version(files: &Snapshot, path: &str) -> String {
    format!("text {}", hash((path, files.text(path))))
}

fn before(input: &Value, cwd: &Path, root: &Path, session: &Session) -> Result<Option<String>> {
    // A subagent has not seen what its parent was told.
    let agent = input["agent_id"].as_str().unwrap_or_default();
    let seen = |path: &str| format!("seen {}", hash((agent, path)));
    let mut paths = named(&input["tool_input"], cwd, root);
    paths.retain(|p| !session.lines.contains(&seen(p)));
    paths.truncate(FILES);
    let first = session.lines.is_empty();
    if paths.is_empty() && !first {
        return Ok(None);
    }
    let files = Snapshot::worktree_in(root)?;
    let index = Index::build(&files);
    let mut lines: Vec<_> = paths.iter().map(|p| seen(p)).collect();
    if first {
        lines.push("began".into());
        lines.extend(wrong(&files, &index).into_iter().map(|(key, ..)| key));
        let citing: BTreeSet<_> = index.links.iter().map(|l| l.from.as_str()).collect();
        lines.extend(citing.into_iter().map(|p| version(&files, p)));
    }
    session.add(lines)?;
    let text: String = paths
        .iter()
        .filter_map(|p| about(&files, &index, p))
        .collect();
    Ok((!text.is_empty()).then_some(text))
}

/// What this session made wrong. Each thing is said once, so an agent can disagree and stop.
fn after(root: &Path, session: &Session) -> Result<Option<String>> {
    if session.lines.is_empty() {
        return Ok(None);
    }
    let files = Snapshot::worktree_in(root)?;
    let index = Index::build(&files);
    let mut new = wrong(&files, &index);
    new.retain(|(key, note, _)| {
        // Citations can only be renewed after a commit, so an edited note counts as handled.
        let same = |n: &String| session.lines.contains(&version(&files, n));
        !session.lines.contains(key) && note.as_ref().is_none_or(same)
    });
    if new.is_empty() {
        return Ok(None);
    }
    session.add(new.iter().map(|(key, ..)| key.clone()))?;
    let (notes, broken): (Vec<_>, Vec<_>) =
        new.into_iter().partition(|(_, note, _)| note.is_some());
    let mut out = String::new();
    if !broken.is_empty() {
        out += "Undercar found names or links that broke in this session:\n";
        for (.., words) in broken.iter().take(10) {
            let _ = writeln!(out, "- {words}");
        }
        if broken.len() > 10 {
            let _ = writeln!(out, "{} more: undercar check", broken.len() - 10);
        }
    }
    let mut by_note: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (_, note, words) in notes {
        by_note
            .entry(note.unwrap_or_default())
            .or_default()
            .push(words);
    }
    if !by_note.is_empty() {
        out += "These notes cite code that changed in this session. Update each one that is no longer true. The others can stay as they are.\n";
        for (note, words) in by_note.iter().take(10) {
            let _ = writeln!(out, "- {note}: {}", words.join("; "));
        }
        if by_note.len() > 10 {
            let _ = writeln!(out, "{} more: undercar check", by_note.len() - 10);
        }
    }
    Ok(Some(out))
}

/// Answers one event of Claude Code or Codex, which use the same fields. `None` says nothing.
pub fn answer(raw: &str) -> Result<Option<String>> {
    let input: Value = serde_json::from_str(raw).map_err(|_| "expected the JSON of a hook")?;
    let field = |key: &str| {
        let value = input[key].as_str().filter(|v| !v.is_empty());
        value.ok_or_else(|| format!("the hook input has no {key}"))
    };
    let (event, id, cwd) = (
        field("hook_event_name")?,
        field("session_id")?,
        Path::new(field("cwd")?),
    );
    let Ok(root) = snapshot::root(cwd) else {
        // An agent can work in a folder without Git.
        return Ok(None);
    };
    let session = Session::open(id, &root)?;
    let out = match event {
        "PreToolUse" if input["tool_target_is_remote"] == true => None,
        "PreToolUse" => before(&input, cwd, &root, &session)?.map(|text| {
            json!({ "hookSpecificOutput": { "hookEventName": event, "additionalContext": text } })
        }),
        // The agent is already continuing because of a hook.
        "Stop" if input["stop_hook_active"] == true => None,
        "Stop" => after(&root, &session)?.map(|text| json!({ "decision": "block", "reason": text })),
        _ => None,
    };
    Ok(out.map(|v| v.to_string()))
}
