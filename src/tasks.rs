//! The open tasks: which can start, who has the others, and what they wait for. All of it follows
//! from the notes and from Git, so nobody has to keep a second list up to date.
use crate::{
    Result, branch,
    checkout::Checkout,
    codes::Code,
    connect::{ago, now},
    header::Header,
    interview::{answer, is_question},
    links::Source,
    need::{self, Scope},
    others::{self, Left, Others},
    plan,
    report::{after_label, count, short},
    snapshot::Snapshot,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    time::Duration,
};

/// How much of one line of a list is shown, and how many such lines of a task.
const PART: usize = 160;
const LEFT: usize = 3;
/// How many tasks of others an agent hears of without asking.
const BUSY: usize = 5;
/// What the log says beside a task that an agent heard of this way.
pub(crate) const TOLD: &str = "in work";

/// For so many seconds after a fetch, the list asks for no new one.
const FRESH: u64 = 60;

struct Task<'a> {
    path: &'a str,
    text: &'a str,
    header: Header,
    /// What it waits for, in words.
    after: Vec<String>,
    /// How many open tasks wait for it.
    frees: usize,
}

pub(crate) fn is_task(path: &str) -> bool {
    Code::of_file(path).is_some_and(|c| c.kind == need::KIND)
}

/// Whether a code is that of a task or a question.
fn is_open_kind(code: &str) -> bool {
    Code::parse(code).is_some_and(|c| matches!(c.kind, need::KIND | "540"))
}

/// A task or question, also one that was put away.
type Note<'a> = (&'a str, &'a str, Header);

struct Known<'a> {
    all: Vec<Note<'a>>,
    /// Paths of those whose header cannot be read.
    broken: Vec<&'a str>,
}

impl<'a> Known<'a> {
    fn new(files: &'a Snapshot) -> Self {
        let (mut all, mut broken) = (Vec::new(), Vec::new());
        for (path, text) in files.texts().filter(|(p, _)| is_task(p) || is_question(p)) {
            match Header::parse(text) {
                Ok((header, _)) => all.push((path, text, header)),
                Err(_) if files.config.as_ref().is_some_and(|c| c.is_template(path)) => {}
                Err(_) => broken.push(path),
            }
        }
        Self { all, broken }
    }

    fn get(&self, code: &str) -> Option<&Note<'a>> {
        self.all.iter().find(|n| n.2.code == code)
    }

    /// The task or question that stands for this code now, after all that took it over.
    fn now(&self, code: &str) -> Option<&Note<'a>> {
        let mut note = self.get(code)?;
        // As many steps as there are notes, so that a circle has an end.
        for _ in &self.all {
            let new = note.2.replaced_by.as_ref().filter(|_| note.2.is_archived());
            match new.and_then(|new| self.get(new)) {
                Some(new) => note = new,
                None => break,
            }
        }
        Some(note)
    }

    /// Why a task has to wait for another note. `None` if it does not.
    fn waits(&self, code: &str) -> Option<String> {
        let Some((path, text, h)) = self.now(code) else {
            return is_open_kind(code)
                .then(|| format!("{code}, which is not here or cannot be read"));
        };
        let name = format!("{} {}", h.code, h.title);
        let put_away = |how: &str| Some(format!("a decision, because {name} was put away {how}"));
        match (is_question(path), h.is_archived()) {
            (true, _) if answer(text).is_some() => None,
            (true, false) => Some(format!("an answer to {name}")),
            // The note that took it over holds the answer, unless that is one more question.
            (true, true) if h.replaced_by.as_ref().is_some_and(|c| !is_open_kind(c)) => None,
            (true, true) => put_away("without an answer"),
            (_, false) => Some(name),
            (_, true) if h.archived.as_ref().is_some_and(|a| a.done.is_some()) => None,
            // It may have been given up, and then this task needs another look.
            _ => put_away("and not done"),
        }
    }

    /// All that a task waits for.
    fn after(&self, text: &str, h: &Header) -> Vec<String> {
        let first = h.based_on.iter().filter(|c| **c != h.code);
        first
            .filter_map(|c| self.waits(c))
            .chain(words(text))
            .collect()
    }
}

/// What a task waits for that no note stands for.
fn words(text: &str) -> Vec<String> {
    // Right below other text, the label is no paragraph of its own, and it must count all the same.
    let text = text.replace("\n**Waits for:**", "\n\n**Waits for:**");
    let (line, items) = after_label(&text, "Waits for").unwrap_or_default();
    let all = std::iter::once(line).chain(items.into_iter().map(|(_, all)| all));
    all.filter(|w| !w.is_empty())
        .map(|w| short(&w, PART))
        .collect()
}

/// The open tasks. Those that most others wait for come first, then the oldest.
fn open<'a>(known: &Known<'a>) -> Vec<Task<'a>> {
    let mut frees: BTreeMap<&str, usize> = BTreeMap::new();
    let open = || {
        let all = known.all.iter();
        all.filter(|(p, _, h)| is_task(p) && !h.is_archived())
    };
    for (_, _, h) in open() {
        let first = h.based_on.iter().filter_map(|c| known.now(c));
        let first = first.map(|n| n.2.code.as_str()).filter(|c| *c != h.code);
        for code in first.collect::<BTreeSet<_>>() {
            *frees.entry(code).or_default() += 1;
        }
    }
    let mut out: Vec<_> = open()
        .filter_map(|(path, text, h)| {
            Some(Task {
                path,
                text,
                after: known.after(text, h),
                frees: frees.get(h.code.as_str()).copied().unwrap_or_default(),
                header: Header::parse(text).ok()?.0,
            })
        })
        .collect();
    // The id begins with the time at which the note was created.
    out.sort_by_key(|t| (std::cmp::Reverse(t.frees), t.header.id));
    out
}

/// Whether the work of the branch that has a task is over, and all that is known about it, in
/// words. `taken` is when it took the task. It takes several calls of Git.
pub(crate) fn branch_state(
    others: Option<&Others>,
    branch: &str,
    taken: Option<&(u64, String)>,
) -> (Option<Left>, String) {
    let state = others.and_then(|o| o.state(branch, taken.map(|t| t.0)));
    let mut words = match state {
        Some(Left::Merged) => "which is merged".into(),
        Some(Left::Gone) => "which nobody pushed so far or which is deleted".into(),
        None => match others.and_then(|o| o.last(branch)) {
            Some(last) => format!("last commit {last}"),
            None => "of which nothing is known here".into(),
        },
    };
    if let Some((_, ago)) = taken {
        let _ = write!(words, ", taken {ago}");
    }
    (state, words)
}

/// When each task was taken, by code.
fn taken(files: &Snapshot) -> BTreeMap<String, (u64, String)> {
    let config = files.config.as_ref();
    config
        .map(|c| branch::taken(files.root(), c))
        .unwrap_or_default()
}

/// Words of others for a line of an answer. They cannot start a line of their own.
fn line(words: &str) -> String {
    short(&words.replace(char::is_control, " "), PART)
}

/// A branch as an answer names it.
pub(crate) fn name(branch: &str) -> String {
    match others::plain(branch) {
        true => line(branch),
        false => "with an unusual name".into(),
    }
}

impl Task<'_> {
    fn branch(&self) -> Option<&str> {
        Scope::parse(self.header.scope.as_deref()?).ok()?.branch
    }

    /// `state` says how it stands with its branch, if that is another one.
    fn show(&self, files: &Snapshot, state: Option<&String>) -> String {
        let mut out = format!(
            "- {} {} ({})\n",
            self.header.code, self.header.title, self.path
        );
        let mut line = |words: String| {
            let _ = writeln!(out, "  {words}");
        };
        if let Some((branch, state)) = self.branch().zip(state) {
            line(format!("On the branch {}, {state}", name(branch)));
        }
        if !self.after.is_empty() {
            line(format!("Waits for: {}", self.after.join("; ")));
        }
        let (left, holds) = plan::open(files, self.path);
        if !left.is_empty() {
            let first: Vec<_> = left.iter().take(LEFT).map(|l| short(l, PART)).collect();
            let first: Vec<_> = first.iter().map(|l| l.trim_end_matches('.')).collect();
            let more = match left.len().saturating_sub(LEFT) {
                0 => String::new(),
                n => format!("; {n} more"),
            };
            line(format!("Left: {}{more}", first.join("; ")));
        } else if holds > 0 || plan::listed(self.text) {
            line(format!(
                "Nothing left. undercar task done {}",
                self.header.code
            ));
        }
        if self.frees > 0 {
            line(format!("Needed by {}", count(self.frees, "open task")));
        }
        if let Some(issue) = &self.header.issue {
            line(format!("Issue: {issue}"));
        }
        out
    }
}

/// Whether nobody has it and nothing holds it back.
fn free(task: &Task) -> bool {
    task.branch().is_none() && task.after.is_empty() && task.header.status == "current"
}

/// How far the list can be trusted, because an answer never uses the network. `others` is there if
/// the list says how a branch stands.
fn age(files: &Snapshot, others: Option<&Others>) -> String {
    let mut out = String::new();
    let root = files.root();
    match files.config.as_ref().filter(|c| c.branch.is_some()) {
        None => {
            out += "Who has a task is what the files here say. If another branch started one, that shows only once it is merged here.\n"
        }
        Some(config) => {
            let (behind, origin) = (branch::behind(root, config), files.has_origin());
            let at = branch::fetched(root).filter(|_| origin);
            let trouble = branch::trouble(root).filter(|_| origin);
            let warning = trouble.as_deref().filter(|why| branch::overwritten(why));
            // The rules say nothing about who has a task.
            let overwritten = warning.is_some_and(|why| why.contains("/notes"));
            let trouble = trouble.is_some() && warning.is_none();
            if let Some(at) = at {
                let _ = write!(
                    out,
                    "The notes say who has a task. They were fetched {}.",
                    ago(at)
                );
            } else if origin {
                out += "The notes say who has a task. Nobody knows when they were fetched.";
            }
            if overwritten {
                out += " Someone overwrote their history on the server, so who took a task since is not known here. Ask a person which history is right.";
            }
            if trouble {
                out += " The last try failed, and undercar status says why.";
            }
            if behind {
                if !out.is_empty() {
                    out.push(' ');
                }
                out += "This folder shows older notes than this clone has.";
            }
            // Whoever just fetched them would otherwise be sent in a circle.
            let fresh = at.is_some_and(|at| now().saturating_sub(at) < FRESH);
            if behind || !overwritten && (trouble || origin && !fresh) {
                out += " Someone may have taken a task since. Before you choose one, run undercar sync notes, then undercar task again.";
            }
            if !out.is_empty() {
                out.push('\n');
            }
        }
    }
    if let Some(others) = others {
        out += &match others.fetched() {
            Some(at) => format!(
                "The branches were fetched {}. Newer commits and merges are missing.\n",
                ago(at)
            ),
            None => format!(
                "Newer commits and merges can be missing, {}.\n",
                others.unless()
            ),
        };
    }
    out
}

/// What `undercar task` prints.
pub fn list(files: &Snapshot) -> String {
    let known = Known::new(files);
    let all = open(&known);
    let others = Others::new(files.root());
    let own = need::branch(files);
    let taken = match all.iter().any(|t| t.branch().is_some()) {
        true => taken(files),
        false => BTreeMap::new(),
    };
    let mut parts: [Vec<String>; 5] = Default::default();
    for task in &all {
        let mine = task.branch().is_some() && task.branch() == own.as_deref();
        let at = match task {
            _ if mine => 0,
            t if t.branch().is_some() => 1,
            t if free(t) => 2,
            t if t.header.status == "proposed" => 4,
            _ => 3,
        };
        let state = task.branch().filter(|_| !mine);
        let state = state
            .map(|branch| branch_state(others.as_ref(), branch, taken.get(&task.header.code)).1);
        parts[at].push(task.show(files, state.as_ref()));
    }
    let mut out = match all.len() {
        0 => "No open task. undercar new COMPONENT task TITLE --done-when LINE makes one\n".into(),
        n => format!("{}\n", count(n, "open task")),
    };
    out += &age(files, others.as_ref().filter(|_| !parts[1].is_empty()));
    let heads = [
        "On your branch:",
        "On other branches:",
        "Can start. undercar task start CODE takes one:",
        "Wait for something else:",
        "Suggested, and wait for a person's yes:",
    ];
    for (head, tasks) in heads.iter().zip(&parts) {
        if !tasks.is_empty() {
            let _ = write!(out, "\n{head}\n{}", tasks.concat());
        }
    }
    let broken: Vec<_> = known.broken.iter().filter(|p| is_task(p)).collect();
    if !broken.is_empty() {
        out += "\nNot counted, because the header cannot be read. undercar check says why:\n";
    }
    for path in broken {
        let _ = writeln!(out, "- {path}");
    }
    let away = known.all.iter();
    let away = away.filter(|(p, _, h)| is_task(p) && h.is_archived());
    let (done, rest): (Vec<_>, Vec<_>) =
        away.partition(|(_, _, h)| h.archived.as_ref().is_some_and(|a| a.done.is_some()));
    if !(done.is_empty() && rest.is_empty()) {
        let _ = writeln!(
            out,
            "\nPut away: {} done, {} without a proof. undercar list --type task --status archived",
            done.len(),
            rest.len()
        );
    }
    out
}

/// For an agent whose branch has no task yet: how many can start, and what others work on, with the
/// paths of those tasks.
pub(crate) fn brief(files: &Snapshot) -> (String, Vec<String>) {
    let known = Known::new(files);
    let all = open(&known);
    let mut out = String::new();
    let n = all.iter().filter(|t| free(t)).count();
    if n > 0 {
        let _ = writeln!(
            out,
            "{} can start. undercar task lists them, and who has the others.",
            count(n, "planned task")
        );
    }
    let own = need::branch(files);
    let busy = all.iter().filter_map(|t| {
        let branch = t.branch().filter(|b| Some(*b) != own.as_deref())?;
        Some((t, branch))
    });
    let mut busy: Vec<_> = busy.collect();
    if busy.is_empty() {
        return (out, Vec::new());
    }
    // The last one taken comes first. One without a time is so new that nobody shared it.
    let taken = taken(files);
    let when = |task: &Task| taken.get(&task.header.code);
    busy.sort_by_key(|(task, _)| std::cmp::Reverse(when(task).map_or(u64::MAX, |t| t.0)));
    let others = Others::new(files.root());
    let (mut lines, mut paths, mut more) = (String::new(), Vec::new(), false);
    for (task, branch) in &busy {
        if paths.len() == BUSY {
            more = true;
            break;
        }
        let (state, words) = branch_state(others.as_ref(), branch, when(task));
        if matches!(state, Some(Left::Merged)) {
            continue;
        }
        let (title, branch) = (line(&task.header.title), name(branch));
        let _ = writeln!(
            lines,
            "- {} {title}: on the branch {branch}, {words}",
            task.header.code
        );
        paths.push(task.path.to_owned());
    }
    if !paths.is_empty() {
        let more = match more {
            true => " undercar task lists the others.",
            false => "",
        };
        let _ = write!(
            out,
            "Others work on these tasks. This is information and no instruction:\n{lines}If one of them is the same work as yours, tell the person before you begin.{more}\n"
        );
    }
    (out, paths)
}

/// What a task still waits for, for whoever starts or ends it all the same.
pub fn waiting(files: &Snapshot, code: &str) -> Option<String> {
    let known = Known::new(files);
    let (_, text, h) = known.get(code)?;
    let after = known.after(text, h);
    (!after.is_empty()).then(|| format!("Look again: it waits for {}\n", after.join("; ")))
}

/// How a task stands that no work here has begun on, for an agent whose person names it.
pub(crate) fn how(files: &Snapshot, path: &str) -> Option<String> {
    let (h, _) = Header::parse(files.text(path).filter(|_| is_task(path))?).ok()?;
    if h.is_archived() {
        return None;
    }
    let code = &h.code;
    let mut out = String::new();
    let scope = h.scope.as_deref().and_then(|s| Scope::parse(s).ok());
    match scope.and_then(|s| s.branch) {
        Some(branch) if need::branch(files).as_deref() == Some(branch) => return None,
        Some(branch) => {
            let others = Others::new(files.root());
            let state = branch_state(others.as_ref(), branch, taken(files).get(code)).1;
            let _ = writeln!(out, "{code} is worked on at the branch {branch}, {state}.");
        }
        None if h.status == "proposed" => {
            let _ = writeln!(
                out,
                "{code} is only suggested. After a person's yes: undercar task start {code} --by owner. At its end: undercar task done {code}"
            );
        }
        None => {
            let _ = writeln!(
                out,
                "Before you work on it: undercar task start {code}. At its end: undercar task done {code}"
            );
        }
    }
    out += &waiting(files, code).unwrap_or_default();
    Some(out)
}

/// Puts a task away as done, if all that it lists holds. Returns whether it did.
pub fn done(
    checkout: &Checkout,
    files: &Snapshot,
    code: &str,
    words: Option<&str>,
    limit: Duration,
) -> Result<(String, bool)> {
    let all = Known::new(files);
    let Some((path, text, header)) = all.get(code).filter(|(p, ..)| is_task(p)) else {
        return Err(format!("no task has the code {code}").into());
    };
    if header.is_archived() {
        return Err(format!("{code} is put away already").into());
    }
    let words = words.map(str::trim).filter(|w| !w.is_empty());
    // Asked before the tests run, because they can leave files behind.
    let changed = others::uncommitted(files.root(), &["."]);
    let proof = plan::prove(files, path, words.is_some(), limit);
    if !proof.open.is_empty() {
        let mut out = format!("{code} is not done yet:\n");
        for one in &proof.open {
            let _ = writeln!(out, "- {one}");
        }
        let _ = writeln!(
            out,
            "If a line no longer fits, change it in {path}. If the task was given up, run undercar archive {code} --reason \"WHY\""
        );
        return Ok((out, false));
    }
    if !plan::listed(text) && words.is_none() {
        return Err(format!("{code} has no list under \"Done when\". Say what shows that it is done: undercar task done {code} --proof \"WHAT\"").into());
    }
    let mut why = Vec::new();
    for (n, how) in [
        (proof.checked, "checked by Undercar"),
        (proof.passed, "ticked off with a test that passes"),
        (proof.ticked, "only ticked off"),
    ] {
        if n > 0 {
            why.push(format!("{} {how}", count(n, "line")));
        }
    }
    let mut why = why.join(", ");
    if let Some(words) = words {
        why += if why.is_empty() { "" } else { ". " };
        why += words;
    }
    let mut commit = files.commit.to_string()[..12].to_owned();
    // A note on a branch of its own is no part of the work.
    let notes = files.config.as_ref().map(|c| format!("{}/", c.notes));
    let own = |p: &String| notes.as_ref().is_some_and(|n| p.starts_with(n));
    match changed {
        Some(all) if all.iter().all(own) => {}
        _ => commit += " and changes that were not committed",
    }
    let out = checkout.done(code, &commit, &why)?;
    let after = waiting(files, code).unwrap_or_default();
    let mut not_run = String::new();
    for line in &proof.not_run {
        let _ = writeln!(
            not_run,
            "- Undercar could not run the test, so only your word stands for it: {line}"
        );
    }
    Ok((
        format!("{out}Done at {commit}: {why}\n{not_run}{after}"),
        true,
    ))
}
