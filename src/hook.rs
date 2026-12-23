//! What an agent sees without asking. A client runs `undercar hook` before each tool call and hands
//! over one JSON object. Most answers are empty.
use crate::{
    Result,
    codes::Code,
    connect::home,
    header::Header,
    history,
    links::{Index, Source, Trust},
    related,
    report::{LEAD, Role, count, labelled, lead, rejected, role, short},
    reports::Place,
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

/// The types of a rule: specification, invariant and standard. A pattern is only advice.
const RULES: [&str; 3] = ["210", "220", "230"];
/// Notes shown for one file. `links` lists all of them.
const NOTES: usize = 3;
/// Files that one tool call can bring up. More than this is a listing, not reading.
const FILES: usize = 3;
/// Files of sessions that ended are deleted after this time.
const KEEP: Duration = Duration::from_secs(14 * 24 * 60 * 60);

/// Characters that an agent gets in one answer, and in one session. After that only rules appear.
/// All that an agent is told stays in its context and takes room from its work.
const ONCE: usize = 1200;
const SESSION: usize = 4000;

/// Stands for having run a test, among the paths that an agent has seen. No path has this name.
const TESTS: &str = "//tests";

/// Handoffs shown at the start of a session.
const HANDOFFS: usize = 2;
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

/// Programs that run tests under their own name. Others are told what to do, as in `cargo test`.
const RUNNERS: [&str; 9] = [
    "ctest", "jest", "nextest", "phpunit", "pytest", "rspec", "runtests", "tox", "vitest",
];

/// Whether a shell command runs tests. A wrong yes only keeps the hook silent.
fn runs_tests(command: &str) -> bool {
    command.split([';', '&', '|', '\n', '(']).any(|part| {
        let words = part.split_whitespace().enumerate();
        // The shell has a command of its own that is called `test`.
        words.into_iter().any(|(i, word)| {
            let name = word.rsplit('/').next().unwrap_or(word);
            let name = name.split('.').next().unwrap_or(name);
            RUNNERS.contains(&name) || i > 0 && word == "test"
        })
    })
}

/// Whether a note says something that the code cannot show: a rule, a decision or planned work.
/// A description of code is wrong as soon as the code changes, so an agent has to ask for it.
fn binding(files: &Snapshot, path: &str) -> bool {
    let kind = Code::of_file(path).map(|c| c.kind);
    let kind = kind.is_some_and(|k| k == "120" || k.starts_with('5') || RULES.contains(&k));
    kind && role(files, path) == Role::Note
}

/// One thing to say. What matters more goes first when there is no room for all.
struct Piece {
    rank: Rank,
    /// The file that it is about. Empty for a handoff.
    path: String,
    text: String,
    /// The note that it tells about.
    note: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Rule,
    Handoff,
    Note,
    Tried,
}

/// The rules, decisions and planned work about a file, without those that `seen` knows.
fn about(files: &Snapshot, index: &Index, path: &str, seen: impl Fn(&str) -> bool) -> Vec<Piece> {
    // Opening a note is already reading it.
    if Code::of_file(path).is_some() {
        return Vec::new();
    }
    let mut notes: BTreeMap<&str, Vec<&crate::links::Link>> = BTreeMap::new();
    for link in index.to(path) {
        if binding(files, &link.from) && !seen(&link.from) {
            notes.entry(&link.from).or_default().push(link);
        }
    }
    let rank = |from: &str| match Code::of_file(from) {
        Some(c) if RULES.contains(&c.kind) => Rank::Rule,
        _ => Rank::Note,
    };
    let mut notes: Vec<_> = notes.into_iter().collect();
    // A note that links to a lot says little about this file.
    notes.sort_by_key(|(from, links)| {
        let wide = index.from(from).count() / links.len();
        (rank(from), wide, *from)
    });
    let mut out = Vec::new();
    for (from, links) in notes {
        let text = files.text(from).unwrap_or_default();
        let Ok((h, _)) = Header::parse(text) else {
            continue;
        };
        let mut line = format!("- {} [{}] {}", h.ata, h.status, h.title);
        if let Some(lead) = lead(text, LEAD) {
            let _ = write!(line, " {lead}");
        }
        let old = links
            .iter()
            .any(|l| matches!(l.trust, Trust::Changed | Trust::Gone));
        let old = if old {
            ", cites code that has changed since"
        } else {
            ""
        };
        let _ = writeln!(line, " ({from}{old})");
        let rejected = rejected(text);
        if !rejected.is_empty() {
            let _ = writeln!(line, "  Rejected before: {}", rejected.join("; "));
        }
        out.push(Piece {
            rank: rank(from),
            path: path.to_owned(),
            text: line,
            note: Some(from.to_owned()),
        });
    }
    out
}

/// All that an agent sees about files that it opens, without the notes that it knows.
fn opened(
    files: &Snapshot,
    index: &Index,
    paths: &[String],
    known: impl Fn(&str) -> bool,
) -> Vec<Piece> {
    // A history that cannot be read is reported by `links`.
    let reverts = history::reverts(files, paths).unwrap_or_default();
    let mut told = BTreeSet::new();
    let mut out = Vec::new();
    for path in paths {
        let new = about(files, index, path, |n| known(n) || told.contains(n));
        told.extend(new.iter().filter_map(|p| p.note.clone()));
        out.extend(new);
        if let Some(c) = reverts.get(path) {
            out.push(Piece {
                rank: Rank::Tried,
                path: path.clone(),
                text: format!(
                    "Reverted in {path} on {}: \"{}\". Why: git show {}\n",
                    c.day,
                    c.subject,
                    &c.commit[..7]
                ),
                note: None,
            });
        }
    }
    out
}

/// All that an agent sees about a file that has changed: one test, and the text that names it.
/// `None` if no test is likely enough.
fn changed(files: &Snapshot, path: &str) -> Option<(String, String)> {
    let (test, times, all) = related::closest(files, path)?;
    let mut out = format!(
        "{path} has changed. {times} of the last {all} commits that changed it also changed {test}.\n"
    );
    let place = Place {
        path,
        lines: None,
        name: None,
    };
    if let Some(command) = related::command(files, &place, &[&test]) {
        let _ = writeln!(out, "Run: {command}");
    }
    let _ = writeln!(out, "More tests: undercar links {path}");
    Some((test, out))
}

/// The newest unfinished handoffs, which an agent wrote for the next one.
fn handoffs(files: &Snapshot) -> Vec<Piece> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |t| t.as_secs());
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
    let piece = |(_, days, path, text, h): (_, u64, _, &str, Header)| {
        let age = match usize::try_from(days) {
            Ok(0) | Err(_) => "today".to_owned(),
            Ok(n) => count(n, "day") + " ago",
        };
        let lead = lead(text, 2 * LEAD).unwrap_or_default();
        let mut line = format!("- {} {} {lead} ({path}, {age})\n", h.ata, h.title);
        if let Some(failed) = labelled(text, "Did not work") {
            let _ = writeln!(line, "  Did not work: {}", short(&failed, LEAD));
        }
        Piece {
            rank: Rank::Handoff,
            path: String::new(),
            text: line,
            note: None,
        }
    };
    found.into_iter().map(piece).collect()
}

/// Puts the pieces together, the most important first, up to `room` characters. Returns the
/// notes that are in the text.
fn fit(pieces: &[Piece], room: usize) -> (String, Vec<String>) {
    let mut order: Vec<usize> = (0..pieces.len()).collect();
    order.sort_by_key(|i| pieces[*i].rank);
    let mut taken = BTreeSet::new();
    let mut text = String::new();
    for i in order {
        let path = &pieces[i].path;
        let most = if path.is_empty() { HANDOFFS } else { NOTES };
        let like = |n: &&usize| pieces[**n].path == *path && pieces[**n].rank != Rank::Tried;
        if pieces[i].rank != Rank::Tried && taken.iter().filter(like).count() == most {
            continue;
        }
        taken.insert(i);
        let longer = write(pieces, &taken);
        if longer.chars().count() <= room {
            text = longer;
        } else {
            taken.remove(&i);
        }
    }
    let notes = taken.iter().filter_map(|i| pieces[*i].note.clone());
    (text, notes.collect())
}

/// The text of the pieces in `taken`, and how many others there are for the same files.
fn write(pieces: &[Piece], taken: &BTreeSet<usize>) -> String {
    let mut out = String::new();
    let mut paths: Vec<&str> = Vec::new();
    for i in taken {
        if !paths.contains(&pieces[*i].path.as_str()) {
            paths.push(&pieces[*i].path);
        }
    }
    for path in paths {
        let here = || (0..pieces.len()).filter(|i| pieces[*i].path == path);
        let all = here().filter(|i| pieces[*i].rank != Rank::Tried).count();
        let told = here().filter(|i| taken.contains(i) && pieces[*i].rank != Rank::Tried);
        let told: Vec<_> = told.collect();
        if path.is_empty() {
            out += "Unfinished work that an earlier agent handed over:\n";
        } else if !told.is_empty() {
            let _ = writeln!(out, "{} about {path}:", count(all, "Undercar note"));
        }
        out.extend(told.iter().map(|i| pieces[*i].text.as_str()));
        match all - told.len() {
            0 => {}
            n if path.is_empty() => {
                let _ = writeln!(out, "{n} more in the notes of type 140");
            }
            n => {
                let _ = writeln!(out, "{n} more: undercar links {path}");
            }
        }
        let tried = here().filter(|i| taken.contains(i) && pieces[*i].rank == Rank::Tried);
        out.extend(tried.map(|i| pieces[i].text.as_str()));
    }
    out
}

/// What one agent has been told, in characters. A subagent has its own count.
struct Room {
    key: String,
    used: usize,
}

impl Room {
    fn new(session: &Session, agent: &str) -> Self {
        let key = format!("told {} ", hash(agent));
        let told = session.lines.iter().filter_map(|l| l.strip_prefix(&key));
        // Each line starts with the time, because equal lines would count once.
        let sizes = told.filter_map(|l| l.split(' ').nth(1)?.parse::<usize>().ok());
        let used = sizes.sum();
        Self { key, used }
    }

    /// The characters that an answer may still have.
    fn left(&self) -> usize {
        ONCE.min(SESSION.saturating_sub(self.used))
    }

    fn line(&self, text: &str) -> String {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.map_or(0, |t| t.as_nanos());
        format!("{}{now} {}", self.key, text.chars().count())
    }
}

/// The key of something that an agent has seen. A subagent has not seen what its parent was told.
fn seen(input: &Value, what: &str) -> String {
    let agent = input["agent_id"].as_str().unwrap_or_default();
    format!("seen {}", hash((agent, what)))
}

/// The state of a changed file. It is the same for all agents, because they share the files.
fn marks(root: &Path) -> Result<(String, Vec<(String, String)>)> {
    let (head, files) = snapshot::edited(root)?;
    let mark = |(path, state): (String, String)| {
        let line = format!("edit {}", hash((&path, state)));
        (path, line)
    };
    let marks = files.into_iter().map(mark).collect();
    Ok((format!("head {head}"), marks))
}

fn before(input: &Value, cwd: &Path, root: &Path, session: &Session) -> Result<Option<String>> {
    let mut paths = named(&input["tool_input"], cwd, root);
    paths.retain(|p| !session.lines.contains(&seen(input, p)));
    paths.truncate(FILES);
    let first = session.lines.is_empty();
    let command = input["tool_input"]["command"].as_str().unwrap_or_default();
    let tests = runs_tests(command).then(|| seen(input, TESTS));
    if paths.is_empty() && !first {
        session.add(tests.filter(|t| !session.lines.contains(t)))?;
        return Ok(None);
    }
    let files = Snapshot::worktree_in(root)?;
    if files.config.as_ref().is_some_and(|c| !c.file_open) {
        return Ok(None);
    }
    let index = Index::build(&files);
    let mut lines: BTreeSet<_> = paths.iter().map(|p| seen(input, p)).collect();
    lines.extend(tests);
    let mut pieces = Vec::new();
    if first {
        // Only what changes from here on is the work of this session.
        let (head, marks) = marks(root)?;
        lines.insert(head);
        lines.extend(marks.into_iter().map(|(_, line)| line));
        pieces = handoffs(&files);
    }
    let known = |note: &str| {
        let key = seen(input, note);
        session.lines.contains(&key) || lines.contains(&key)
    };
    pieces.extend(opened(&files, &index, &paths, known));
    let room = Room::new(session, input["agent_id"].as_str().unwrap_or_default());
    let (mut text, mut notes) = fit(&pieces, room.left());
    let rules = pieces.iter().filter(|p| p.rank == Rank::Rule).count();
    let is_rule = |n: &&String| Code::of_file(n).is_some_and(|c| RULES.contains(&c.kind));
    if notes.iter().filter(is_rule).count() < rules && room.left() < ONCE {
        // A rule still counts after the rest has used up the session.
        pieces.retain(|p| p.rank == Rank::Rule);
        (text, notes) = fit(&pieces, ONCE);
    }
    lines.extend(notes.iter().map(|n| seen(input, n)));
    if !text.is_empty() {
        lines.insert(room.line(&text));
    }
    session.add(lines)?;
    Ok((!text.is_empty()).then_some(text))
}

/// Names one test for a file that has just changed, once per file and test, to an agent that has
/// not run any test yet. In 16 sessions on real bugs every agent ran the right tests by itself.
/// Looks at the files and not at the call, because most changes are made with a shell command.
fn after(input: &Value, root: &Path, session: &Session) -> Result<Option<String>> {
    let (head, marks) = marks(root)?;
    let known = |line: &String| session.lines.contains(line);
    let new = marks.iter().filter(|(_, line)| !known(line));
    let new: Vec<_> = new.collect();
    let mut lines: BTreeSet<_> = new.iter().map(|(_, line)| line.clone()).collect();
    // After a commit or a switch to another branch, other files differ without having changed.
    let same = known(&head);
    lines.insert(head);
    if new.is_empty() && same {
        return Ok(None);
    }
    let asked = |path: &str| format!("test {}", seen(input, path));
    let mut paths: Vec<_> = new.iter().map(|(path, _)| path).collect();
    paths.retain(|p| root.join(p).is_file() && !known(&asked(p)));
    // More files at once are the work of a program, such as a formatter.
    let tests = known(&seen(input, TESTS));
    if !same || tests || new.len() > FILES || paths.is_empty() {
        session.add(lines)?;
        return Ok(None);
    }
    let files = Snapshot::worktree_in(root)?;
    let mut text = String::new();
    let room = Room::new(session, input["agent_id"].as_str().unwrap_or_default());
    if files.config.as_ref().is_none_or(|c| c.file_open) {
        for path in paths {
            lines.insert(asked(path));
            let Some((test, more)) = changed(&files, path) else {
                continue;
            };
            // An agent that opened or changed the test knows it.
            let keys = [seen(input, &test), asked(&test)];
            let edited = marks.iter().any(|(p, _)| *p == test);
            if edited || keys.iter().any(|k| known(k) || lines.contains(k)) {
                continue;
            }
            if text.chars().count() + more.chars().count() <= room.left() {
                text += &more;
                lines.insert(asked(&test));
            }
        }
    }
    if !text.is_empty() {
        lines.insert(room.line(&text));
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
    let text = match event {
        _ if input["tool_target_is_remote"] == true => None,
        "PreToolUse" => before(&input, cwd, &root, &session)?,
        "PostToolUse" => after(&input, &root, &session)?,
        _ => None,
    };
    let out = |text| json!({ "hookSpecificOutput": { "hookEventName": event, "additionalContext": text } });
    Ok(text.map(|t| out(t).to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_that_run_tests_are_known() {
        for yes in [
            "cargo test --test hook",
            "sed -i s/a/b/ x.py && python tests/runtests.py --parallel 1 backends | tail",
            "python - <<'E'\nx\nE\npython -m pytest a.py",
            "npm run test",
            "(cd web && ./node_modules/.bin/vitest run)",
        ] {
            assert!(runs_tests(yes), "{yes}");
        }
        for no in [
            "test -f x && cat x",
            "cat tests/pump.rs",
            "cargo build",
            "ls tests",
        ] {
            assert!(!runs_tests(no), "{no}");
        }
    }
}
