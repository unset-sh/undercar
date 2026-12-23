//! What an agent sees without asking. A client runs `undercar hook` before each tool call and hands
//! over one JSON object. Most answers are empty.
use crate::{
    Result,
    codes::Code,
    connect::home,
    header::Header,
    links::{Index, Source, Trust},
    report::{LEAD, RULES, Role, count, lead, role},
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
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Notes shown for one file. `show` lists all of them.
const NOTES: usize = 3;
/// Files that one tool call can bring up. More than this is a listing, not reading.
const FILES: usize = 3;
/// Files of sessions that ended are deleted after this time.
const KEEP: Duration = Duration::from_secs(14 * 24 * 60 * 60);

/// Handoffs older than this are more likely forgotten than useful.
const HANDOFF_DAYS: u64 = 30;

fn hash(value: impl Hash) -> String {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// What one session has been told. One fact per line, because tool calls that run together all
/// append to it.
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

/// Whether a note says something that the code cannot show: a rule, a decision or planned work.
/// A description of code is wrong as soon as the code changes, so an agent has to ask for it.
fn binding(files: &Snapshot, path: &str) -> bool {
    let kind = Code::of_file(path).map(|c| c.kind);
    let kind = kind.is_some_and(|k| k == "120" || k.starts_with('5') || RULES.contains(&k));
    kind && role(files, path) == Role::Note
}

/// The rules, decisions and planned work about a file, without those that `seen` knows. Returns
/// a few lines and the notes in them. `None` if there is nothing to say.
fn about(
    files: &Snapshot,
    index: &Index,
    path: &str,
    seen: impl Fn(&str) -> bool,
) -> Option<(String, Vec<String>)> {
    // Opening a note is already reading it.
    if Code::of_file(path).is_some() {
        return None;
    }
    let mut notes: BTreeMap<&str, Vec<&crate::links::Link>> = BTreeMap::new();
    for link in index.to(path) {
        if binding(files, &link.from) && !seen(&link.from) {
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
    let mut told = Vec::new();
    for (from, links) in notes.iter().take(NOTES) {
        let text = files.text(from)?;
        let (h, _) = Header::parse(text).ok()?;
        let _ = write!(out, "- {} [{}] {}", h.ata, h.status, h.title);
        if let Some(lead) = lead(text, LEAD) {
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
        told.push((*from).to_owned());
    }
    if notes.len() > NOTES {
        let more = notes.len() - NOTES;
        let _ = writeln!(out, "{more} more: undercar show {path}");
    }
    Some((out, told))
}

/// The newest unfinished handoffs, which an agent wrote for the next one.
fn handoffs(files: &Snapshot) -> Option<String> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    let mut found = Vec::new();
    for (path, text) in files.texts() {
        let handoff = Code::of_file(path).is_some_and(|c| c.kind == "140");
        let Some((h, _)) = handoff.then(|| Header::parse(text).ok()).flatten() else {
            continue;
        };
        let open = matches!(h.status.as_str(), "current" | "proposed");
        // The id holds the time at which the note was created.
        let made = h.id.get_timestamp().map_or(0, |t| t.to_unix().0);
        let days = now.saturating_sub(made) / (24 * 60 * 60);
        if open && days <= HANDOFF_DAYS {
            found.push((made, days, path, text, h));
        }
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    if found.is_empty() {
        return None;
    }
    let mut out = "Unfinished work that an earlier agent handed over:\n".to_owned();
    for (_, days, path, text, h) in found.iter().take(2) {
        let age = match days {
            0 => "today".to_owned(),
            n => count(usize::try_from(*n).ok()?, "day") + " ago",
        };
        let lead = lead(text, 2 * LEAD).unwrap_or_default();
        let _ = writeln!(
            out,
            "- {} {} {lead} ({path}, {age}). Run undercar archive {} once it is done",
            h.ata, h.title, h.ata
        );
    }
    if found.len() > 2 {
        let _ = writeln!(out, "{} more in the notes of type 140", found.len() - 2);
    }
    Some(out)
}

/// All that an agent gets by itself when it opens a file. `None` if that is nothing.
pub fn package(files: &Snapshot, path: &str) -> Option<String> {
    if files.config.as_ref().is_some_and(|c| !c.file_open) {
        return None;
    }
    about(files, &Index::build(files), path, |_| false).map(|(text, _)| text)
}

fn before(input: &Value, cwd: &Path, root: &Path, session: &Session) -> Result<Option<String>> {
    // A subagent has not seen what its parent was told.
    let agent = input["agent_id"].as_str().unwrap_or_default();
    let seen = |path: &str| format!("seen {}", hash((agent, path)));
    let mut paths = named(&input["tool_input"], cwd, root);
    paths.retain(|p| !session.lines.contains(&seen(p)));
    paths.truncate(FILES);
    let first = session.lines.is_empty();
    // Without this, an agent cannot tell a silent hook from one that never ran.
    let on = seen("on");
    let new = !session.lines.contains(&on);
    if paths.is_empty() && !new {
        return Ok(None);
    }
    let files = Snapshot::worktree_in(root)?;
    if files.config.as_ref().is_some_and(|c| !c.file_open) {
        return Ok(None);
    }
    let index = Index::build(&files);
    let mut lines: BTreeSet<_> = paths.iter().map(|p| seen(p)).collect();
    // Nothing else marks a session whose first call names no file.
    lines.insert(on);
    let mut text = String::new();
    if new && files.config.is_some() {
        text += "Undercar is on.\n";
    }
    if first {
        text += &handoffs(&files).unwrap_or_default();
    }
    for path in &paths {
        let known = |note: &str| {
            let key = seen(note);
            session.lines.contains(&key) || lines.contains(&key)
        };
        if let Some((words, told)) = about(&files, &index, path, known) {
            text += &words;
            lines.extend(told.iter().map(|n| seen(n)));
        }
    }
    session.add(lines)?;
    Ok((!text.is_empty()).then_some(text))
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
        _ => None,
    };
    Ok(out.map(|v| v.to_string()))
}
