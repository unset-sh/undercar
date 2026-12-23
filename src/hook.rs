//! What an agent sees without asking. A client runs `undercar hook` before each tool call and hands
//! over one JSON object. Most answers are empty.
use crate::{
    Result,
    branch::Notes,
    codes::{Code, Config},
    header::Header,
    history,
    links::{Index, Source, Trust},
    log::{Event, Log, Row},
    report::{LEAD, Role, count, lead, role},
    share::{EVERY, start},
    snapshot::{self, Snapshot},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    fmt::Write as _,
    fs,
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// The types of a rule: specification, invariant and standard. A pattern is only advice.
const RULES: [&str; 3] = ["210", "220", "230"];
/// Notes shown for one file. `links` lists all of them.
const NOTES: usize = 3;
/// Files that one tool call can bring up. More than this is a listing, not reading.
const FILES: usize = 3;
/// How long the first tool call of a session may wait for the notes.
const ARRIVE: Duration = Duration::from_secs(10);

/// Handoffs older than this are more likely forgotten than useful.
const HANDOFF_DAYS: u64 = 30;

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
pub(crate) fn binding(files: &Snapshot, path: &str) -> bool {
    let kind = Code::of_file(path).map(|c| c.kind);
    let kind = kind.is_some_and(|k| k == "120" || k.starts_with('5') || RULES.contains(&k));
    kind && role(files, path) == Role::Note
}

/// The rules, decisions and planned work about a file, without those that `seen` knows. Returns
/// a few lines, and the notes in them with whether each is out of date. `None` if there is
/// nothing to say.
fn about(
    files: &Snapshot,
    index: &Index,
    path: &str,
    seen: impl Fn(&str) -> bool,
) -> Option<(String, Vec<(String, bool)>)> {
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
        let approved = files.notes.as_ref().and_then(|n| n.proposed.get(*from));
        let status = match approved {
            Some(true) => "changed here, not approved yet",
            Some(false) => "proposed, not approved yet",
            None => &h.status,
        };
        let _ = write!(out, "- {} [{status}] {}", h.ata, h.title);
        if let Some(lead) = lead(text, LEAD) {
            let _ = write!(out, " {lead}");
        }
        let old = links
            .iter()
            .any(|l| matches!(l.trust, Trust::Changed | Trust::Gone));
        let words = if old {
            ", cites code that has changed since"
        } else {
            ""
        };
        let newer = history::newer(files, from).map_or(String::new(), |day| {
            format!(
                ", changed on {day}, later than this code: undercar read {} --history",
                h.ata
            )
        });
        let _ = writeln!(out, " ({from}{words}{newer})");
        told.push(((*from).to_owned(), old));
    }
    if notes.len() > NOTES {
        let more = notes.len() - NOTES;
        let _ = writeln!(out, "{more} more: undercar links {path}");
    }
    Some((out, told))
}

/// The newest unfinished handoffs, which an agent wrote for the next one.
fn handoffs(files: &Snapshot) -> Option<(String, Vec<String>)> {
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
        let _ = writeln!(out, "- {} {} {lead} ({path}, {age})", h.ata, h.title);
    }
    if found.len() > 2 {
        let _ = writeln!(out, "{} more in the notes of type 140", found.len() - 2);
    }
    let told = found.iter().take(2).map(|f| f.2.to_owned()).collect();
    Some((out, told))
}

/// Whether a tool changes the files that it names. A shell command may, and is not counted.
fn changes(tool: &str) -> bool {
    let own = ["Edit", "Write", "NotebookEdit", "apply_patch"];
    let serena = ["replace", "insert", "rename", "create", "delete"];
    own.contains(&tool) || tool.starts_with("mcp__") && serena.iter().any(|w| tool.contains(w))
}

/// The programs that a shell command starts. Only names of programs that are installed here
/// count, so no other word of the command ends up in the log.
fn programs(command: &str) -> Vec<&str> {
    let command = command.split("<<").next().unwrap_or_default();
    let mut out = Vec::new();
    for part in command.split(['|', ';', '&', '\n', '(', ')']) {
        // Variables can come first, as in A=1 cargo test.
        let mut words = part.split_whitespace();
        let Some(word) = words.find(|w| !w.contains('=')) else {
            continue;
        };
        if !word.contains(['/', '\\']) && !out.contains(&word) && crate::tools::on_path(word) {
            out.push(word);
        }
    }
    out
}

/// Files that changed since their last line in the log. A shell command can change a file in any
/// way, so only the disk tells. It does not tell who did it.
fn changed_on_disk(log: &Log) -> Vec<Row> {
    let last: BTreeMap<_, _> = log
        .rows
        .iter()
        .filter_map(|r| Some((r.file()?, r)))
        .collect();
    let later = |(path, row): &(&str, &Row)| {
        let time = fs::metadata(log.here.root.join(path)).and_then(|m| m.modified());
        let after = time.ok().and_then(|time| row.before(time));
        // A tool that was logged as changing the file did so a moment after its line.
        let own = Duration::from_secs(if row.event == Event::Change { 60 } else { 0 });
        after.is_some_and(|after| after > own)
    };
    let rows = last.into_iter().filter(later);
    rows.map(|(path, row)| Row {
        agent: row.agent.clone(),
        target: path.into(),
        detail: "seen on disk".into(),
        ..log.row(Event::Change)
    })
    .collect()
}

/// What to say before a tool runs, and what to write down about it.
fn before(input: &Value, cwd: &Path, log: &Log) -> Result<(Option<String>, Vec<Row>)> {
    // A subagent has not seen what its parent was told.
    let agent = input["agent_id"].as_str().unwrap_or_default();
    let tool = input["tool_name"].as_str().unwrap_or_default();
    let row = |event, target: &str| Row {
        agent: agent.into(),
        tool: tool.into(),
        target: target.into(),
        ..log.row(event)
    };
    let mine = log.rows.iter().filter(|r| r.agent == agent);
    let seen: HashSet<&str> = mine.filter_map(Row::file).collect();
    let paths = named(&input["tool_input"], cwd, &log.here.root);
    let new = paths.iter().filter(|p| !seen.contains(p.as_str()));
    let new: Vec<_> = new.take(FILES).collect();
    let mut rows = changed_on_disk(log);
    let first = log.starts();
    if first {
        // Each client keeps its sessions in a folder of its own.
        let client = match input["transcript_path"].as_str().unwrap_or_default() {
            p if p.contains(".codex") => "codex",
            p if p.contains(".claude") => "claude",
            _ => "",
        };
        rows.push(Row {
            tool: client.into(),
            detail: format!("undercar {}", env!("CARGO_PKG_VERSION")),
            ..row(Event::Start, "")
        });
    }
    let command = input["tool_input"]["command"].as_str();
    if let Some(command) = command.filter(|c| !c.contains("*** Begin Patch")) {
        rows.push(row(Event::Run, &programs(command).join(" ")));
    }
    let event = match changes(tool) {
        true => Event::Change,
        false => Event::Open,
    };
    // A file beyond the first few does not count as seen, so it can still bring up its notes.
    let counts = |p: &&String| seen.contains(p.as_str()) || new.contains(p);
    rows.extend(paths.iter().filter(counts).map(|p| row(event, p)));
    if new.is_empty() && !first {
        return Ok((None, rows));
    }
    let files = Snapshot::worktree_in(&log.here.root)?;
    if files.config.as_ref().is_some_and(|c| !c.file_open) {
        return Ok((None, rows));
    }
    let index = Index::build(&files);
    let mut text = String::new();
    if first && let Some((words, told)) = handoffs(&files) {
        text += &words;
        rows.extend(told.iter().map(|n| row(Event::Shown, n)));
    }
    for path in new {
        let known = |note: &str| seen.contains(note) || rows.iter().any(|r| r.file() == Some(note));
        if let Some((words, told)) = about(&files, &index, path, known) {
            text += &words;
            rows.extend(told.into_iter().map(|(note, old)| Row {
                result: if old { "outdated" } else { "current" }.into(),
                detail: path.clone(),
                ..row(Event::Shown, &note)
            }));
        }
    }
    Ok(((!text.is_empty()).then_some(text), rows))
}

/// Sends the log on if the repository says where to: now and then, and when the agent pushes,
/// because the machine of a cloud agent can be gone soon after that.
fn share(input: &Value, log: &Log, rows: &mut Vec<Row>) {
    if log.here.share.is_none() {
        return;
    }
    let command = input["tool_input"]["command"].as_str();
    let pushes = command.is_some_and(|c| c.contains("git push"));
    let mark = [Event::Share, Event::Start];
    let last = log.rows.iter().rfind(|r| mark.contains(&r.event));
    let age = last.and_then(|r| r.before(SystemTime::now()));
    // Without the line about it, the next call would start it again.
    if (age.is_some_and(|age| age > EVERY) || pushes) && start(&log.here.root).is_ok() {
        rows.push(log.row(Event::Share));
    }
}

fn join(a: Option<String>, b: Option<String>) -> Option<String> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a + &b),
        (a, b) => a.or(b),
    }
}

/// Looks after notes on branches of their own. Fetches them once per session, because a fresh
/// copy has none, and keeps unsaved ones before a command that could delete them.
fn notes_first(input: &Value, log: &Log) -> Option<String> {
    let root = &log.here.root;
    let raw = fs::read_to_string(root.join(".undercar.toml")).ok()?;
    let config = Config::parse(&raw).ok()?;
    let notes = Notes::new(root, &config).ok()?;
    if log.starts() {
        return match notes.sync(ARRIVE) {
            Ok(done) if done.good => None,
            Ok(done) => Some(done.text),
            Err(e) => Some(format!(
                "WARNING: {e}. Tell the person you work for before you change anything.\n"
            )),
        };
    }
    let command = input["tool_input"]["command"].as_str().unwrap_or_default();
    let risky = ["git ", "rm ", "mv "].iter().any(|w| command.contains(w));
    if risky && let Err(e) = notes.keep() {
        return Some(format!(
            "Unsaved notes could not be kept: {e}. Run undercar save.\n"
        ));
    }
    None
}

/// Answers one event of Claude Code or Codex, which use the same fields. `None` says nothing.
pub fn answer(raw: &str) -> Result<Option<String>> {
    let began = Instant::now();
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
    if event != "PreToolUse" || input["tool_target_is_remote"] == true {
        return Ok(None);
    }
    let Ok(here) = snapshot::here(cwd) else {
        // An agent can work in a folder without Git.
        return Ok(None);
    };
    let log = Log::open(id, here)?;
    let trouble = notes_first(&input, &log);
    let (text, mut rows) = match before(&input, cwd, &log) {
        Ok(done) => done,
        Err(e) => {
            log.failed("hook", &e.to_string(), began)?;
            return Err(e);
        }
    };
    if let Some(row) = rows.first_mut() {
        row.ms = Some(crate::log::ms(began));
    }
    share(&input, &log, &mut rows);
    log.add(&rows)?;
    Ok(join(trouble, text).map(|text| {
        json!({ "hookSpecificOutput": { "hookEventName": event, "additionalContext": text } })
            .to_string()
    }))
}
