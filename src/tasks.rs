//! The open tasks: which can start, who has the others, and what they wait for. All of it follows
//! from the notes and from Git, so nobody has to keep a second list up to date.
use crate::{
    Result,
    checkout::Checkout,
    codes::Code,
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

/// All tasks and questions by their codes, also those that were put away.
type Known<'a> = BTreeMap<String, (&'a str, &'a str, Header)>;

fn known(files: &Snapshot) -> Known<'_> {
    let all = files.texts().filter(|(p, _)| is_task(p) || is_question(p));
    all.filter_map(|(path, text)| {
        let (header, _) = Header::parse(text).ok()?;
        Some((header.code.clone(), (path, text, header)))
    })
    .collect()
}

/// The task or question that stands for this code now, after all that took it over.
fn now<'k, 'a>(all: &'k Known<'a>, code: &str) -> Option<&'k (&'a str, &'a str, Header)> {
    let mut seen = BTreeSet::new();
    let mut note = all.get(code)?;
    while let Some(new) = note.2.replaced_by.as_ref().filter(|_| note.2.is_archived()) {
        // A decision can take over a question, and then nothing waits any more.
        note = all.get(new).filter(|_| seen.insert(new.clone()))?;
    }
    Some(note)
}

/// Why a task has to wait for another note. `None` if it does not.
fn waits(all: &Known, code: &str) -> Option<String> {
    let (path, text, h) = now(all, code)?;
    let name = format!("{} {}", h.code, h.title);
    match (is_question(path), h.is_archived()) {
        (true, _) => {
            (!h.is_archived() && answer(text).is_none()).then(|| format!("an answer to {name}"))
        }
        (_, false) => Some(name),
        // One without a proof may have been given up, and then this task needs another look.
        (_, true) if h.archived.as_ref().is_none_or(|a| a.done.is_none()) => Some(format!(
            "a decision, because {name} was put away and not done"
        )),
        _ => None,
    }
}

/// What a task waits for that no note stands for.
fn words(text: &str) -> Vec<String> {
    let (line, items) = after_label(text, "Waits for").unwrap_or_default();
    let all = std::iter::once(line).chain(items.into_iter().map(|(_, all)| all));
    all.filter(|w| !w.is_empty())
        .map(|w| short(&w, PART))
        .collect()
}

/// The open tasks. Those that most others wait for come first, then the oldest.
fn open(files: &Snapshot) -> Vec<Task<'_>> {
    let all = known(files);
    let mut frees: BTreeMap<String, usize> = BTreeMap::new();
    let open = all
        .values()
        .filter(|(p, _, h)| is_task(p) && !h.is_archived());
    let open: Vec<_> = open.collect();
    for (_, _, h) in &open {
        let first = h.based_on.iter().filter_map(|c| now(&all, c));
        let first: BTreeSet<_> = first
            .map(|(_, _, h)| &h.code)
            .filter(|c| **c != h.code)
            .collect();
        for code in first {
            *frees.entry(code.clone()).or_default() += 1;
        }
    }
    let mut out: Vec<_> = open
        .iter()
        .filter_map(|(path, text, h)| {
            let after = h.based_on.iter().filter(|c| **c != h.code);
            let after = after.filter_map(|c| waits(&all, c)).chain(words(text));
            Some(Task {
                path,
                text,
                after: after.collect(),
                frees: frees.get(&h.code).copied().unwrap_or_default(),
                header: Header::parse(text).ok()?.0,
            })
        })
        .collect();
    // The id begins with the time at which the note was created.
    out.sort_by_key(|t| (std::cmp::Reverse(t.frees), t.header.id));
    out
}

impl Task<'_> {
    fn branch(&self) -> Option<&str> {
        Scope::parse(self.header.scope.as_deref()?).ok()?.branch
    }

    fn show(&self, files: &Snapshot, others: Option<&Others>, mine: bool) -> String {
        let mut out = format!(
            "- {} {} ({})\n",
            self.header.code, self.header.title, self.path
        );
        let mut line = |words: String| {
            let _ = writeln!(out, "  {words}");
        };
        if let Some(branch) = self.branch().filter(|_| !mine) {
            let state = match others.and_then(|o| o.state(branch)) {
                Some(Left::Merged) => "which is merged".into(),
                Some(Left::Gone) => "which is not here".into(),
                None => match others.and_then(|o| o.last(branch)) {
                    Some(last) => format!("last commit {last}"),
                    None => "of which nothing is known here".into(),
                },
            };
            line(format!("On the branch {branch}, {state}"));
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

/// What `undercar task` prints.
pub fn list(files: &Snapshot) -> String {
    let all = open(files);
    let others = Others::new(files.root());
    let own = need::branch(files);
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
        parts[at].push(task.show(files, others.as_ref(), mine));
    }
    let mut out = match all.len() {
        0 => "No open task. undercar new COMPONENT task TITLE --done-when LINE makes one\n".into(),
        n => format!(
            "{}, and branches as of the last fetch\n",
            count(n, "open task")
        ),
    };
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
    let away = known(files);
    let away = away
        .values()
        .filter(|(p, _, h)| is_task(p) && h.is_archived());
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

/// One line for an agent whose branch has no task yet.
pub(crate) fn brief(files: &Snapshot) -> Option<String> {
    let n = open(files).iter().filter(|t| free(t)).count();
    (n > 0).then(|| {
        format!(
            "{} can start. undercar task lists them, and who has the others.\n",
            count(n, "planned task")
        )
    })
}

/// How to take a task that no branch has, for an agent whose person names it.
pub(crate) fn how(files: &Snapshot, path: &str) -> Option<String> {
    let (h, _) = Header::parse(files.text(path).filter(|_| is_task(path))?).ok()?;
    (h.scope.is_none() && !h.is_archived()).then(|| {
        format!(
            "Before you work on it: undercar task start {}. At its end: undercar task done {0}\n",
            h.code
        )
    })
}

/// Puts a task away as done, if all that it lists holds. Returns whether it did.
pub fn done(
    checkout: &Checkout,
    files: &Snapshot,
    code: &str,
    words: Option<&str>,
    limit: Duration,
) -> Result<(String, bool)> {
    let all = known(files);
    let Some((path, text, header)) = all.get(code).filter(|(p, ..)| is_task(p)) else {
        return Err(format!("no task has the code {code}").into());
    };
    if header.is_archived() {
        return Err(format!("{code} is put away already").into());
    }
    let words = words.map(str::trim).filter(|w| !w.is_empty());
    let proof = plan::prove(files, path, limit);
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
    match others::uncommitted(files.root(), &["."]) {
        Some(all) if all.iter().all(own) => {}
        _ => commit += " and changes that were not committed",
    }
    let out = checkout.done(code, &commit, &why)?;
    Ok((format!("{out}Done at {commit}: {why}\n"), true))
}
