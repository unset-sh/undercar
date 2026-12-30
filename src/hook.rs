//! What an agent sees without asking. A client runs `undercar hook` when the agent gets
//! a task, before each tool call, after the client shortened its history and when the agent
//! finishes, and hands over one JSON object. What is shown has to be certain, because an agent
//! believes it. Most answers are empty.
use crate::{
    Result,
    branch::Notes,
    built, client,
    codes::{self, Code, Config},
    computer,
    edited::{self, Change},
    environment, finish,
    guides::{self, Guide},
    header::Header,
    history::{self, Revert},
    interview::{self, is_question},
    links::{Index, Link, Origin, Pin, Source, Trust},
    log::{Event, Log, Row},
    marks::{self, Standing},
    named::Said,
    need,
    others::{self, Others},
    plan, procedures, ran, related, remind,
    report::{LEAD, Role, after_label, count, labelled, lead, rejected, role, short},
    secrets,
    share::{EVERY, start},
    since, skills,
    snapshot::{self, Snapshot},
    symbols, sync, tasks,
    touched::{self, Written},
    work::{self, Moment},
};
use serde_json::{Value, json};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, HashSet},
    fmt::Write as _,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// The types of a rule: invariant and standard.
pub(crate) const RULES: [&str; 2] = ["220", "230"];
/// Said with what a person's correction taught, so that one correction does not become a law.
const GUIDANCE: &str = "This is guidance from a correction and not a rule. If your situation differs, do otherwise and say why.";
/// Said with a question that nobody has answered, so that a guess does not become a decision.
const ASK: &str = "Only a person can decide this. Ask, or say which answer you assumed.";
/// Open questions shown for one file.
const OPEN: usize = 2;
/// Notes shown for one file. `links` lists all of them.
const NOTES: usize = 3;
/// Guidance for other situations shown with one piece of guidance.
pub(crate) const RELATED: usize = 2;
/// Files that one tool call can bring up. More than this is a listing, not reading.
const FILES: usize = 3;
/// What guides may take of one answer. Claude Code cuts one that is longer than 10,000 characters.
const GUIDES: usize = 5_000;
/// Guides named at the start.
const CHOICE: usize = 12;
/// How long the first tool call of a session may wait for the notes.
const ARRIVE: Duration = Duration::from_secs(10);

/// How long an agent may wait for the branches of others after a pause.
const BRANCHES: Duration = Duration::from_secs(5);

/// Handoffs older than this are more likely forgotten than useful.
const HANDOFF_DAYS: u64 = 30;
/// Requirements shown of one task.
const REQUIREMENTS: usize = 12;
/// Rules shown again after the client shortened its history.
const AGAIN: usize = 5;
/// How the log calls a file that the main branch would not take.
const CONFLICT: &str = "conflict";
/// How the log calls a file that a helper opened before the change to it was committed.
const UNCOMMITTED: &str = "uncommitted";
/// A repair with fewer changed lines needs no second look.
const SMALL: usize = 20;
/// Said once to each agent, below the first notes about a file. Whoever has to look for a way to
/// object will not do it.
const OBJECT: &str = "If a note turns out wrong, or useless for this file, tell the next agent: undercar mark CODE wrong \"WHY\", or useless \"WHY\". It is shared at once, so leave out anything personal or secret.\n";
/// A longer output of a command is not read as a whole, in bytes.
const OUTPUT: u64 = 4 * 1024 * 1024;
/// How long tests may run when an agent finishes. The client gives up a little later.
const TESTS: Duration = Duration::from_secs(120);

/// The files that a tool call names and that exist here, as paths from the root.
fn named(input: &Value, cwd: &Path, root: &Path) -> Vec<String> {
    let fields = ["file_path", "relative_path", "notebook_path"];
    let words = fields.iter().filter_map(|f| input[f].as_str());
    let mut words: Vec<_> = words.map(|w| (w.to_owned(), cwd.to_owned())).collect();
    if let Some(command) = input["command"].as_str() {
        let (all, at) = walk(command, cwd);
        if command.contains("*** Begin Patch") {
            let marks = ["*** Update File: ", "*** Delete File: "];
            let file = |l| marks.iter().find_map(|m| str::strip_prefix(l, m));
            let files = command.lines().filter_map(file);
            words.extend(files.map(|f| (f.trim().to_owned(), at.clone())));
        } else {
            words.extend(all);
        }
    }
    let own = store(root);
    let mut out = Vec::new();
    for (word, at) in words {
        // A folder can be new, as after `mkdir out && cd out`, and then only its name can tell.
        let (word, there) = match at == cwd || at.exists() {
            true => (word.clone(), at.join(&word)),
            false => {
                let there = simple(&at.join(&word));
                if !there.is_file() {
                    continue;
                }
                (there.to_string_lossy().into_owned(), there)
            }
        };
        // The same path can exist in another repository, and the notes here are not about that file.
        // Every worktree of this one has the same notes.
        if at != cwd && there.is_file() && there.parent().and_then(store) != own {
            continue;
        }
        let path = inside(&word, &at, root).or_else(|| inside(&word, cwd, root));
        out.extend(path.filter(|p| !out.contains(p)));
    }
    out
}

/// What stands between the words of a shell command.
const GAPS: fn(char) -> bool = |c| c.is_whitespace() || "'\"`;|&<>()".contains(c);

/// A path without `..`, also where nothing exists yet.
fn simple(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        if part == std::path::Component::ParentDir {
            out.pop();
        } else {
            out.push(part);
        }
    }
    out
}

/// What a shell knows at one place in a command.
struct Shell {
    at: PathBuf,
    /// Where the whole command began.
    home: PathBuf,
    /// Where `cd -` leads.
    before: PathBuf,
    /// Where `popd` leads.
    pushed: Vec<PathBuf>,
    /// Where a chain of commands began, for one that runs beside the shell.
    start: PathBuf,
    /// Whether a command before this can have made a folder.
    makes: bool,
    /// Whether it began with a backtick.
    tick: bool,
    /// Only for one command, as after `git -C`.
    once: Option<PathBuf>,
    quote: Option<char>,
    word: String,
    /// The same with a space for each quote, as a word in quotes can be a command itself.
    parts: String,
    words: Vec<String>,
    found: Vec<(String, PathBuf)>,
}

impl Shell {
    fn new(at: &Path) -> Self {
        Self {
            at: at.to_owned(),
            home: at.to_owned(),
            before: at.to_owned(),
            pushed: Vec::new(),
            start: at.to_owned(),
            makes: false,
            tick: false,
            once: None,
            quote: None,
            word: String::new(),
            parts: String::new(),
            words: Vec::new(),
            found: Vec::new(),
        }
    }

    fn add(&mut self, c: char) {
        self.word.push(c);
        self.parts.push(c);
    }

    /// The folder that a word names. It can be a new one, and `None` is one that only a shell can
    /// tell.
    fn folder(&self, to: &str) -> Option<PathBuf> {
        let to = match to.strip_prefix('~') {
            Some(rest) => std::env::home_dir()?.join(rest.trim_start_matches('/')),
            None if to.contains(['$', '*', '\0']) => return None,
            None => self.once.as_ref().unwrap_or(&self.at).join(to),
        };
        if let Ok(to) = fs::canonicalize(&to) {
            return Some(to);
        }
        Some(simple(&to))
    }

    fn end_word(&mut self) {
        let word = std::mem::take(&mut self.word);
        let parts = std::mem::take(&mut self.parts);
        if parts.is_empty() {
            return;
        }
        let names = matches!(
            self.words.last().map(String::as_str),
            Some("-C" | "--work-tree")
        );
        if names || word.starts_with("--work-tree=") {
            let to = word.strip_prefix("--work-tree=").unwrap_or(&word);
            // As in `grep -C 3`.
            let to = self.folder(to).filter(|f| f.is_dir());
            self.once = to.or(self.once.take());
        }
        let at = self.once.as_ref().unwrap_or(&self.at);
        let more = parts.split(GAPS).filter(|p| !p.is_empty() && *p != word);
        let all = std::iter::once(word.as_str()).chain(more);
        self.found
            .extend(all.map(|w| (w.to_owned(), at.to_owned())));
        self.words.push(word);
    }

    /// Ends a command at a sign, and hands over the words in it. Before `|` it changes nothing here,
    /// and before `&` neither does the chain that it ends.
    fn end(&mut self, sign: &str, out: &mut Vec<(String, PathBuf)>) {
        self.end_word();
        let first = |w: &&String| {
            let given = w.split_once('=').is_some_and(|(name, _)| {
                let plain = |c: char| c.is_ascii_alphanumeric() || c == '_';
                !name.is_empty() && name.chars().all(plain)
            });
            let opens = [
                "if", "elif", "while", "until", "then", "else", "do", "{", "!", "time", "command",
                "builtin",
            ];
            !given && !opens.contains(&w.as_str())
        };
        let words = std::mem::take(&mut self.words);
        // As in `timeout 5 bash -lc "cd folder && ls"`.
        let mut last = words.iter().skip_while(|w| {
            let name = w.rsplit('/').next().unwrap_or_default();
            !["sh", "bash", "zsh", "dash"].contains(&name)
        });
        let given = last.find(|w| w.starts_with('-') && w.ends_with('c'));
        if let Some(script) = given.and_then(|_| last.next()) {
            let at = self.once.as_ref().unwrap_or(&self.at);
            self.found = walk(script, at).0;
            let rest = last.map(|w| (w.to_owned(), at.to_owned()));
            self.found.extend(rest);
        }
        let mut words = words.iter().skip_while(|w| !first(w));
        let name = words.next().map(String::as_str).unwrap_or_default();
        let mut found = std::mem::take(&mut self.found);
        self.once = None;
        let was = self.at.clone();
        let making = [
            "mkdir", "clone", "worktree", "new", "init", "create", "tar", "unzip",
        ];
        if name == "popd" {
            self.before = self.at.clone();
            self.at = self.pushed.pop().unwrap_or(self.at.clone());
        } else if matches!(name, "cd" | "pushd") {
            found.clear();
            // As in `cd -P folder`.
            let option = |w: &&String| w.len() > 1 && w.starts_with('-');
            let to = words.find(|w| !option(w)).map_or("~", String::as_str);
            let to = match to {
                "-" | "$OLDPWD" | "${OLDPWD}" => Some(self.before.clone()),
                to => self.folder(to),
            };
            // One that only a shell can tell is more likely here than where the command was.
            let to = to.unwrap_or_else(|| self.home.clone());
            // Without the folder the shell stays where it is.
            let to = if self.makes || to.is_dir() {
                to
            } else {
                self.at.clone()
            };
            self.before = std::mem::replace(&mut self.at, to);
            if name == "pushd" {
                self.pushed.push(self.before.clone());
            }
        }
        self.makes |= making.contains(&name) || words.any(|w| making.contains(&w.as_str()));
        out.append(&mut found);
        match sign {
            "|" => self.at = was,
            "&" => self.at.clone_from(&self.start),
            _ => {}
        }
        if matches!(sign, ";" | "&") {
            self.start.clone_from(&self.at);
        }
    }
}

/// The words of a shell command, each with the folder that the shell is in by then, and the last
/// of these folders. This is no shell: in a folder that only a shell can tell, as after
/// `cd "$(somewhere)"`, it takes `cwd`, so whoever asks has to see whether a file is there.
fn walk(command: &str, cwd: &Path) -> (Vec<(String, PathBuf)>, PathBuf) {
    // Text after << is data, and so is a patch.
    let command = command.split("<<").next().unwrap_or_default();
    let command = command.split("*** Begin Patch").next().unwrap_or_default();
    let mut command = command.replace("$HOME", "~").replace("${HOME}", "~");
    // As in `X=/other; cd "$X/src"`.
    for (name, value) in assigned(&command).iter().rev() {
        command = command.replace(&format!("${{{name}}}"), value);
        command = command.replace(&format!("${name}"), value);
    }
    let mut out = Vec::new();
    let mut shell = Shell::new(cwd);
    // What a subshell changes ends with it, and it can stand in double quotes.
    let mut around = Vec::new();
    let (mut last, mut chars) = (' ', command.chars().peekable());
    while let Some(c) = chars.next() {
        let before = std::mem::replace(&mut last, c);
        match (shell.quote, c) {
            (Some('\''), '\'') | (Some('"'), '"') => {
                shell.quote = None;
                shell.parts.push(' ');
            }
            (Some('\''), c) => shell.add(c),
            (_, '\\') => match chars.next() {
                Some('\n') | None => {}
                Some(next) => {
                    if shell.quote.is_some() && !"\"\\$`".contains(next) {
                        shell.add('\\');
                    }
                    shell.add(next);
                    // It opens and closes nothing.
                    last = ' ';
                }
            },
            (_, '`') if shell.tick => {
                shell.end(";", &mut out);
                shell = around.pop().unwrap_or(shell);
            }
            (quote, '(' | '`') if quote.is_none() || before == '$' || c == '`' => {
                if c == '`' {
                    shell.add('$');
                }
                let mut inner = Shell::new(&shell.at);
                inner.before.clone_from(&shell.before);
                inner.home.clone_from(&shell.home);
                inner.makes = shell.makes;
                inner.tick = c == '`';
                around.push(std::mem::replace(&mut shell, inner));
            }
            (None, ')') => {
                shell.end(";", &mut out);
                shell = around.pop().unwrap_or(shell);
            }
            (Some(_), c) => shell.add(c),
            (None, '\'' | '"') => {
                shell.quote = Some(c);
                shell.parts.push(' ');
            }
            // A comment.
            (None, '#') if shell.parts.is_empty() => {
                while chars.next_if(|c| *c != '\n').is_some() {}
            }
            (None, ';' | '\n') => shell.end(";", &mut out),
            // As in `2>&1` and `&>file`.
            (None, '&') if before == '>' || chars.peek() == Some(&'>') => shell.end_word(),
            (None, '&' | '|') => {
                let two = chars.next_if_eq(&c).is_some();
                let sign = if c == '&' { "&" } else { "|" };
                shell.end(if two { "&&" } else { sign }, &mut out);
            }
            (None, c) if GAPS(c) => shell.end_word(),
            (None, c) => shell.add(c),
        }
    }
    // One that is not closed, as in text that is no command.
    while let Some(outer) = around.pop() {
        shell.end(";", &mut out);
        shell = outer;
    }
    shell.end(";", &mut out);
    (out, shell.at)
}

/// The first word of a shell command, which can have spaces in quotes.
fn first_word(text: &str) -> &str {
    let quote = text.chars().next().filter(|c| "'\"".contains(*c));
    let word = match quote {
        Some(quote) => text[1..].split(quote).next(),
        None => text.split(GAPS).next(),
    };
    word.unwrap_or_default()
}

/// What a command gives its variables, longer names last. One value can use another before it.
fn assigned(command: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for part in command.split([';', '&', '|', '\n', '(']) {
        let part = part.trim_start();
        let part = part.strip_prefix("export ").unwrap_or(part);
        let Some((name, value)) = part.split_once('=') else {
            continue;
        };
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '_';
        if name.is_empty() || !name.chars().all(plain) {
            continue;
        }
        let mut value = first_word(value).to_owned();
        for (name, known) in &out {
            value = value.replace(&format!("${{{name}}}"), known);
            value = value.replace(&format!("${name}"), known);
        }
        // An unknown part could still hold itself. No folder is this long.
        if !value.contains('$') && value.len() < 4096 && out.len() < 100 {
            out.push((name.to_owned(), value));
        }
    }
    out.sort_by_key(|(name, _)| name.len());
    out
}

/// Where Git keeps the history of the checkout around a folder. Worktrees share one.
fn store(folder: &Path) -> Option<PathBuf> {
    let git = folder.ancestors().map(|f| f.join(".git"));
    let git = git.into_iter().find(|g| g.exists())?;
    if git.is_dir() {
        return fs::canonicalize(git).ok();
    }
    let text = fs::read_to_string(&git).ok()?;
    let to = git.parent()?.join(text.strip_prefix("gitdir:")?.trim());
    let to = fs::canonicalize(to).ok()?;
    match to.parent().filter(|p| p.ends_with("worktrees")) {
        Some(all) => all.parent().map(Path::to_owned),
        None => Some(to),
    }
}

/// The files that a tool call is about to create, as paths from the root.
fn created(input: &Value, cwd: &Path, root: &Path) -> Vec<String> {
    let mut words: Vec<&str> = input["file_path"].as_str().into_iter().collect();
    let mut at = cwd.to_owned();
    if let Some(command) = input["command"].as_str()
        && command.contains("*** Begin Patch")
    {
        let file = |l| str::strip_prefix(l, "*** Add File: ");
        words.extend(command.lines().filter_map(file).map(str::trim));
        at = walk(command, cwd).1;
    }
    let path = |word| {
        let path = at.join(word);
        // Its folders can be new too.
        let there = path.ancestors().find(|p| p.exists())?;
        let rest = path.strip_prefix(there).ok()?;
        if rest.as_os_str().is_empty() {
            return None;
        }
        let path = fs::canonicalize(there).ok()?.join(rest);
        let path = path.strip_prefix(root).ok()?;
        Some(path.to_string_lossy().replace('\\', "/"))
    };
    words.into_iter().filter_map(path).collect()
}

/// The path from the root of a file that exists here.
fn inside(word: &str, cwd: &Path, root: &Path) -> Option<String> {
    // Serena names files from the root, and a shell from its own folder.
    let found = [cwd.join(word), root.join(word)];
    let found = found.iter().find(|p| p.is_file())?;
    let path = fs::canonicalize(found).ok()?;
    let path = path.strip_prefix(root).ok()?;
    Some(path.to_string_lossy().replace('\\', "/"))
}

/// The words of a task that could name a file. Whether they do, only the repository can tell.
fn names(prompt: &str) -> Vec<&str> {
    let gap = |c: char| c.is_whitespace() || "'\"`|<>()[]{},;*".contains(c);
    let words = prompt.split(gap).map(|word| {
        // As in `@src/lib.rs:12:5` and `src/lib.rs#L12`.
        let word = word.trim_start_matches('@');
        let word = word.split('#').next().unwrap_or_default();
        word.trim_end_matches(|c: char| c.is_ascii_digit() || ".:!?".contains(c))
    });
    // A word such as `install` can be a file and still mean something else.
    words
        .filter(|w| w.contains(['.', '/']) && !w.contains("://"))
        .collect()
}

/// The files and notes that a task names. A name that fits several files names none.
fn mentioned(prompt: &str, cwd: &Path, files: &Snapshot, root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for word in names(prompt) {
        let path = inside(word, cwd, root).or_else(|| {
            let end = format!("/{}", word.trim_start_matches("./"));
            let mut fits = files.files.keys().filter(|p| p.ends_with(&end));
            fits.next().filter(|_| fits.next().is_none()).cloned()
        });
        out.extend(path);
    }
    let codes: Vec<_> = codes::find(prompt).map(|(_, code)| code).collect();
    if !codes.is_empty() {
        let paths = files.texts().map(|(p, _)| p);
        let paths = paths.filter(|p| Code::of_file(p).is_some_and(|c| codes.contains(&c)));
        out.extend(paths.map(str::to_owned));
    }
    let mut told = HashSet::new();
    out.retain(|p| told.insert(p.clone()));
    out
}

/// Whether a note says something that the code cannot show: a rule, a decision or planned work.
/// A description of code is wrong as soon as the code changes, so an agent has to ask for it.
pub(crate) fn binding(files: &Snapshot, path: &str) -> bool {
    let kind = Code::of_file(path).map(|c| c.kind);
    let kind = kind.is_some_and(|k| k == "120" || k.starts_with('5') || RULES.contains(&k));
    kind && !is_question(path) && role(files, path) == Role::Note
}

fn is_rule(path: &str) -> bool {
    Code::of_file(path).is_some_and(|c| RULES.contains(&c.kind))
}

/// Whether a note keeps what a person's correction taught. Its type says so and not its text, or
/// an agent could pass a decision off as guidance, which is saved without a person's yes.
pub(crate) fn guidance(files: &Snapshot, path: &str) -> bool {
    Code::of_file(path).is_some_and(|c| c.kind == "530") && binding(files, path)
}

/// The guidance that a piece of guidance links to or that links to it. It answers the same
/// question for another situation.
pub(crate) fn related<'a>(files: &Snapshot, index: &'a Index, path: &str) -> BTreeSet<&'a str> {
    if !guidance(files, path) {
        return BTreeSet::new();
    }
    let all = index.from(path).map(|l| l.to.as_str());
    let all = all.chain(index.to(path).map(|l| l.from.as_str()));
    all.filter(|p| *p != path && guidance(files, p)).collect()
}

/// Whether the lines that a link cites are no longer there or have changed. A link to a whole file
/// at a commit still shows what it means after the file is removed, so it casts no doubt on a note.
fn outdated(link: &Link) -> bool {
    let lines = link.pin.as_ref().is_some_and(|p| p.lines.is_some());
    lines && matches!(link.trust, Trust::Changed | Trust::Gone)
}

/// Whether code that a note cites has changed or is gone.
fn stale(index: &Index, note: &str) -> bool {
    index.from(note).any(outdated)
}

/// What to say about the code that a note cites. Empty if all is well.
pub(crate) fn citations(files: &Snapshot, index: &Index, note: &str) -> &'static str {
    // Nobody expects the text of a repository that is not connected.
    let unseen = |l: &Link| {
        let own = |p: &Pin| p.lines.is_some() && p.repo.eq_ignore_ascii_case(&files.name);
        l.trust == Trust::Unverified && l.pin.as_ref().is_some_and(own)
    };
    let old = |trust| index.from(note).any(|l| outdated(l) && l.trust == trust);
    if old(Trust::Changed) {
        ", cites code that has changed since"
    } else if old(Trust::Gone) {
        ", cites a file that is gone"
    } else if index.from(note).any(unseen) {
        ", cites code that cannot be checked here"
    } else {
        ""
    }
}

/// Short lines about the related guidance, without what `seen` knows and what `here` holds, the
/// notes that this answer shows. They do not count as shown, because an agent needs all of it
/// once it opens a file of that situation.
fn elsewhere(
    files: &Snapshot,
    index: &Index,
    path: &str,
    here: &[&str],
    seen: impl Fn(&str) -> bool,
) -> String {
    let earlier = here.iter().take_while(|n| **n != path);
    let earlier: Vec<_> = earlier.collect();
    // Another note that was shown before has already brought the line.
    let said = |other: &str| {
        let mut others = related(files, index, other).into_iter();
        others.any(|n| n != path && (seen(n) || earlier.contains(&&n)))
    };
    let mut all: Vec<_> = related(files, index, path).into_iter().collect();
    all.retain(|p| !seen(p) && !here.contains(p) && !said(p));
    let mut out = String::new();
    for other in all.iter().take(RELATED) {
        let text = files.text(other).unwrap_or_default();
        let Ok((h, _)) = Header::parse(text) else {
            continue;
        };
        let lead = lead(text, LEAD).unwrap_or_default();
        // The situation is still the same, but the advice may be old.
        let old = citations(files, index, other);
        let _ = writeln!(
            out,
            "  In another situation: {} {lead} ({other}{old})",
            h.title
        );
    }
    if all.len() > RELATED {
        let more = all.len() - RELATED;
        let _ = writeln!(out, "  {more} more: undercar links {path}");
    }
    out
}

/// Who stands behind a note and how it was checked.
pub(crate) fn standing(
    files: &Snapshot,
    index: &Index,
    path: &str,
    header: &Header,
    standing: &Standing,
) -> String {
    let inside = files.config.as_ref().and_then(|c| {
        let inside = c.on_branch(path)?;
        c.needs_yes(inside).then_some(inside)
    });
    let notes = files.notes.as_ref().filter(|_| inside.is_some());
    let approved = notes.is_some_and(|n| n.rules.is_some() && !n.proposed.contains_key(path));
    let mut tests = index.from(path).filter(|l| l.origin == Origin::Checks);
    let tested = tests.any(|l| l.trust != Trust::Missing);
    marks::sure(header, standing, approved, tested)
}

/// One note as an agent sees it. If the code that it cites has changed, only its title is left,
/// because the rest may be wrong by now. A rule still holds, and the change may break it.
/// `file` is the one that brought it up.
pub(crate) fn line(
    files: &Snapshot,
    index: &Index,
    path: &str,
    file: Option<&str>,
) -> Option<String> {
    let old = stale(index, path);
    let text = files.text(path)?;
    let (h, _) = Header::parse(text).ok()?;
    let known = Standing::of(files, text, &h);
    let approved = files.notes.as_ref().and_then(|n| n.proposed.get(path));
    let answered = interview::answer(text).filter(|_| is_question(path));
    let status = match approved {
        Some(true) => "changed here, not approved yet, ",
        Some(false) => "proposed, not approved yet, ",
        None if h.status == "current" => "",
        None => &format!("{}, ", h.status),
    };
    let sure = standing(files, index, path, &h, &known);
    let state = match &answered {
        Some(_) if approved.is_none() => "answered".to_owned(),
        // Nobody can check a question.
        None if approved.is_none() && is_question(path) => "not decided yet".to_owned(),
        _ => format!("{status}{sure}"),
    };
    let mut out = format!("- {} [{state}] {}", h.code, h.title);
    let idle = file.filter(|f| !is_rule(path) && known.idle(f));
    let whole = !old && idle.is_none() || is_rule(path);
    if let Some(lead) = lead(text, LEAD).filter(|_| whole) {
        let _ = write!(out, " {lead}");
    }
    let mut words = citations(files, index, path).to_owned();
    if let Some(file) = idle {
        words += &marks::shortened(known.useless(file));
    }
    let newer = history::newer(files, path).map_or(String::new(), |day| {
        format!(
            ", changed on {day}, later than this code: undercar read {} --history",
            h.code
        )
    });
    let _ = writeln!(out, " ({path}{words}{newer})");
    if let Some(doubt) = known.warning(&h.code) {
        let _ = writeln!(out, "  {doubt}");
    }
    let rejected = rejected(text);
    if whole && !rejected.is_empty() {
        let _ = writeln!(out, "  Rejected before: {}", rejected.join("; "));
    }
    if whole && guidance(files, path) {
        let _ = writeln!(out, "  {GUIDANCE}");
    }
    if is_question(path) {
        let _ = match &answered {
            Some(said) => writeln!(out, "  Answer: {}", short(said, LEAD)),
            None => writeln!(out, "  {ASK}"),
        };
    }
    Some(out)
}

/// The rules, decisions and planned work about a file, without those that `seen` knows. Returns
/// a few lines, and the notes in them with whether each is out of date. `None` if there is
/// nothing to say. Those in `near` come first.
pub(crate) fn about(
    files: &Snapshot,
    index: &Index,
    path: &str,
    near: &BTreeSet<String>,
    seen: impl Fn(&str) -> bool,
) -> Option<(String, Vec<(String, bool)>)> {
    // Opening a note is already reading it.
    if Code::of_file(path).is_some() {
        return None;
    }
    let mut notes: BTreeMap<&str, Vec<&Link>> = BTreeMap::new();
    for link in index.about(path) {
        if binding(files, &link.from) && !seen(&link.from) {
            notes.entry(&link.from).or_default().push(link);
        }
    }
    if notes.is_empty() {
        return None;
    }
    let mut notes: Vec<_> = notes.into_iter().collect();
    // A note that links to a lot says little about this file. Among equals, one that may be wrong
    // comes last, and the one that was written or checked last comes first.
    notes.sort_by_cached_key(|(from, links)| {
        let all = index.from(from).filter(|l| l.origin == Origin::Files);
        let wide = all.count() / links.len();
        let text = files.text(from).unwrap_or_default();
        let header = Header::parse(text).ok().map(|(h, _)| h);
        let known = header.as_ref().map(|h| Standing::of(files, text, h));
        let known = known.unwrap_or_default();
        let useless = if is_rule(from) {
            0
        } else {
            known.useless(path)
        };
        let shaky = known.doubt.is_some() || links.iter().any(|l| outdated(l));
        let made = header.as_ref().and_then(|h| h.id.get_timestamp());
        let made =
            made.and_then(|t| jiff::Timestamp::from_second(t.to_unix().0.cast_signed()).ok());
        let made = made.map(|t| t.strftime("%Y-%m-%d").to_string());
        let last = made.max(known.checked.map(str::to_owned));
        // It comes when that function changes.
        let apart = links.iter().all(|l| l.lines.is_some());
        let first = (!near.contains(*from), !is_rule(from), useless, apart);
        (first, wide, shaky, Reverse(last), *from)
    });
    let mut out = format!("{} about {path}:\n", count(notes.len(), "Undercar note"));
    let mut told = Vec::new();
    let here: Vec<_> = notes.iter().take(NOTES).map(|(from, _)| *from).collect();
    for from in &here {
        // A link to a whole file says nothing about its text, and almost every file changes.
        let old = stale(index, from);
        out += &line(files, index, from, Some(path))?;
        out += &elsewhere(files, index, from, &here, &seen);
        told.push(((*from).to_owned(), old));
    }
    if notes.len() > NOTES {
        let more = notes.len() - NOTES;
        let _ = writeln!(out, "{more} more: undercar links {path}");
    }
    Some((out, told))
}

/// Whether an agent has heard how to object to a note.
fn heard<'a>(rows: impl IntoIterator<Item = &'a Row>) -> bool {
    let note = |r: &Row| !r.detail.is_empty() && Code::of_file(&r.target).is_some();
    let mut rows = rows.into_iter();
    rows.any(|r| r.event == Event::Shown && note(r))
}

pub(crate) fn is_finding(files: &Snapshot, path: &str) -> bool {
    Code::of_file(path).is_some_and(|c| c.kind == "410") && role(files, path) == Role::Note
}

/// The type that lists what to try before a change is done.
pub(crate) const SITUATIONS: &str = "430";
const SITUATIONS_LINE: &str = "Situations to try";

pub(crate) fn is_situations(files: &Snapshot, path: &str) -> bool {
    Code::of_file(path).is_some_and(|c| c.kind == SITUATIONS) && role(files, path) == Role::Note
}

/// The title of a note with how sure it is and how to open it, and the doubt of another agent.
fn titled(files: &Snapshot, index: &Index, note: &str, text: &str, h: &Header) -> (String, String) {
    let known = Standing::of(files, text, h);
    let status = match h.status.as_str() {
        "current" => "",
        status => &format!("{status}, "),
    };
    let line = format!(
        "{} [{status}{}{}] undercar read {}",
        h.title,
        standing(files, index, note, h, &known),
        citations(files, index, note),
        h.code
    );
    let doubt = known.warning(&h.code);
    (line, doubt.map_or(String::new(), |d| format!("  {d}\n")))
}

/// All lists of situations to try for a file, with their titles.
pub(crate) fn situations(files: &Snapshot, index: &Index, path: &str) -> String {
    let from: BTreeSet<_> = index.about(path).map(|l| l.from.as_str()).collect();
    let all = from.into_iter().filter(|p| is_situations(files, p));
    let all = all.filter_map(|p| {
        let text = files.text(p)?;
        let (line, doubt) = titled(files, index, p, text, &Header::parse(text).ok()?.0);
        Some(format!("Situations to try for {path}: {line}\n{doubt}"))
    });
    all.collect()
}

/// Whether an agent was already shown a note of one of these types because of a file.
fn told<'a>(rows: impl IntoIterator<Item = &'a Row>, path: &str, kinds: &[&str]) -> bool {
    let kind = |note: &str| Code::of_file(note).is_some_and(|c| kinds.contains(&c.kind));
    let mut rows = rows.into_iter();
    rows.any(|r| r.event == Event::Shown && r.detail == path && kind(&r.target))
}

/// One line with the number of findings about a file and the newest that `seen` does not know.
/// Only its title, because a finding describes what was seen once, and the agent can judge from
/// that whether to open it.
pub(crate) fn finding(
    files: &Snapshot,
    index: &Index,
    path: &str,
    seen: impl Fn(&str) -> bool,
) -> Option<(String, Vec<(String, bool)>)> {
    if Code::of_file(path).is_some() {
        return None;
    }
    let from: BTreeSet<_> = index.about(path).map(|l| l.from.as_str()).collect();
    let found = from.into_iter().filter(|p| is_finding(files, p));
    let mut all: Vec<_> = found
        .filter_map(|p| Some((Header::parse(files.text(p)?).ok()?.0, p)))
        .collect();
    // The id begins with the time at which the note was created.
    all.sort_by_key(|(h, p)| {
        let text = files.text(p).unwrap_or_default();
        (Standing::of(files, text, h).useless(path), Reverse(h.id))
    });
    let at = all.iter().position(|(_, p)| !seen(p))?;
    let (h, note) = &all[at];
    let which = match (all.len(), at) {
        (1, _) => "",
        (_, 0) if all.iter().all(|(other, _)| other.id <= h.id) => ", the newest",
        (_, 0) => ", the newest that was of use here",
        // Whoever changes a function hears only of those about it, and there can be newer ones.
        _ => ", one that you have not seen",
    };
    let rest = match all.len() {
        1 => String::new(),
        _ => format!(". All: undercar links {path}"),
    };
    let old = stale(index, note);
    let words = citations(files, index, note);
    let known = Standing::of(files, files.text(note)?, h);
    let status = match h.status.as_str() {
        "current" => "",
        status => &format!("{status}, "),
    };
    let doubt = known
        .warning(&h.code)
        .map_or(String::new(), |d| format!("  {d}\n"));
    let line = format!(
        "{} about {path}{which}: {} [{status}{}{words}] Open it if it matters here: undercar read {}{rest}\n{doubt}",
        count(all.len(), "finding"),
        h.title,
        standing(files, index, note, h, &known),
        h.code
    );
    Some((line, vec![((*note).to_owned(), old)]))
}

/// Whether a finding is about an attempt that did not work out. The label alone says nothing,
/// because the template has it too.
pub(crate) fn was_dropped(note: &str) -> bool {
    let (text, reasons) = after_label(note, "Dropped because").unwrap_or_default();
    !text.is_empty() || !reasons.is_empty()
}

/// The types that explain what is there: concept and code note.
const EXPLAIN: [&str; 2] = ["010", "030"];

/// Whether notes of this type come up at the files that they name. A handoff comes at the start,
/// and a design or a piece of research only to whoever asks.
pub fn comes_with_files(path: &str) -> bool {
    Code::of_file(path).is_some_and(|c| {
        let own = ["110", "120", "410", SITUATIONS].contains(&c.kind) || c.kind.starts_with('5');
        own || RULES.contains(&c.kind) || EXPLAIN.contains(&c.kind)
    })
}

/// One line for an agent that starts to work on a file: the runbook that shows how to try it, the
/// newest attempt that was dropped, the situations to try and the note that explains how it works.
/// Only titles, because all can be out of date. None has to be looked for, because nobody searches
/// for what they don't know about. Those in `near` come first.
pub(crate) fn practice(
    files: &Snapshot,
    index: &Index,
    path: &str,
    near: &BTreeSet<String>,
    seen: impl Fn(&str) -> bool,
) -> Option<(String, Vec<(String, bool)>)> {
    if Code::of_file(path).is_some() {
        return None;
    }
    let links = index.about(path).filter(|l| l.origin == Origin::Files);
    let from: BTreeSet<_> = links.map(|l| l.from.as_str()).collect();
    let new = from.into_iter().filter(|p| !seen(p));
    let new = new.filter(|p| role(files, p) == Role::Note);
    let new = new.filter_map(|p| {
        let text = files.text(p)?;
        Some((p, text, Header::parse(text).ok()?.0))
    });
    let (mut runbooks, mut dropped) = (Vec::new(), Vec::new());
    let (mut situations, mut explained) = (Vec::new(), Vec::new());
    for (note, text, header) in new {
        if Code::of_file(note).is_some_and(|c| c.kind == "110") {
            runbooks.push((note, text, header));
        } else if is_finding(files, note) && was_dropped(text) {
            dropped.push((note, text, header));
        } else if is_situations(files, note) {
            situations.push((note, text, header));
        } else if Code::of_file(note).is_some_and(|c| EXPLAIN.contains(&c.kind)) {
            explained.push((note, text, header));
        }
    }
    // The one that is about the fewest files fits best.
    for all in [&mut runbooks, &mut situations, &mut explained] {
        all.sort_by_cached_key(|(note, text, h)| {
            let known = Standing::of(files, text, h);
            let wide = index.from(note).filter(|l| l.origin == Origin::Files);
            let checked = known.checked.map(str::to_owned);
            let last = (wide.count(), Reverse(checked), *note);
            let mut apart = index.about(path).filter(|l| l.from == **note);
            let apart = apart.all(|l| l.lines.is_some());
            let first = (!near.contains(*note), known.useless(path));
            (first, known.doubt.is_some(), apart, last)
        });
    }
    // The id begins with the time at which the note was created.
    dropped.sort_by_cached_key(|(note, text, h)| {
        let known = Standing::of(files, text, h);
        (!near.contains(*note), known.useless(path), Reverse(h.id))
    });
    let (mut parts, mut told, mut doubts) = (Vec::new(), Vec::new(), String::new());
    let all = [
        ("Runbook", runbooks),
        ("Tried before and dropped", dropped),
        (SITUATIONS_LINE, situations),
        ("Explained in", explained),
    ];
    for (what, notes) in all {
        let Some((note, text, h)) = notes.first() else {
            continue;
        };
        let (line, doubt) = titled(files, index, note, text, h);
        // Each of them can hold what breaks this change.
        let more = match notes.len() - 1 {
            more if more > 0 && what == SITUATIONS_LINE => {
                format!(" ({more} more: undercar links {path})")
            }
            _ => String::new(),
        };
        parts.push(format!("{what}: {line}{more}"));
        doubts += &doubt;
        told.push(((*note).to_owned(), stale(index, note)));
    }
    // Whoever goes on with this branch would otherwise write the same note again.
    for later in files.later.iter().filter(|l| l.own && l.is_new()) {
        if !seen(&later.place) && later.is_about(path) {
            parts.push(format!(
                "New and waiting for the code of this branch: {}",
                later.place
            ));
            told.push((later.place.clone(), false));
        }
    }
    (!parts.is_empty()).then(|| (format!("For {path}. {}\n{doubts}", parts.join(". ")), told))
}

/// What an agent hears about how to test a file.
struct Testing {
    text: String,
    /// The runbook, if it is new to the agent, and whether it is out of date.
    runbook: Option<(String, bool)>,
    /// The file, and each test whose line in the runbook in second place was shown.
    hints: Vec<(String, String)>,
}

/// How to test a file: the command for its closest tests, and the runbook that shows how tests run
/// here. It comes when the file is opened. Most agents change files with a script that also runs
/// the tests, so at the change it is too late. `rows` are what this agent did and was shown.
fn testing(files: &Snapshot, index: &Index, path: &str, rows: &[&Row]) -> Option<Testing> {
    let hinted = |target: &str, note: &str| {
        let mut hints = rows.iter().filter(|r| r.event == Event::Hint);
        hints.any(|r| r.target == target && r.detail == note)
    };
    // A test is its own test, and an agent that opens one knows that.
    if Code::of_file(path).is_some() || symbols::is_test(path) || hinted(path, "") {
        return None;
    }
    let (tests, command) = related::to_run(files, index, path);
    // An agent may run what it reads.
    let command = command.filter(|c| others::plain(c));
    if command.is_none() && tests.is_empty() {
        return None;
    }
    let how = match command {
        Some(command) => {
            let names: Vec<_> = tests.iter().map(String::as_str).collect();
            let left = related::left(files, &command, &names);
            match left.is_empty() {
                true => command,
                false => format!("{command} (and in another package: {})", left.join(", ")),
            }
        }
        None => tests.join(", "),
    };
    let mut text = format!("Tests closest to {path}: {how}\n");
    let mut hints = vec![(path.to_owned(), String::new())];
    let mut new = None;
    let runbook = related::runbook(files, path, |_, text, h| {
        let known = Standing::of(files, text, h);
        known.doubt.is_none() && !known.idle(path)
    });
    if let Some((note, says, h)) = runbook {
        if !rows.iter().any(|r| r.file() == Some(note)) {
            let known = Standing::of(files, says, &h);
            let _ = writeln!(
                text,
                "How tests run here: {} [{}{}] undercar read {}",
                h.title,
                standing(files, index, note, &h, &known),
                citations(files, index, note),
                h.code
            );
            new = Some((note.to_owned(), stale(index, note)));
        }
        // Such as how long one of them takes. Each test brings one line, and only once.
        let mut lines = Vec::new();
        for test in tests.iter().filter(|t| !hinted(t, note)) {
            if let Some(line) = says.lines().find(|l| l.contains(test.as_str())) {
                hints.push((test.clone(), note.to_owned()));
                if !lines.contains(&line) {
                    lines.push(line);
                }
            }
        }
        for line in lines {
            let line = line.replace("**", "").replace('`', "");
            let line = short(line.trim_start_matches(['-', '*', ' ']), LEAD);
            let _ = writeln!(text, "{} says: {line}", h.code);
        }
    }
    Some(Testing {
        text,
        runbook: new,
        hints,
    })
}

/// Everything that an agent sees about a file it did not see before: a few lines each, and the
/// notes in them. `mine` is what it did so far. A task can have brought the lines about runbooks and
/// findings before, and then the next best note must not follow.
fn of_file<'a>(
    files: &Snapshot,
    index: &Index,
    path: &str,
    near: &BTreeSet<String>,
    mine: impl Iterator<Item = &'a Row> + Clone,
    seen: impl Fn(&str) -> bool,
) -> Vec<(String, Vec<(String, bool)>)> {
    let kinds = ["110", "410", SITUATIONS, "010", "030"];
    let practice = match told(mine.clone(), path, &kinds) {
        true => None,
        false => practice(files, index, path, near, &seen),
    };
    // An attempt that was dropped is a finding too, and one line about it is enough.
    let named = |note: &str| {
        let mut here = practice.iter().flat_map(|(_, notes)| notes);
        here.any(|(n, _)| n == note)
    };
    let finding = match told(mine, path, &["410"]) {
        true => None,
        false => finding(files, index, path, |n| seen(n) || named(n)),
    };
    let first = [
        about(files, index, path, near, &seen),
        undecided(files, index, path, &seen),
    ];
    let all = first.into_iter().chain([practice, finding]);
    all.flatten().collect()
}

/// The open questions about a file that `seen` does not know. They have a place of their own, or
/// a file with many rules would hide them.
pub(crate) fn undecided(
    files: &Snapshot,
    index: &Index,
    path: &str,
    seen: impl Fn(&str) -> bool,
) -> Option<(String, Vec<(String, bool)>)> {
    let from: BTreeSet<_> = index.about(path).map(|l| l.from.as_str()).collect();
    let open = |p: &&str| is_question(p) && role(files, p) == Role::Note && !seen(p);
    let all: Vec<_> = from.into_iter().filter(open).collect();
    let (mut out, mut told) = (String::new(), Vec::new());
    for note in all.iter().take(OPEN) {
        out += &line(files, index, note, Some(path)).unwrap_or_default();
        told.push(((*note).to_owned(), stale(index, note)));
    }
    if all.len() > OPEN {
        let _ = writeln!(
            out,
            "{} more: undercar interview",
            count(all.len() - OPEN, "open question")
        );
    }
    (!out.is_empty()).then_some((out, told))
}

/// What was tried in these files and taken back, and which of them nothing is known about, so
/// that nobody has to look.
fn tried(files: &Snapshot, index: &Index, paths: &[&str]) -> String {
    // Without a full history nothing is said about it.
    let reverts = history::reverts(files, paths).ok();
    let noted = files.texts().any(|(p, _)| binding(files, p));
    // A finding has a line of its own, and two lines about one file are too many.
    let known = |note: &str| {
        binding(files, note)
            || is_finding(files, note)
            || is_situations(files, note)
            || is_question(note)
    };
    let mut out = String::new();
    for path in paths {
        let revert = reverts.as_ref().map(|r| r.get(*path));
        if let Some(Some(Revert::Stands(c))) = revert {
            let _ = writeln!(
                out,
                "Reverted in {path} on {}: \"{}\". Why: git show {}",
                c.day,
                c.subject,
                &c.commit[..7]
            );
            continue;
        }
        let code = symbols::names(path, "").is_some();
        if noted && code && !index.about(path).any(|l| known(&l.from)) {
            let none = if matches!(revert, Some(None)) {
                ", and no revert in 12 months"
            } else {
                ""
            };
            let _ = writeln!(
                out,
                "{path}: no rule, decision or planned work is about it{none}."
            );
        }
    }
    out
}

/// Says that the rules come by themselves. Without this, agents search for them.
fn no_search(files: &Snapshot, index: &Index) -> Option<String> {
    let notes = files.texts().map(|(p, _)| p);
    let notes = notes.filter(|p| binding(files, p));
    let is_task = |p: &str| Code::of_file(p).is_some_and(|c| c.kind == "120");
    let (with, without): (Vec<_>, Vec<_>) = notes
        .filter(|p| !is_task(p))
        .partition(|p| index.from(p).any(|l| l.origin == Origin::Files));
    if with.is_empty() {
        return None;
    }
    let mut out = format!(
        "Undercar has {} about files of this repository. You see them when you open such a file, so there is no need to search for them.",
        count(with.len(), "rule or decision").replace("rule or decisions", "rules and decisions")
    );
    if !without.is_empty() {
        out += &match without.len() {
            1 => " 1 other names no file. `undercar search` finds it.".to_owned(),
            n => format!(" {n} others name no file. `undercar search` finds them."),
        };
    }
    out.push('\n');
    Some(out)
}

/// What a task still has to meet.
fn open_requirements(files: &Snapshot, path: &str) -> Option<String> {
    let task = Code::of_file(path).is_some_and(|c| c.kind == "120");
    if !task {
        return None;
    }
    let (all, hold) = plan::open(files, path);
    if all.is_empty() && hold == 0 {
        return None;
    }
    let mut out = format!("The task is done when ({path}):\n");
    for one in all.iter().take(REQUIREMENTS) {
        let _ = writeln!(out, "- {}", short(one, LEAD));
    }
    if all.len() > REQUIREMENTS {
        let _ = writeln!(out, "{} more in that file", all.len() - REQUIREMENTS);
    }
    if hold > 0 {
        let _ = writeln!(
            out,
            "{hold} more about the code hold here. undercar check compares all with the main branch"
        );
    }
    Some(out)
}

/// The newest unfinished handoffs, which an agent wrote for the next one.
pub(crate) fn handoffs(files: &Snapshot, index: &Index) -> Option<(String, Vec<String>)> {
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
    let others = Others::new(files.root());
    let mut out = "Unfinished work that an earlier agent handed over:\n".to_owned();
    for (_, days, path, text, h) in found.iter().take(2) {
        let age = match days {
            0 => "today".to_owned(),
            n => count(usize::try_from(*n).ok()?, "day") + " ago",
        };
        let lead = lead(text, 2 * LEAD).unwrap_or_default();
        let _ = writeln!(out, "- {} {} {lead} ({path}, {age})", h.code, h.title);
        if let Some(failed) = labelled(text, "Did not work") {
            let _ = writeln!(out, "  Did not work: {}", short(&failed, LEAD));
        }
        let after = others
            .as_ref()
            .and_then(|o| since::after(files, index, o, path));
        out += &after.unwrap_or_default();
    }
    out += "Once it is done, run undercar archive CODE.\n";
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
/// way, so only the disk tells, and Git says whether it was the agent.
///
/// Also returns the files that nobody can judge yet. A line about them now would hide the change.
fn changed_on_disk(log: &Log) -> (Vec<Row>, BTreeSet<String>) {
    let about = |r: &&Row| r.file().is_some() || r.event == Event::Renewed;
    let last: BTreeMap<_, _> = log
        .rows
        .iter()
        .filter(about)
        .map(|r| (&*r.target, r))
        .collect();
    let mut files = Vec::new();
    for (path, last) in last {
        let time = fs::metadata(log.here.root.join(path)).and_then(|m| m.modified());
        let Ok(time) = time else { continue };
        // A tool that was logged as changing the file did so a moment after its line.
        let tool = last.event == Event::Change && !last.tool.is_empty();
        let own = Duration::from_secs(if tool { 60 } else { 0 });
        if last.before(time).is_some_and(|after| after > own) {
            files.push(Written { path, last, time });
        }
    }
    let Some(own) = touched::by_agent(log, &files) else {
        let later = files.iter().map(|f| f.path.to_owned());
        return (Vec::new(), later.collect());
    };
    let rows = files.iter().map(|file| Row {
        agent: file.last.agent.clone(),
        target: file.path.into(),
        detail: "seen on disk".into(),
        ..log.row(match own.contains(file.path) {
            true => Event::Change,
            false => Event::Renewed,
        })
    });
    (rows.collect(), BTreeSet::new())
}

/// The first line of a session.
fn start_row(input: &Value, log: &Log) -> Row {
    // Each client keeps its sessions in a folder of its own.
    let client = match input["transcript_path"].as_str().unwrap_or_default() {
        p if p.contains(".codex") => "codex",
        p if p.contains(".claude") => "claude",
        _ => "",
    };
    Row {
        tool: client.into(),
        // The number changes rarely, so a build can also name its commit.
        detail: match option_env!("UNDERCAR_COMMIT").filter(|c| !c.is_empty()) {
            Some(commit) => format!("undercar {} {commit}", env!("CARGO_PKG_VERSION")),
            None => format!("undercar {}", env!("CARGO_PKG_VERSION")),
        },
        ..log.row(Event::Start)
    }
}

fn off(files: &Snapshot) -> bool {
    files.config.as_ref().is_some_and(|c| !c.file_open)
}

pub(crate) fn shown(log: &Log, tool: &str, note: &str, file: &str, result: &str) -> Row {
    Row {
        tool: tool.into(),
        target: note.into(),
        detail: file.into(),
        result: result.into(),
        ..log.row(Event::Shown)
    }
}

fn age(old: bool) -> &'static str {
    if old { "outdated" } else { "current" }
}

/// The guides for any task, and the names of those that nothing brings up, so that an agent knows
/// which one to ask for. Also returns the paths of the guides that it shows.
fn choice(files: &Snapshot) -> (String, Vec<String>) {
    let (all, others): (Vec<_>, Vec<_>) = guides::all(files).into_iter().partition(Guide::quiet);
    let mut others: Vec<_> = others.into_iter().filter(|g| g.at_task).collect();
    // The rest of the notes makes sense only with this one, so it is never the one left out.
    others.sort_by_key(|g| (g.name != "start", g.place()));
    let mut out = briefs(files, &others);
    let told = others.into_iter().map(|g| g.path).collect();
    let kinds = skills::kinds(files);
    let skills = match kinds.is_empty() {
        true => String::new(),
        false => format!(
            "Skills for a kind of task: undercar skill KIND, such as {}. All {}: undercar skill\n",
            kinds[..kinds.len().min(3)].join(", "),
            kinds.len()
        ),
    };
    if !all.is_empty() {
        out += "Guides for a kind of task. Read the one that fits before you start, with undercar guide NAME:\n";
    }
    for guide in all.iter().take(CHOICE) {
        let _ = writeln!(
            out,
            "- {}: when {}{}",
            guide.name,
            short(&guide.when, LEAD),
            guide.mark()
        );
    }
    if all.len() > CHOICE {
        let _ = writeln!(out, "{} more: undercar guide", all.len() - CHOICE);
    }
    (out + &skills, told)
}

/// What an agent gets of these guides without asking, and only the names of those that are too much.
fn briefs<'a>(files: &Snapshot, guides: impl IntoIterator<Item = &'a Guide>) -> String {
    let mut out = String::new();
    for guide in guides {
        let text = guide.brief(files);
        if out.len() + text.len() <= GUIDES {
            out += &text;
        } else {
            let name = &guide.name;
            let _ = writeln!(out, "Another guide fits too: undercar guide {name}");
        }
    }
    out
}

/// The guides for files that are being opened and for a command, without those that `seen`
/// knows. Returns their paths with the file or command that brought each up.
fn guiding(
    files: &Snapshot,
    paths: &[&String],
    command: Option<&str>,
    seen: impl Fn(&str) -> bool,
) -> (String, Vec<(String, String)>) {
    let mut found = Vec::new();
    for guide in guides::all(files) {
        let file = paths.iter().find(|p| guide.about(p));
        let by = file.map(|p| (*p).clone());
        let by = by.or_else(|| Some(guide.called(command?)?.to_owned()));
        if let Some(by) = by.filter(|_| !seen(&guide.path)) {
            found.push((guide, by));
        }
    }
    let out = briefs(files, found.iter().map(|(guide, _)| guide));
    let told = found.into_iter().map(|(guide, by)| (guide.path, by));
    (out, told.collect())
}

/// What to say when a person gives the agent a task, before it does anything.
fn asked(input: &Value, cwd: &Path, log: &Log) -> Result<(Option<String>, Vec<Row>)> {
    const TOOL: &str = "task";
    let prompt = input["prompt"].as_str().unwrap_or_default();
    let first = log.starts();
    let moved = !first && since::moved(log);
    let mut rows = Vec::new();
    if first {
        rows.push(start_row(input, log));
    } else if !moved
        && names(prompt).is_empty()
        && codes::find(prompt).next().is_none()
        && !taken_over(log, "")
    {
        // An answer such as "yes" names nothing.
        return Ok((None, rows));
    }
    let files = Snapshot::worktree_in(&log.here.root)?;
    if files.config.as_ref().is_some_and(|c| !c.task) {
        return Ok((None, rows));
    }
    let index = Index::build(&files);
    let mut text = String::new();
    if first {
        rows.extend(since::mark(log));
    } else if moved {
        let (words, told) = since::news(log, &files, &index)?;
        text += &words;
        rows.extend(told);
    }
    if first && let Some((words, told)) = handoffs(&files, &index) {
        text += &words;
        rows.extend(told.iter().map(|n| shown(log, TOOL, n, "", "")));
    }
    let mine = log.rows.iter().filter(|r| r.agent.is_empty());
    let seen: HashSet<&str> = mine.filter_map(Row::file).collect();
    let mut free = (String::new(), Vec::new());
    // The agent can have gone over to another branch since the last time.
    if let Some((words, path)) = need::told(&files).filter(|(_, p)| !seen.contains(p.as_str())) {
        text += &words;
        rows.push(shown(log, TOOL, &path, "", ""));
    } else if first {
        text += &unrecorded(&files, log, &log.rows, false, &mut rows);
        free = tasks::brief(&files);
    }
    let named = mentioned(prompt, cwd, &files, &log.here.root);
    // Whoever is given a task does not look for one.
    if !named.iter().any(|p| tasks::is_task(p)) {
        text += &free.0;
        rows.extend(free.1.into_iter().map(|target| Row {
            tool: TOOL.into(),
            target,
            detail: tasks::TOLD.into(),
            ..log.row(Event::Hint)
        }));
    }
    let (notes, paths): (Vec<_>, Vec<_>) = named.iter().partition(|p| Code::of_file(p).is_some());
    let mut last = String::new();
    let asked: Vec<_> = notes.iter().take(NOTES).map(|n| n.as_str()).collect();
    for note in notes.into_iter().take(NOTES) {
        let new = !seen.contains(note.as_str()) && !rows.iter().any(|r| r.target == *note);
        if !new || !(binding(&files, note) || is_question(note)) {
            continue;
        }
        text += &line(&files, &index, note, None).unwrap_or_default();
        let known = |p: &str| seen.contains(p) || rows.iter().any(|r| r.target == p);
        text += &elsewhere(&files, &index, note, &asked, known);
        last += &open_requirements(&files, note).unwrap_or_default();
        last += &tasks::how(&files, note).unwrap_or_default();
        rows.push(shown(log, TOOL, note, "", age(stale(&index, note))));
    }
    for path in paths.into_iter().take(FILES) {
        let known = |note: &str| seen.contains(note) || rows.iter().any(|r| r.target == note);
        let mine = log.rows.iter().filter(|r| r.agent.is_empty());
        let both = of_file(&files, &index, path, &BTreeSet::new(), mine, known);
        for (words, told) in both {
            text += &words;
            rows.extend(
                told.iter()
                    .map(|(n, old)| shown(log, TOOL, n, path, age(*old))),
            );
        }
        let mine = log.rows.iter().filter(|r| r.agent.is_empty());
        let mine: Vec<_> = mine.chain(&rows).collect();
        if let Some(found) = testing(&files, &index, path, &mine) {
            text += &found.text;
            let note = found.runbook.iter();
            rows.extend(note.map(|(n, old)| shown(log, TOOL, n, path, age(*old))));
            rows.extend(found.hints.into_iter().map(|(target, detail)| Row {
                tool: TOOL.into(),
                target,
                detail,
                ..log.row(Event::Hint)
            }));
        }
    }
    let mine = log.rows.iter().filter(|r| r.agent.is_empty());
    if heard(&rows) && !heard(mine) {
        text += OBJECT;
    }
    if first {
        let (words, told) = choice(&files);
        text += &words;
        rows.extend(told.iter().map(|g| shown(log, TOOL, g, "", "")));
    }
    if first && !off(&files) {
        text += &no_search(&files, &index).unwrap_or_default();
    }
    if first {
        let folder = secrets::folder(&log.here.root, cwd);
        text += &secrets::brief(&files, &folder).unwrap_or_default();
    }
    text += &last;
    Ok(((!text.is_empty()).then_some(text), rows))
}

/// Whether the branch has a record that this agent does not know, as after a change of branch.
fn taken_over(log: &Log, agent: &str) -> bool {
    let known = |path: &str| {
        let mut mine = log.rows.iter().filter(|r| r.agent == agent);
        mine.any(|r| r.file() == Some(path))
    };
    need::waiting(&log.here.root).is_some_and(|path| !known(&path))
}

/// Asks for the record that the branch lacks, once in a session.
fn unrecorded(
    files: &Snapshot,
    log: &Log,
    said: &[Row],
    late: bool,
    rows: &mut Vec<Row>,
) -> String {
    if said.iter().any(|r| r.event == Event::Unrecorded) {
        return String::new();
    }
    let Some((words, target)) = need::missing(files, late) else {
        return String::new();
    };
    rows.push(Row {
        target,
        ..log.row(Event::Unrecorded)
    });
    words
}

/// What to say again after the client shortened its history: the rules that the agent was shown,
/// first those for files that it changed, and what its task still has to meet.
fn again(log: &Log) -> Result<(Option<String>, Vec<Row>)> {
    const TOOL: &str = "compact";
    let mine: Vec<_> = log.rows.iter().filter(|r| r.agent.is_empty()).collect();
    let told = mine.iter().filter(|r| r.event == Event::Shown);
    let (rules, others): (Vec<&Row>, Vec<&Row>) = told.partition(|r| is_rule(&r.target));
    let settings = settings(&log.here.root);
    let guide = |p: &str| settings.as_ref().is_some_and(|c| c.is_guide(p));
    let (guides, others): (Vec<&Row>, Vec<&Row>) = others.iter().partition(|r| guide(&r.target));
    let guides: BTreeSet<_> = guides
        .iter()
        .filter_map(|r| r.target.rsplit('/').next())
        .collect();
    // The task itself was named, so no file brought it up.
    let tasks = others.iter().filter(|r| r.detail.is_empty());
    let tasks: BTreeSet<_> = tasks.map(|r| r.target.as_str()).collect();
    let files = Snapshot::worktree_in(&log.here.root)?;
    if off(&files) {
        return Ok((None, Vec::new()));
    }
    let index = Index::build(&files);
    let changed = |file: &str| {
        let mut all = mine.iter().filter(|r| r.event == Event::Change);
        all.any(|r| r.target == file)
    };
    let (mut order, mut unique) = (rules, HashSet::new());
    order.reverse();
    order.sort_by_key(|r| !changed(&r.detail));
    order.retain(|r| binding(&files, &r.target) && unique.insert(&r.target));
    let (mut text, mut rows) = (String::new(), Vec::new());
    for row in order.iter().take(AGAIN) {
        // The code may have changed since the note was shown.
        text += &line(&files, &index, &row.target, None).unwrap_or_default();
        let old = age(stale(&index, &row.target));
        rows.push(shown(log, TOOL, &row.target, &row.detail, old));
    }
    if !text.is_empty() {
        text.insert_str(0, "Rules that you saw before the history was shortened:\n");
    }
    if order.len() > AGAIN {
        let _ = writeln!(text, "{} more came with other files", order.len() - AGAIN);
    }
    for task in tasks {
        text += &open_requirements(&files, task).unwrap_or_default();
    }
    // Work that outlasts one history is work that somebody may have to take over.
    if let Some((words, path)) = need::told(&files) {
        text += &words;
        rows.push(shown(log, TOOL, &path, "", ""));
    } else {
        text += &unrecorded(&files, log, &log.rows, true, &mut rows);
    }
    for guide in guides {
        let name = guide.trim_end_matches(".md");
        let _ = writeln!(
            text,
            "You got the guide {name} before the history was shortened. undercar guide {name} prints it again."
        );
    }
    Ok(((!text.is_empty()).then_some(text), rows))
}

/// Whether the header of a note names a function of this file. To read all links takes ten times as
/// long, and that would slow down each change.
fn by_function(root: &Path, path: &str) -> bool {
    fn holds(folder: &Path, name: &str) -> bool {
        let all = fs::read_dir(folder).into_iter().flatten().flatten();
        let mut all = all.filter_map(|e| Some((e.file_type().ok()?, e.path())));
        // A link could lead back to a folder above.
        all.any(|(kind, p)| match kind.is_dir() {
            true => holds(&p, name),
            false => {
                kind.is_file()
                    && p.extension().is_some_and(|e| e == "md")
                    && fs::read_to_string(p).is_ok_and(|t| {
                        let t = t.replace("\r\n", "\n");
                        t.split_once("\n---\n")
                            .is_some_and(|(h, _)| h.contains(name))
                    })
            }
        })
    }
    let name = format!("{path}#");
    settings(root).is_none_or(|c| holds(&root.join(c.notes), &name))
}

/// The functions of a file that this call is about to change, and where.
fn touched(
    input: &Value,
    path: &str,
    cwd: &Path,
    log: &Log,
) -> (BTreeSet<String>, BTreeSet<Change>) {
    // Serena's `insert_after_symbol` names a function that stays as it is.
    let tool = input["tool_name"].as_str().unwrap_or_default();
    if tool.ends_with("insert_after_symbol") || tool.ends_with("insert_before_symbol") {
        return Default::default();
    }
    let input = &input["tool_input"];
    let Ok(text) = fs::read_to_string(log.here.root.join(path)) else {
        return Default::default();
    };
    let at = input["command"].as_str().map(|c| walk(c, cwd).1);
    let at = at.as_deref().unwrap_or(cwd);
    let is_file = |word: &str| inside(word, at, &log.here.root).as_deref() == Some(path);
    edited::functions(path, &text, input, is_file)
}

/// The notes that name a function which one of these changes is in.
fn near(index: &Index, path: &str, changes: &BTreeSet<Change>) -> BTreeSet<String> {
    let hit = |l: &&Link| {
        let mut all = changes.iter();
        l.lines.is_some_and(|have| all.any(|c| c.within(have)))
    };
    let found = index.about(path).filter(hit);
    found.map(|l| l.from.clone()).collect()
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
    // Nothing is known about a new file yet, but a guide can be for it.
    let fresh = match changes(tool) {
        true => created(&input["tool_input"], cwd, &log.here.root),
        false => Vec::new(),
    };
    let (mut rows, later) = changed_on_disk(log);
    let mut first = log.starts();
    if first {
        rows.push(Row {
            agent: agent.into(),
            ..start_row(input, log)
        });
    }
    let command = input["tool_input"]["command"].as_str();
    let command = command.filter(|c| !c.contains("*** Begin Patch"));
    // An agent that asked for a guide itself has read it.
    let asked = |path: &str| {
        let mut mine = log.rows.iter().filter(|r| r.agent == agent);
        mine.any(|r| {
            r.event == Event::Call
                && r.tool == "guide"
                && path.ends_with(&format!("/{}.md", r.target))
        })
    };
    let mut guided = command.map_or(Vec::new(), |c| guides::called(&log.here.root, c));
    guided.retain(|p| !seen.contains(p.as_str()) && !asked(p));
    if let Some(command) = command {
        rows.push(row(Event::Run, &programs(command).join(" ")));
    }
    let event = match changes(tool) {
        true => Event::Change,
        false => Event::Open,
    };
    // A file beyond the first few does not count as seen, so it can still bring up its notes.
    let counts = |p: &&String| seen.contains(p.as_str()) || new.contains(p);
    let judged = |p: &&String| event == Event::Change || !later.contains(*p);
    let known = paths.iter().filter(counts).filter(judged);
    rows.extend(known.map(|p| row(event, p)));
    rows.extend(fresh.iter().map(|p| row(Event::New, p)));
    // The agent has seen the notes about a function once it changed it.
    let knows = |rows: &[Row], path: &str, name: &str| {
        let mut mine = rows.iter().filter(|r| r.agent == agent);
        mine.any(|r| said_before(r, Event::Function, path, name))
    };
    let mut functions = BTreeMap::new();
    let edited = paths.iter().filter(counts).filter(|_| changes(tool));
    for path in edited.filter(|p| by_function(&log.here.root, p)) {
        let (names, places) = touched(input, path, cwd, log);
        if names.iter().any(|n| !knows(&log.rows, path, n)) {
            functions.insert(path, (names, places));
        }
    }
    let nothing = new.is_empty() && fresh.is_empty() && guided.is_empty() && functions.is_empty();
    // Undercar can arrive after the task was given, as in a cloud session that builds it first. A
    // helper's first tool doesn't count, because the agent that has the task has to hear of others.
    let late = |rows: &[Row]| {
        use Event::{Change, New, Open, Run, Start};
        let acts = |r: &Row| matches!(r.event, Start | Run | Open | Change | New);
        agent.is_empty() && !rows.iter().any(|r| r.agent.is_empty() && acts(r))
    };
    if nothing && !first && !late(&log.rows) && !taken_over(log, agent) {
        return Ok((None, rows));
    }
    let files = Snapshot::worktree_in(&log.here.root)?;
    if off(&files) {
        return Ok((None, rows));
    }
    let index = Index::build(&files);
    // Another call can have been faster in the meantime.
    let now = log.turn()?;
    if now.iter().any(|r| r.event == Event::Start) {
        first = false;
        rows.retain(|r| r.event != Event::Start);
    }
    let mine: Vec<_> = now.iter().filter(|r| r.agent == agent).collect();
    let seen: HashSet<&str> = mine.iter().filter_map(|r| r.file()).collect();
    let new: Vec<_> = new
        .into_iter()
        .filter(|p| !seen.contains(p.as_str()))
        .collect();
    functions.retain(|path, (names, _)| {
        names.retain(|n| !knows(&now, path, n));
        !names.is_empty()
    });
    let mut text = String::new();
    if first && let Some((words, told)) = handoffs(&files, &index) {
        text += &words;
        rows.extend(told.iter().map(|n| row(Event::Shown, n)));
    }
    // The agent can have gone over to another branch since the last time.
    if let Some((words, path)) = need::told(&files).filter(|(_, p)| !seen.contains(p.as_str())) {
        text += &words;
        rows.push(row(Event::Shown, &path));
    } else if first {
        text += &unrecorded(&files, log, &now, false, &mut rows);
    }
    let has_task = need::told(&files).is_some();
    if late(&now) && !has_task && files.config.as_ref().is_none_or(|c| c.task) {
        let (words, told) = tasks::brief(&files);
        text += &words;
        // A tool that names no file of the repository leaves no line, and the text came again.
        if late(&rows) {
            rows.push(row(Event::Run, ""));
        }
        rows.extend(told.into_iter().map(|target| Row {
            detail: tasks::TOLD.into(),
            ..row(Event::Hint, &target)
        }));
    }
    for path in &new {
        // After a shell command it is looked at again, because the command can build it.
        if command.is_none()
            && let Some((build, words)) = built::outdated(&log.here.root, path)
            && !mine
                .iter()
                .any(|r| said_before(r, Event::Outdated, path, &build))
        {
            text += &words;
            rows.push(Row {
                detail: build,
                ..row(Event::Outdated, path)
            });
        }
        // A note that another agent changed on disk is still new to this one.
        let own = |r: &&Row| r.agent == agent;
        let known = |note: &str| {
            let mut own = rows.iter().filter(own);
            seen.contains(note) || own.any(|r| r.file() == Some(note))
        };
        let changing = functions.get(*path);
        let near = changing.map_or_else(BTreeSet::new, |(_, places)| near(&index, path, places));
        let both = of_file(&files, &index, path, &near, mine.iter().copied(), known);
        for (words, told) in both {
            text += &words;
            rows.extend(told.into_iter().map(|(note, old)| Row {
                result: age(old).into(),
                detail: (*path).clone(),
                ..row(Event::Shown, &note)
            }));
        }
        let all: Vec<_> = mine
            .iter()
            .copied()
            .chain(rows.iter().filter(own))
            .collect();
        if let Some(found) = testing(&files, &index, path, &all) {
            text += &found.text;
            rows.extend(found.runbook.map(|(note, old)| Row {
                result: age(old).into(),
                detail: (*path).clone(),
                ..row(Event::Shown, &note)
            }));
            rows.extend(found.hints.into_iter().map(|(target, detail)| Row {
                detail,
                ..row(Event::Hint, &target)
            }));
        }
    }
    // A file that was seen before brings only what is about the function.
    for (path, (names, places)) in functions.iter().filter(|(p, _)| !new.contains(p)) {
        let near = near(&index, path, places);
        let own = |r: &&Row| r.agent == agent;
        let known = |note: &str| {
            let mut own = rows.iter().filter(own);
            !near.contains(note) || seen.contains(note) || own.any(|r| r.file() == Some(note))
        };
        let found = of_file(&files, &index, path, &near, std::iter::empty(), known);
        if !found.is_empty() {
            let names: Vec<_> = names.iter().map(String::as_str).collect();
            let _ = writeln!(text, "You are about to change {}.", names.join(", "));
        }
        for (words, told) in found {
            text += &words;
            rows.extend(told.into_iter().map(|(note, old)| Row {
                result: age(old).into(),
                detail: (*path).clone(),
                ..row(Event::Shown, &note)
            }));
        }
    }
    for (path, (names, _)) in &functions {
        rows.extend(names.iter().map(|name| Row {
            detail: name.clone(),
            ..row(Event::Function, path)
        }));
    }
    if heard(&rows) && !heard(mine.iter().copied()) {
        text += OBJECT;
    }
    let code = new.iter().filter(|p| Code::of_file(p).is_none());
    let code: Vec<_> = code.map(|p| p.as_str()).collect();
    if !code.is_empty() {
        text += &tried(&files, &index, &code);
    }
    if files.config.is_some()
        && let Some(others) = Others::new(&log.here.root)
    {
        for told in others.about(&code, others::quiet(mine.iter().copied())) {
            text += &told.text;
            rows.push(Row {
                result: told.result.into(),
                detail: told.branches,
                ..row(Event::Elsewhere, &told.path)
            });
        }
    }
    // What is said to everyone comes last, or else the few lines about the file drown in it.
    if first {
        rows.extend(since::mark(log));
        let (words, told) = choice(&files);
        text += &words;
        rows.extend(told.iter().map(|g| row(Event::Shown, g)));
    }
    let known = |p: &str| seen.contains(p) || asked(p) || rows.iter().any(|r| r.file() == Some(p));
    let opened: Vec<_> = new.iter().copied().chain(&fresh).collect();
    let (words, told) = guiding(&files, &opened, command, known);
    text += &words;
    rows.extend(told.into_iter().map(|(guide, by)| Row {
        detail: by,
        ..row(Event::Shown, &guide)
    }));
    // A later line about such a file would hide its change.
    rows.retain(|r| r.event != Event::Shown || !later.contains(&r.target));
    Ok(((!text.is_empty()).then_some(text), rows))
}

fn said_before(row: &Row, event: Event, target: &str, detail: &str) -> bool {
    row.event == event && row.target == target && row.detail == detail
}

/// What a shell command printed, and whether that is all of it. Claude Code hands over an object
/// and Codex a text. `None` while it still runs in the background.
fn printed(response: &Value) -> Option<(String, bool)> {
    if let Some(text) = response.as_str() {
        return Some((text.to_owned(), !text.contains(" truncated\u{2026}")));
    }
    if response["interrupted"] == true || !response["backgroundTaskId"].is_null() {
        return None;
    }
    let field = |name: &str| response[name].as_str().unwrap_or_default();
    // What is too long is in a file.
    if let Some(path) = response["persistedOutputPath"].as_str() {
        let small = fs::metadata(path).is_ok_and(|m| m.len() <= OUTPUT);
        let whole = small.then(|| fs::read(path).ok()).flatten()?;
        return Some((String::from_utf8_lossy(&whole).into_owned(), true));
    }
    Some((format!("{}\n{}", field("stdout"), field("stderr")), true))
}

/// What to say about a shell command that has run: that it ran no test, or used a built file that
/// is out of date. Both look like success, and each is said once.
fn after(input: &Value, cwd: &Path, log: &Log) -> Result<(Option<String>, Vec<Row>)> {
    let agent = input["agent_id"].as_str().unwrap_or_default();
    let command = input["tool_input"]["command"].as_str().unwrap_or_default();
    let root = &log.here.root;
    if !settings(root).is_none_or(|c| c.file_open) {
        return Ok((None, Vec::new()));
    }
    let mut found = Vec::new();
    // In a workspace, one name can stand for the tests of several packages. And a test can have a
    // program of its own, which counts nothing.
    let one_crate = || {
        let manifest = fs::read_to_string(cwd.join("Cargo.toml"));
        manifest.is_ok_and(|m| !m.contains("[workspace") && !m.contains("harness"))
    };
    if let Some((output, whole)) = printed(&input["tool_response"])
        && let Some(text) = ran::nothing(command, &output, whole, one_crate())
    {
        found.push((Event::Untested, String::new(), hash(command), text));
    }
    for path in named(&input["tool_input"], cwd, root) {
        if ran::uses(command, &path)
            && let Some((build, text)) = built::outdated(root, &path)
        {
            found.push((Event::Outdated, path, build, text));
        }
    }
    if found.is_empty() {
        return Ok((None, Vec::new()));
    }
    let known = log.turn()?;
    let new = |event: Event, target: &str, detail: &str| {
        let mut mine = known.iter().filter(|r| r.agent == agent);
        !mine.any(|r| said_before(r, event, target, detail))
    };
    let (mut out, mut rows) = (String::new(), Vec::new());
    for (event, target, detail, text) in found {
        if new(event, &target, &detail) {
            out += &text;
            rows.push(Row {
                agent: agent.into(),
                tool: "Bash".into(),
                target,
                detail,
                ..log.row(event)
            });
        }
    }
    Ok(((!out.is_empty()).then_some(out), rows))
}

/// Stands for a text that must not get into the log.
fn hash(text: &str) -> String {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Looks at what this session changed when its agent wants to stop. Returns why it should not yet.
fn stop(input: &Value, log: &Log) -> Result<(Option<String>, Vec<Row>)> {
    // Without a tool call nothing changed.
    let used = |r: &Row| matches!(r.event, Event::Run | Event::Open | Event::Change);
    let start = log.rows.iter().find(|r| r.event == Event::Start);
    let Some(start) = start.filter(|_| log.rows.iter().any(used)) else {
        return Ok((None, Vec::new()));
    };
    let files = Snapshot::worktree_in(&log.here.root)?;
    if files.config.as_ref().is_none_or(|c| !c.finish) {
        return Ok((None, Vec::new()));
    }
    // The first commit of a repository, or one that is gone since, leaves nothing to compare.
    let Ok(base) = files.base(Some(&start.commit)) else {
        return Ok((None, Vec::new()));
    };
    // A new commit alone changes no file, so the last answer still holds.
    let version = finish::state(&files);
    let last = log.rows.iter().rfind(|r| r.event == Event::Finish);
    let same = files.uncommitted == 0 && files.commit == *base;
    if same || last.is_some_and(|r| r.detail == version) {
        return Ok((None, Vec::new()));
    }
    let before = Snapshot::at_in(&log.here.root, &base)?;
    // Only the last run of a rule counts, and every test of it has to have passed.
    let passed = |rule: &str, version: &str| {
        let ran = |r: &&Row| r.event == Event::Rule && r.target == rule;
        let rows = log.rows.iter().rev().skip_while(|r| !ran(r));
        let mut last = rows.take_while(|r| r.event != Event::Finish).filter(ran);
        last.clone().next().is_some() && last.all(|r| r.tool == version && r.result == "passed")
    };
    let all = finish::look_again(&files, &before, TESTS, passed);
    let bad = ["failed", "skipped", "missing"];
    let told = log.rows.iter().filter(|r| r.event == Event::Rule);
    let told = told.filter(|r| bad.contains(&r.result.as_str()));
    let told: HashSet<_> = told.map(|r| &r.target).collect();
    let mut rows = Vec::new();
    let mut hold = Vec::new();
    for rule in &all.rules {
        let row = |result: &str, detail: String| Row {
            tool: rule.version.clone(),
            target: rule.path.clone(),
            result: result.into(),
            detail,
            ..log.row(Event::Rule)
        };
        rows.extend(rule.tests.iter().map(|(test, said)| {
            let result = match said {
                Said::Passed => "passed",
                Said::Failed(_) => "failed",
                Said::Skipped => "skipped",
                Said::DidNotRun(_) => "missing",
                Said::Unknown(_) => "unknown",
            };
            row(result, finish::id(test))
        }));
        if rule.wrong().is_empty() {
            continue;
        }
        if rule.tests.is_empty() {
            rows.push(row("missing", String::new()));
        }
        // Each rule is said once in a session. The agent may have a reason to leave it.
        if !told.contains(&rule.path) {
            hold.push(rule);
        }
    }
    let again = input["stop_hook_active"] == true;
    let text = (!hold.is_empty() && !again).then(|| all.message(&hold));
    rows.push(Row {
        result: if text.is_some() {
            "held back"
        } else {
            "let go"
        }
        .into(),
        detail: version,
        ..log.row(Event::Finish)
    });
    Ok((text, rows))
}

/// The code that a helper opened after it had changed, and that changed again after the helper.
fn repaired<'a>(rows: &[&'a Row]) -> BTreeSet<&'a str> {
    let code =
        |r: &Row| matches!(r.event, Event::Change | Event::New) && guides::is_code(&r.target);
    // A file seen to change on disk is logged for whoever opened it last, so that says nothing
    // about who did it.
    let writes = |r: &&&Row| code(r) && r.detail.is_empty();
    let writers: HashSet<_> = rows.iter().filter(writes).map(|r| &r.agent).collect();
    let mut changed = HashSet::new();
    // By helper: where it was last at work, and which changed files it opened.
    let mut helpers: BTreeMap<&str, (usize, BTreeSet<&str>)> = BTreeMap::new();
    for (at, row) in rows.iter().enumerate() {
        if code(row) {
            changed.insert(row.target.as_str());
        }
        let works = matches!(row.event, Event::Open | Event::Run);
        if works && !row.agent.is_empty() && !writers.contains(&row.agent) {
            let (last, opened) = helpers.entry(&row.agent).or_default();
            *last = at;
            opened.extend(changed.get(row.target.as_str()));
        }
    }
    let after = |(last, opened): (usize, BTreeSet<&'a str>)| {
        let later = rows[last..].iter().filter(|r| code(r));
        let later = later.map(|r| r.target.as_str());
        later.filter(move |t| opened.contains(t))
    };
    helpers.into_values().flat_map(after).collect()
}

/// Notes which files a helper opens before the agent has committed its change to them. What the
/// helper saw is then in no commit, so later nobody can tell what changed after it.
fn mark_open_work(log: &Log, rows: &mut [Row]) {
    // What a script changed is in the new lines, if this call is the first after it.
    let written = |r: &&Row| matches!(r.event, Event::Change | Event::New);
    let all = log.rows.iter().chain(rows.iter()).filter(written);
    let changed: HashSet<_> = all.map(|r| r.target.clone()).collect();
    let look = |r: &Row| {
        r.event == Event::Open
            && !r.agent.is_empty()
            && guides::is_code(&r.target)
            && changed.contains(&r.target)
    };
    let paths: Vec<_> = rows
        .iter()
        .filter(|r| look(r))
        .map(|r| &*r.target)
        .collect();
    if paths.is_empty() {
        return;
    }
    let open = others::uncommitted(&log.here.root, &paths);
    for row in rows.iter_mut().filter(|r| look(r)) {
        // If Git cannot tell, nobody can later.
        if open.as_ref().is_none_or(|open| open.contains(&row.target)) {
            row.result = UNCOMMITTED.into();
        }
    }
}

/// Whether a command amends a commit. A message that only speaks of it does not count.
fn amends(command: &str) -> bool {
    let mut quote = None;
    let bare = command.chars().filter(|c| {
        match quote {
            Some(open) if open == *c => quote = None,
            None if matches!(c, '"' | '\'') => quote = Some(*c),
            _ => return quote.is_none(),
        }
        false
    });
    let bare: String = bare.collect();
    bare.split_whitespace().any(|w| w == "--amend")
}

/// Asks once in a session for a second look, when the agent commits more than a small repair of
/// what a helper had looked at. Once, because each look can lead to a next repair.
fn second_look(input: &Value, log: &Log, new: &[Row]) -> Result<Option<(String, Row)>> {
    let command = input["tool_input"]["command"].as_str().unwrap_or_default();
    // An amended commit takes the place of the one that the helper saw.
    let commits = guides::runs(command, "git commit") && !amends(command);
    let helper = input["agent_id"].as_str().is_some_and(|a| !a.is_empty());
    let asked = log.rows.iter().any(|r| r.event == Event::Unreviewed);
    let root = &log.here.root;
    if !commits || helper || asked || !settings(root).is_some_and(|c| c.finish) {
        return Ok(None);
    }
    let code =
        |r: &Row| matches!(r.event, Event::Change | Event::New) && guides::is_code(&r.target);
    let rows: Vec<_> = log.rows.iter().chain(new).collect();
    let writes = |r: &&&Row| code(r) && r.detail.is_empty();
    let writers: HashSet<_> = rows.iter().filter(writes).map(|r| &r.agent).collect();
    // By file: the last look of a helper at it since it changed, and whether it changed again.
    let mut looks: BTreeMap<&str, (&Row, bool)> = BTreeMap::new();
    let mut changed = HashSet::new();
    for row in &rows {
        let path = row.target.as_str();
        if code(row) {
            changed.insert(path);
            if let Some((_, again)) = looks.get_mut(path) {
                *again = true;
            }
        } else if row.event == Event::Open
            && !row.agent.is_empty()
            && !writers.contains(&row.agent)
            && changed.contains(path)
        {
            // Whoever looks at one repaired file was sent to look at the repair, and may have read
            // the others with `git diff`, which names no file.
            if looks.get(path).is_some_and(|(_, again)| *again) {
                for look in looks.values_mut().filter(|(_, again)| *again) {
                    *look = (row, false);
                }
            }
            looks.insert(path, (row, false));
        }
    }
    looks.retain(|path, (look, again)| {
        *again && look.result != UNCOMMITTED && root.join(path).is_file()
    });
    let mut commits: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (path, (look, _)) in &looks {
        commits.entry(&look.commit).or_default().push(path);
    }
    let mut edited = BTreeMap::new();
    for (commit, files) in &commits {
        edited.extend(others::edited(root, commit, files)?);
    }
    looks.retain(|path, _| edited.contains_key(*path));
    let lines: usize = edited.values().sum();
    let first = looks.values().map(|(look, _)| look);
    let Some(first) = first.min_by_key(|r| &r.time).filter(|_| lines >= SMALL) else {
        return Ok(None);
    };
    let short = first.commit.get(..10).unwrap_or(&first.commit);
    let names = looks.keys().copied().filter(|p| others::plain(p));
    let names: Vec<_> = names.take(FILES).collect();
    let names = match (names.len(), looks.len() - names.len()) {
        (0, n) => count(n, "file"),
        (_, 0) => names.join(", "),
        (_, n) => format!("{} and {n} more", names.join(", ")),
    };
    Ok(Some((
        format!(
            "Up to {lines} lines changed in {names} after a helper had looked there. If these are repairs, they often bring faults of their own. Once they are committed, give a fresh helper what this prints, which can include other changes since then:\nundercar check --review --since {short}\nOne more look is enough, unless it finds something serious.\n"
        ),
        Row {
            result: lines.to_string(),
            ..log.row(Event::Unreviewed)
        },
    )))
}

/// Reminds an agent that commits of the rules and lists of situations about what it changed. Also a
/// helper, because it hears nothing of what the agent that sent it was told.
fn remind(input: &Value, log: &Log, new: &[Row]) -> Result<Option<(String, Vec<Row>)>> {
    let command = input["tool_input"]["command"].as_str().unwrap_or_default();
    let root = &log.here.root;
    if !guides::runs(command, "git commit") || !settings(root).is_some_and(|c| c.finish) {
        return Ok(None);
    }
    let agent = input["agent_id"].as_str().unwrap_or_default();
    // What a script changed is found out only with the next call, which can be this one.
    let rows: Vec<_> = log.rows.iter().chain(new).collect();
    let told = log.rows.iter().filter(|r| r.agent == agent);
    let told = move |note: &str| {
        let same = |r: &Row| r.event == Event::Reminded && r.target == note;
        told.clone().any(same)
    };
    let files = Snapshot::worktree_in(root)?;
    let Some((text, notes)) = remind::before_commit(&files, &rows, told) else {
        return Ok(None);
    };
    let row = |note: String| Row {
        agent: agent.into(),
        target: note,
        ..log.row(Event::Reminded)
    };
    Ok(Some((text, notes.into_iter().map(row).collect())))
}

/// Asks once in a session to save what broke the change, when the agent commits a file that changed
/// again after a helper had looked at it. At the start of a task it is forgotten by then, and at
/// the end it would take the place of the agent's report.
fn lesson(input: &Value, log: &Log, new: &[Row]) -> Result<Option<(String, Row)>> {
    let command = input["tool_input"]["command"].as_str();
    let Some(command) = command.filter(|c| guides::runs(c, "git commit")) else {
        return Ok(None);
    };
    let helper = input["agent_id"].as_str().is_some_and(|a| !a.is_empty());
    let asked = log.rows.iter().any(|r| r.event == Event::Asked);
    if helper || asked || guides::runs(command, "undercar save") {
        return Ok(None);
    }
    // What a script changed is found out only with the next call, which can be this one.
    let rows: Vec<_> = log.rows.iter().chain(new).collect();
    // The agent knows how, also where notes are part of the code and need no `save`.
    let finding = |r: &&&Row| {
        matches!(r.event, Event::Saved | Event::Change | Event::New)
            && Code::of_file(&r.target).is_some_and(|c| [SITUATIONS, "410"].contains(&c.kind))
    };
    if rows.iter().any(|r| finding(&r)) {
        return Ok(None);
    }
    let files = repaired(&rows);
    let Some(config) = settings(&log.here.root).filter(|c| c.finish && !files.is_empty()) else {
        return Ok(None);
    };
    let all = Snapshot::worktree_in(&log.here.root)?;
    let index = Index::build(&all);
    let about = |path: &&str| {
        index
            .about(path)
            .map(|l| l.from.clone())
            .collect::<Vec<_>>()
    };
    let notes: BTreeSet<_> = files.iter().flat_map(about).collect();
    let notes = notes.iter().filter(|n| is_situations(&all, n));
    let codes = notes.filter_map(|n| Some(Header::parse(all.text(n)?).ok()?.0.code));
    let codes: Vec<_> = codes.take(NOTES).collect();
    let save = config.branch.map_or("", |_| ", then undercar save");
    let place = match codes.is_empty() {
        true => "Make a note of its own".to_owned(),
        false => format!(
            "Add it to a note that fits ({}), or make one",
            codes.join(", ")
        ),
    };
    Ok(Some((
        format!(
            "Files changed after a helper looked at your work. If it found a situation that broke the change, save it now for the next agent: what to try, not how you repaired it. {place}: undercar new COMPONENT situations \"TITLE\" --file PATH{save}. If nobody else can meet it, save nothing.\n"
        ),
        log.row(Event::Asked),
    )))
}

/// What the main branch would not take from the commits of this session. Git finds that out for
/// sure, and only the agent that made them knows what both sides mean.
fn conflicts(input: &Value, log: &Log) -> Result<(Option<String>, Vec<Row>)> {
    let root = &log.here.root;
    let start = log.rows.iter().find(|r| r.event == Event::Start);
    let own = start.is_some_and(|r| r.commit != log.here.commit && others::after(root, r));
    if !own || !settings(root).is_some_and(|c| c.finish) {
        return Ok((None, Vec::new()));
    }
    let Some(others) = Others::new(root) else {
        return Ok((None, Vec::new()));
    };
    let told = |file: &String| {
        let mut all = log.rows.iter().filter(|r| r.event == Event::Elsewhere);
        all.any(|r| r.target == *file && r.result == CONFLICT)
    };
    // A Git before 2.38 cannot tell, and that is no failure of this work.
    let Ok(mut files) = others.conflicts() else {
        return Ok((None, Vec::new()));
    };
    files.retain(|f| !told(f));
    if files.is_empty() || input["stop_hook_active"] == true {
        return Ok((None, Vec::new()));
    }
    let rows = files.iter().map(|file| Row {
        target: file.clone(),
        result: CONFLICT.into(),
        ..log.row(Event::Elsewhere)
    });
    Ok((Some(others.message(&files)), rows.collect()))
}

/// Counts what cost time in this session, and writes down the numbers that are new.
fn counts(input: &Value, log: &Log) -> Vec<Row> {
    let path = input["transcript_path"].as_str().unwrap_or_default();
    let Some(counts) = client::count(Path::new(path)) else {
        return Vec::new();
    };
    let counts = counts.list().into_iter().map(|(what, n, names)| Row {
        tool: what,
        result: n.to_string(),
        detail: names,
        ..log.row(Event::Count)
    });
    let last = |new: &Row| {
        let mut old = log.rows.iter().rev();
        old.find(|r| r.event == Event::Count && r.tool == new.tool)
    };
    counts
        .filter(|new| last(new).is_none_or(|old| old.result != new.result))
        .collect()
}

/// The branch that the agent works on, if it was not logged at this commit yet.
fn branch(log: &Log) -> Option<Row> {
    let repo = snapshot::open(&log.here.root).ok()?;
    let name = repo.head_name().ok()??.shorten().to_string();
    let last = log.rows.iter().rfind(|r| r.event == Event::Branch);
    let known = last.is_some_and(|r| r.target == name && r.commit == log.here.commit);
    (!known && !matches!(name.as_str(), "main" | "master")).then(|| Row {
        target: name,
        ..log.row(Event::Branch)
    })
}

/// The runbooks that were followed and the skills that were loaded, each once per session.
fn followed(input: &Value, log: &Log) -> Vec<Row> {
    let path = input["transcript_path"].as_str().unwrap_or_default();
    let found = procedures::read(Path::new(path));
    let root = &log.here.root;
    let skills = found.skills.iter();
    let skills = skills.filter_map(|s| procedures::skill(s, root));
    let mut all: BTreeSet<_> = skills.map(|s| (Event::Skill, s)).collect();
    // Without a readable repository, the other lines about the session still count.
    if !found.scripts.is_empty()
        && settings(root).is_some()
        && let Ok(files) = Snapshot::worktree_in(root)
    {
        let runbooks = procedures::followed(&files, &found.scripts);
        all.extend(runbooks.into_iter().map(|r| (Event::Followed, r)));
    }
    let known = |(event, target): &(Event, String)| {
        let mut old = log.rows.iter();
        old.any(|r| r.event == *event && r.target == *target)
    };
    let new = all.into_iter().filter(|new| !known(new));
    let rows = new.map(|(event, target)| Row {
        target,
        ..log.row(event)
    });
    rows.collect()
}

/// What the session cost so far, by model.
fn tokens(input: &Value, log: &Log) -> Vec<Row> {
    let path = input["transcript_path"].as_str().unwrap_or_default();
    let all = ["", "helpers"]
        .into_iter()
        .zip(client::tokens(Path::new(path)));
    let rows = all.flat_map(|(agent, models)| {
        models.into_iter().map(move |(model, used)| Row {
            agent: agent.into(),
            tool: model,
            result: used.write(),
            ..log.row(Event::Used)
        })
    });
    let last = |new: &Row| {
        let same = |r: &&Row| r.event == Event::Used && r.agent == new.agent && r.tool == new.tool;
        log.rows.iter().rfind(same)
    };
    rows.filter(|new| last(new).is_none_or(|old| old.result != new.result))
        .collect()
}

pub(crate) fn settings(root: &Path) -> Option<Config> {
    let raw = fs::read_to_string(root.join(".undercar.toml")).ok()?;
    Config::parse(&raw).ok()
}

/// How the log names settings that nobody can read.
const SETTINGS: &str = "settings";

/// Why the settings cannot be read, if there are any.
fn readable(root: &Path) -> std::result::Result<(), String> {
    let path = root.join(".undercar.toml");
    match fs::read_to_string(&path) {
        // A link that leads nowhere is not found either.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !path.is_symlink() => Ok(()),
        Err(e) => Err(e.to_string()),
        Ok(raw) => Config::parse(&raw).map(drop).map_err(|e| e.to_string()),
    }
}

/// Fetches the branches of others now and then, so that the next file can bring them up.
fn fetch(log: &Log, rows: &mut Vec<Row>) {
    let last = log.rows.iter().rfind(|r| r.event == Event::Fetch);
    let age = last.and_then(|r| r.before(SystemTime::now()));
    let due = last.is_none() || age.is_some_and(|age| age > EVERY);
    let root = &log.here.root;
    // Without the line about it, the next call would start it again.
    if due
        && settings(root).is_some_and(|c| c.file_open || c.finish)
        && others::fetch(root).is_some()
    {
        rows.push(log.row(Event::Fetch));
    }
}

/// Whether to send the log on, if the repository says where to: now and then, and when the agent
/// pushes or is done, because the machine of a cloud agent can be gone soon after that.
fn shares(log: &Log, pushes: bool, done: bool) -> bool {
    if log.here.share.is_none() {
        return false;
    }
    let mark = [Event::Share, Event::Start];
    let last = log.rows.iter().rfind(|r| mark.contains(&r.event));
    let age = last.and_then(|r| r.before(SystemTime::now()));
    done || pushes || age.is_some_and(|age| age > EVERY)
}

fn join(a: Option<String>, b: Option<String>) -> Option<String> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a + &b),
        (a, b) => a.or(b),
    }
}

/// Looks after notes on branches of their own. Fetches them when a session begins, because a
/// fresh copy has none, and when a person comes back after a pause. Keeps unsaved ones before
/// a command that could delete them.
fn notes_first(input: &Value, log: &Log, paused: bool) -> Option<String> {
    let root = &log.here.root;
    let config = settings(root)?;
    config.branch.as_ref()?;
    let warn = |e: Box<dyn std::error::Error>| {
        Some(format!(
            "WARNING: {e}. Tell the person you work for before you change anything.\n"
        ))
    };
    let notes = Notes::new(root, &config).ok()?;
    if log.starts() || paused {
        // Before the newest notes arrive. Without it the agent only gets no warning about drafts.
        if !paused {
            let _ = notes.begin(input["session_id"].as_str().unwrap_or_default());
        }
        let mode = match sync::mode(root, Some(&config), "notes") {
            Ok(mode) => mode,
            Err(e) => return warn(e),
        };
        if mode == sync::Mode::Off {
            let there = root.join(&config.notes).join("CODES.md").is_file();
            return (!there).then(|| "The notes of this repository are not here, and nothing fetches them by itself. undercar sync notes does\n".into());
        }
        return match notes.sync(ARRIVE) {
            Ok(done) if done.good => None,
            Ok(done) => Some(done.text),
            Err(e) => warn(e),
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
/// `fallback` is the repository to use when the agent works in a folder without Undercar.
pub fn answer(raw: &str, fallback: Option<&Path>) -> Result<Option<String>> {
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
    let stops = event == "Stop";
    let known = match event {
        "PreToolUse" | "PostToolUse" => input["tool_target_is_remote"] != true,
        "UserPromptSubmit" => true,
        "SessionStart" => input["source"] == "compact",
        "Stop" => true,
        _ => false,
    };
    if !known {
        return Ok(None);
    }
    let used = |here: &snapshot::Here| here.root.join(".undercar.toml").is_file();
    let here = snapshot::here(cwd).ok();
    let here = here.filter(|here| fallback.is_none() || used(here));
    let Some(here) = here.or_else(|| snapshot::here(fallback?).ok()) else {
        // An agent can work in a folder without Git.
        return Ok(None);
    };
    // Before the first commit there is nothing to compare with.
    if here.commit.is_empty() {
        return Ok(None);
    }
    let log = Log::open(id, here)?;
    if let Err(why) = readable(&log.here.root) {
        let agent = input["agent_id"].as_str().unwrap_or_default();
        // While they are broken the hook writes nothing else, so another line of it means a repair.
        // Calls of Undercar come from the agent.
        let own = |r: &Row| r.event != Event::Call && r.event != Event::Failed;
        let mut mine = log.rows.iter().filter(|r| r.agent == agent);
        let last = mine.rfind(|r| own(r) || r.tool == SETTINGS);
        let same = |r: &Row| r.event == Event::Failed && r.detail == why;
        // Only the person would see an error, and the agent would go on without any rule.
        if event == "PostToolUse" || event != "SessionStart" && last.is_some_and(same) {
            return Ok(None);
        }
        log.add(&[Row {
            agent: agent.into(),
            tool: SETTINGS.into(),
            detail: why.clone(),
            ..log.row(Event::Failed)
        }])?;
        let text = format!(
            "WARNING: .undercar.toml cannot be read: {why}. Until it is repaired, you see no rule or note of this repository, and nothing checks the rules when you finish. Repair it if you broke it. If not, tell the person you work for, because this Undercar can also be too old for it.\n"
        );
        return Ok(Some(answered(event, &text)));
    }
    if event == "PostToolUse" {
        // It comes after every command, so it does nothing else.
        let (text, rows) = after(&input, cwd, &log)?;
        log.add(&rows)?;
        return Ok(text.map(|text| context(event, &text)));
    }
    let last = log.rows.last().and_then(|r| r.before(SystemTime::now()));
    let paused = event == "UserPromptSubmit" && last.is_some_and(|age| age > EVERY);
    // Both at once, because a person waits for the agent now.
    let wanted = paused && settings(&log.here.root).is_some_and(|c| c.task);
    let fetching = wanted.then(|| others::fetch(&log.here.root)).flatten();
    // Text at the end would keep the agent from stopping.
    let trouble = match stops {
        true => None,
        false => notes_first(&input, &log, wanted),
    };
    let fetched = fetching.is_some();
    if let Some(fetching) = fetching {
        others::wait(fetching, BRANCHES);
    }
    let done = match event {
        "Stop" => stop(&input, &log).and_then(|(text, mut rows)| {
            let (more, told) = conflicts(&input, &log)?;
            rows.extend(told);
            rows.extend(counts(&input, &log));
            rows.extend(tokens(&input, &log));
            rows.extend(followed(&input, &log));
            Ok((join(text, more), rows))
        }),
        "UserPromptSubmit" => asked(&input, cwd, &log),
        "SessionStart" => again(&log),
        _ => before(&input, cwd, &log).and_then(|(text, mut rows)| {
            let (more, row) = lesson(&input, &log, &rows)?.unzip();
            mark_open_work(&log, &mut rows);
            // Advice must not cost the agent what else there is to say.
            let second = second_look(&input, &log, &rows).unwrap_or_else(|e| {
                let _ = log.failed("second look", &e.to_string(), began);
                None
            });
            let (look, second) = second.unzip();
            let again = remind(&input, &log, &rows).unwrap_or_else(|e| {
                let _ = log.failed("reminder", &e.to_string(), began);
                None
            });
            let (again, told) = again.unzip();
            rows.extend(row);
            rows.extend(second);
            rows.extend(told.unwrap_or_default());
            Ok((join(join(join(text, more), look), again), rows))
        }),
    };
    let (text, mut rows) = match done {
        Ok(done) => done,
        Err(e) => {
            log.failed("hook", &e.to_string(), began)?;
            return Err(e);
        }
    };
    if let Some(row) = rows.first_mut() {
        row.ms = Some(crate::log::ms(began));
    }
    match fetched {
        true => rows.push(log.row(Event::Fetch)),
        false => fetch(&log, &mut rows),
    }
    let command = input["tool_input"]["command"].as_str();
    let pushes = command.is_some_and(|c| c.contains("git push"));
    if stops || pushes {
        rows.extend(branch(&log));
    }
    let mut said = join(trouble, text);
    // A shortened history is logged also without a text, because the agent lost what it was told.
    if said.is_some() || event == "SessionStart" {
        let length = said.as_deref().unwrap_or_default().chars().count();
        rows.push(Row {
            tool: event.into(),
            result: length.to_string(),
            ..log.row(Event::Told)
        });
    }
    // All below the line that counts what was said, because the log can be public.
    if event == "UserPromptSubmit" && settings(&log.here.root).is_some_and(|c| c.task) {
        let prompt = input["prompt"].as_str().unwrap_or_default();
        said = join(said, environment::named(id, prompt));
        said = join(said, work::begin((id, ""), cwd, Moment::Task));
    }
    if event == "SessionStart" && settings(&log.here.root).is_some_and(|c| c.task) {
        said = join(said, work::begin((id, ""), cwd, Moment::Again));
    }
    if event == "PreToolUse" && settings(&log.here.root).is_some_and(|c| c.file_open) {
        let agent = input["agent_id"].as_str().unwrap_or_default();
        // An agent can move to another project, and a helper got no task from the person. One that
        // only reads needs no limits.
        if input["tool_name"] != "Read" {
            said = join(said, work::begin((id, agent), cwd, Moment::Tool));
        }
        let warning = computer::warning((id, agent));
        let busy = warning.as_ref().and_then(|_| work::busy(cwd));
        said = join(join(said, warning), busy);
        let end = command.and_then(|c| work::end((id, agent), cwd, c));
        said = join(said, end);
    }
    let shares = shares(&log, pushes, stops && said.is_none());
    if shares {
        // Without the line about it, the next call would start it again.
        rows.push(log.row(Event::Share));
    }
    log.add(&rows)?;
    if shares {
        // It reads the file, so this has to come after the last line.
        start(&log.here.root)?;
    }
    Ok(said.map(|text| answered(event, &text)))
}

/// The answer to an event: the reason not to stop yet, or a text for the agent.
fn answered(event: &str, text: &str) -> String {
    match event {
        "Stop" => json!({ "decision": "block", "reason": text }).to_string(),
        _ => context(event, text),
    }
}

/// The answer that gives an agent a text.
fn context(event: &str, text: &str) -> String {
    json!({ "hookSpecificOutput": { "hookEventName": event, "additionalContext": text } })
        .to_string()
}
