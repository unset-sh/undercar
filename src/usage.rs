//! Reads the logs of agents' sessions: live for a person, and as counts with their evidence for
//! an agent that wants to improve the notes or Undercar.
use crate::{
    Result,
    client::{FAILED, Tokens},
    codes::Code,
    hook,
    links::{Index, Origin, Source},
    log::{self, Event, Row},
    marks,
    outcome::Merges,
    report::{count, learned},
    share,
    snapshot::{Here, Snapshot},
    tasks,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt::Write as _,
    fs,
    io::{IsTerminal, Write},
    path::{Path, PathBuf},
    time::Duration,
};

/// Entries of each list. The CSV has all of them.
const LIST: usize = 10;
/// Lines that `watch` starts with.
const RECENT: usize = 20;

/// What the logs hold about the sessions that were asked for.
pub struct Logs {
    /// Oldest first.
    pub rows: Vec<Row>,
    /// Lines that could not be read, of all sessions, because such a line can hide whose it is.
    bad: usize,
    /// Older sessions that were not asked for.
    older: usize,
}

impl Logs {
    /// What the rows lack, for whoever reads only them.
    pub fn lacks(&self) -> String {
        let mut out = String::new();
        if self.older > 0 {
            let _ = writeln!(out, "Left out: {}", count(self.older, "older session"));
        }
        if self.bad > 0 {
            let _ = writeln!(out, "{}", unread(self.bad, self.older > 0));
        }
        out
    }
}

fn unread(bad: usize, part: bool) -> String {
    let whose = if part {
        " in the logs of all sessions"
    } else {
        ""
    };
    format!("{}{whose} could not be read", count(bad, "line"))
}

/// The sessions that started last, at most `last` of them. One that began earlier and still goes
/// on is not new, because much of it can be from before a change that someone wants to judge.
fn newest(rows: &[Row], last: usize) -> BTreeSet<String> {
    let mut starts: BTreeMap<&str, &str> = BTreeMap::new();
    for row in rows {
        let start = starts.entry(&row.session).or_insert(&row.time);
        *start = (*start).min(&row.time);
    }
    let mut starts: Vec<_> = starts.into_iter().collect();
    starts.sort_by_key(|(id, time)| std::cmp::Reverse((*time, *id)));
    let ids = starts.into_iter().take(last);
    ids.map(|(id, _)| id.to_owned()).collect()
}

/// The rows of every session, or of the `last` newest. They come from this machine and from the
/// copy of the shared branch in the checkout at `root`.
pub fn read(root: &Path, repository: Option<&str>, last: Option<usize>) -> Result<Logs> {
    // A session's own machine has every line and every reason, so its file wins.
    let mut found: BTreeMap<_, _> = share::fetched(root).into_iter().collect();
    for path in log::files(&log::folder()?) {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        found.insert(name.into_owned(), fs::read_to_string(&path)?);
    }
    let (mut all, mut bad) = (Vec::new(), 0);
    for raw in found.values() {
        let (rows, lost) = log::parse(raw);
        bad += lost;
        let wanted = |r: &Row| repository.is_none_or(|name| r.repository == name);
        all.extend(rows.into_iter().filter(wanted));
    }
    all.sort_by(|a, b| a.time.cmp(&b.time));
    let mut older = 0;
    if let Some(last) = last {
        let chosen = newest(&all, last);
        older = newest(&all, usize::MAX).len() - chosen.len();
        all.retain(|r| chosen.contains(&r.session));
    }
    Ok(Logs {
        rows: all,
        bad,
        older,
    })
}

fn list<T>(out: &mut String, head: &str, items: &[T], line: impl Fn(&T) -> String) {
    if items.is_empty() {
        return;
    }
    let _ = writeln!(out, "\n{head}");
    for item in items.iter().take(LIST) {
        let _ = writeln!(out, "- {}", line(item));
    }
    if items.len() > LIST {
        let _ = writeln!(out, "{} more", items.len() - LIST);
    }
}

/// Whether the row still names its file or branch. Sharing a log takes out names that others may
/// not know, so rows without one can be about different files and must not be counted as one.
fn named(row: &Row) -> bool {
    !row.target.is_empty()
}

/// Whether the report lists such rows by the name of their file or branch.
fn lists_names(event: Event) -> bool {
    use Event::*;
    matches!(
        event,
        Open | Change | Shown | Lesson | Followed | Skill | Branch
    )
}

fn middle(mut times: Vec<u64>) -> u64 {
    times.sort_unstable();
    times.get(times.len() / 2).copied().unwrap_or_default()
}

/// How much text the hook added, by version of Undercar, and which corrections were saved.
fn told(out: &mut String, rows: &[Row]) {
    let mut versions: BTreeMap<&str, (BTreeSet<&str>, usize)> = BTreeMap::new();
    let mut version: HashMap<&str, &str> = HashMap::new();
    for row in rows {
        if row.event == Event::Start {
            version.insert(&row.session, &row.detail);
            let (sessions, _) = versions.entry(&row.detail).or_default();
            sessions.insert(&row.session);
        } else if row.event == Event::Told
            && let Some(version) = version.get(&*row.session)
        {
            let (_, sum) = versions.entry(version).or_default();
            *sum += row.result.parse::<usize>().unwrap_or_default();
        }
    }
    let versions: Vec<_> = versions.into_iter().collect();
    let head = "Text that the hook added, by version. 4 characters are about 1 token:";
    list(out, head, &versions, |(version, (sessions, sum))| {
        let each = sum / sessions.len().max(1);
        let sessions = count(sessions.len(), "session");
        format!("{version}: {sum} characters in {sessions}, {each} in each")
    });
    let lessons = rows.iter().filter(|r| r.event == Event::Lesson && named(r));
    let lessons: Vec<_> = lessons.collect();
    list(out, "Corrections that agents saved:", &lessons, |r| {
        let times = r.result.parse().unwrap_or_default();
        format!(
            "{}: now {}, in {}",
            r.target,
            count(times, "time"),
            r.session
        )
    });
}

/// Which runbooks and skills were used, in how many sessions and on how many days.
fn procedures(out: &mut String, rows: &[Row]) {
    let changed = rows.iter().filter(|r| r.event == Event::Change);
    let changed: BTreeSet<_> = changed.map(|r| (&*r.target, &*r.session)).collect();
    let skill = |r: &Row| r.event == Event::Skill;
    // Codex, and an agent that a guide sends there, open a skill like any other file.
    let read = |r: &Row| {
        let own = changed.contains(&(&*r.target, &*r.session));
        r.event == Event::Open && r.target.ends_with("/SKILL.md") && !own
    };
    let mut show = |head: &str, wanted: &dyn Fn(&Row) -> bool| {
        let mut used: BTreeMap<&str, (BTreeSet<&str>, BTreeSet<&str>)> = BTreeMap::new();
        for row in rows.iter().filter(|r| named(r) && wanted(r)) {
            let (sessions, days) = used.entry(&row.target).or_default();
            sessions.insert(&row.session);
            days.insert(row.time.get(..10).unwrap_or_default());
        }
        let mut used: Vec<_> = used.into_iter().collect();
        used.sort_by_key(|(path, (sessions, _))| (std::cmp::Reverse(sessions.len()), *path));
        list(out, head, &used, |(path, (sessions, days))| {
            // Whoever writes the steps down also tries them, which is no second use.
            let own = sessions.iter().filter(|s| changed.contains(&(*path, **s)));
            let own = match own.count() {
                0 => String::new(),
                n => format!(", {n} of them also changed it"),
            };
            let sessions = count(sessions.len(), "session");
            format!("{path}: in {sessions} on {}{own}", count(days.len(), "day"))
        });
    };
    let head =
        "Runbooks that agents followed. Only one with a script of its own can be recognised:";
    show(head, &|r| r.event == Event::Followed);
    show("Skills of this repository that Claude Code loaded:", &skill);
    show(
        "Skills that an agent opened as a file and did not change:",
        &read,
    );
}

/// What became of the branches that the sessions worked on.
fn outcomes(out: &mut String, here: &Snapshot, rows: &[Row]) {
    // The newest line of a session and branch has its newest commit.
    let mut newest: BTreeMap<(&str, &str), &Row> = BTreeMap::new();
    for row in rows.iter().filter(|r| r.event == Event::Branch && named(r)) {
        newest.insert((&row.session, &row.target), row);
    }
    if newest.is_empty() {
        return;
    }
    let mut newest: Vec<_> = newest.into_values().collect();
    newest.sort_by(|a, b| b.time.cmp(&a.time));
    let merges = Merges::read(here);
    let head = "Branches of the sessions, newest first. A merge by squash or rebase is not seen:";
    list(out, head, &newest, |row| {
        let what = merges.of(here.root(), &row.target, &row.commit);
        format!("{}: {what}, in {}", row.target, row.session)
    });
}

/// Lists what the sessions cost, by model and by session.
fn tokens(out: &mut String, rows: &[Row]) {
    // A line replaces the one before it of the same session.
    let mut newest: BTreeMap<(&str, &str, &str), Tokens> = BTreeMap::new();
    let mut order: BTreeMap<&str, &str> = BTreeMap::new();
    for row in rows.iter().filter(|r| r.event == Event::Used) {
        let key = (&*row.session, &*row.agent, &*row.tool);
        newest.insert(key, Tokens::parse(&row.result));
        order.insert(&row.session, &row.time);
    }
    let say = |t: Tokens| {
        format!(
            "{} in, {} out, {} from cache, {} into cache",
            t.input, t.output, t.read, t.write
        )
    };
    let whose = |agent: &str| if agent.is_empty() { "" } else { " in helpers" };

    let mut models: BTreeMap<(&str, &str), (usize, Tokens)> = BTreeMap::new();
    for ((_, agent, model), used) in &newest {
        let (sessions, sum) = models.entry((*model, *agent)).or_default();
        *sessions += 1;
        *sum = sum.plus(*used);
    }
    let models: Vec<_> = models.into_iter().collect();
    list(
        out,
        "Tokens by model:",
        &models,
        |((model, agent), (sessions, sum))| {
            let sessions = count(*sessions, "session");
            format!("{model}{}, {sessions}: {}", whose(agent), say(*sum))
        },
    );
    let mut order: Vec<_> = order.into_iter().collect();
    order.sort_by_key(|(id, time)| std::cmp::Reverse((*time, *id)));
    list(
        out,
        "Tokens by session, newest first:",
        &order,
        |(session, _)| {
            let own = newest.iter().filter(|((s, ..), _)| s == session);
            let own = own.map(|((_, agent, model), used)| {
                format!("{model}{}: {}", whose(agent), say(*used))
            });
            format!("{session}, {}", own.collect::<Vec<_>>().join("; "))
        },
    );
}

/// What the logs say about this repository, for the agent that improves it.
pub fn report(here: &Snapshot, logs: &Logs) -> String {
    let Logs { rows, bad, older } = logs;
    let (bad, older) = (*bad, *older);
    let mut out = String::new();
    let of = |event: Event| rows.iter().filter(move |r| r.event == event);
    let sessions: BTreeSet<&str> = rows.iter().map(|r| &*r.session).collect();
    let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
        let mut out = format!(
            "No agent has used Undercar in {} yet, as far as the logs on this machine say.\n",
            here.name
        );
        if bad > 0 {
            let _ = writeln!(out, "{}", unread(bad, false));
        }
        return out;
    };
    let day = |r: &Row| r.time.get(..10).unwrap_or_default().to_owned();
    let which = match older {
        0 => count(sessions.len(), "session"),
        n => format!(
            "the {} of {} that started last",
            sessions.len(),
            count(sessions.len() + n, "session")
        ),
    };
    let _ = writeln!(
        out,
        "{}: {which}, {} to {}",
        here.name,
        day(first),
        day(last)
    );
    if older > 0 {
        let _ = writeln!(
            out,
            "Marks and how often guidance was corrected come from the notes, so they are not limited to these sessions."
        );
    }
    if bad > 0 {
        let _ = writeln!(out, "{}", unread(bad, older > 0));
    }
    let nameless = rows.iter().filter(|r| !named(r) && lists_names(r.event));
    let nameless = nameless.count();
    if nameless > 0 {
        let _ = writeln!(
            out,
            "Left out of the lists by name: {} without the name of its file or branch. Sharing a log takes out the names of files that the last commit there did not have, and of branches that are not on the server.",
            count(nameless, "line")
        );
    }
    if let Some(why) = share::failure() {
        let _ = writeln!(out, "The last sharing of logs failed: {why}");
    }

    // Only the hook sees files and shows notes. Direct calls are logged without it too.
    let hooked = |r: &&Row| r.event == Event::Start || r.event == Event::Failed && r.tool == "hook";
    let hooked: BTreeSet<&str> = rows.iter().filter(hooked).map(|r| &*r.session).collect();
    let blind = sessions.len() - hooked.len();
    if blind > 0 {
        let _ = writeln!(
            out,
            "The hook did not run in {blind} of them, so what they opened or changed is not known, and no note was shown there. undercar status says whether the hook is set up."
        );
    }

    // In how many sessions each file was opened or changed, and changed.
    let mut used: BTreeMap<&str, (BTreeSet<&str>, BTreeSet<&str>)> = BTreeMap::new();
    for row in rows.iter().filter(|r| named(r)) {
        if matches!(row.event, Event::Open | Event::Change) && Code::of_file(&row.target).is_none()
        {
            let (opened, changed) = used.entry(&row.target).or_default();
            opened.insert(&row.session);
            if row.event == Event::Change {
                changed.insert(&row.session);
            }
        }
    }
    let changed =
        |file: &str, session: &str| used.get(file).is_some_and(|(_, c)| c.contains(session));

    let mut shown: BTreeMap<&str, Vec<&Row>> = BTreeMap::new();
    for row in of(Event::Shown).filter(|r| named(r)) {
        shown.entry(&row.target).or_default().push(row);
    }
    let mut notes: Vec<_> = shown
        .iter()
        .map(|(note, rows)| {
            let sessions: BTreeSet<_> = rows.iter().map(|r| &*r.session).collect();
            let hits = rows.iter().filter(|r| changed(&r.detail, &r.session));
            let hits: BTreeSet<_> = hits.map(|r| &*r.session).collect();
            let old = rows.iter().any(|r| r.result == "outdated");
            // Without the file's name nobody can tell whether it changed.
            let blank = rows.iter().filter(|r| r.detail.is_empty());
            let blank: BTreeSet<_> = blank.map(|r| &*r.session).collect();
            let unknown = blank.difference(&hits).count();
            (*note, sessions.len(), hits.len(), unknown, old)
        })
        .collect();
    notes.sort_by_key(|n| (std::cmp::Reverse(n.1), n.0));
    let head = "Notes shown, and in how many of those sessions the agent then or already changed the file:";
    list(
        &mut out,
        head,
        &notes,
        |(note, sessions, hits, unknown, old)| {
            let old = if *old {
                ", cited code that had changed"
            } else {
                ""
            };
            let known = match unknown {
                0 => format!("file changed in {hits}"),
                n if n == sessions => "file not known".to_owned(),
                n => format!("file changed in {hits}, not known in {n}"),
            };
            format!(
                "{note}: shown in {}, {known}{old}",
                count(*sessions, "session")
            )
        },
    );

    let guidance = here.texts().filter(|(p, _)| hook::guidance(here, p));
    let mut guidance: Vec<_> = guidance
        .map(|(path, text)| (path, learned(text).len()))
        .filter(|(_, times)| *times > 0)
        .collect();
    guidance.sort_by_key(|(path, times)| (std::cmp::Reverse(*times), *path));
    let head = "Guidance from corrections. If the same correction came again, ask the person whether to reword it, drop it or make it a rule:";
    list(&mut out, head, &guidance, |(path, times)| {
        let shown = shown.get(path).into_iter().flatten();
        let sessions: BTreeSet<_> = shown.map(|r| &*r.session).collect();
        format!(
            "{path}: corrected {}, shown in {}",
            count(*times, "time"),
            count(sessions.len(), "session")
        )
    });

    let head = "Marks that agents left. Correct what is wrong, and ask the person about a rule. Reword or archive what is useless at most of its files:";
    list(&mut out, head, &marks::list(here), String::clone);

    let index = Index::build(here);
    let about = |file: &str| index.about(file).any(|l| hook::binding(here, &l.from));
    let quiet = here.texts().map(|(p, _)| p);
    let quiet: Vec<_> = quiet
        // Without the hook nothing could be shown, and that says nothing about the notes.
        .filter(|_| !hooked.is_empty())
        .filter(|p| hook::binding(here, p) && !shown.contains_key(p))
        .collect();
    let head = match older {
        0 => "Rules, decisions and tasks that were never shown:",
        _ => "Rules, decisions and tasks that were not shown in these sessions:",
    };
    list(&mut out, head, &quiet, |p| {
        let links = index.from(p).filter(|l| l.origin == Origin::Files);
        let files: Vec<_> = links.map(|l| &*l.to).collect();
        let why = match files.iter().any(|f| used.contains_key(f)) {
            _ if files.is_empty() => "names no file under files, so it cannot be",
            true => "a file of it was opened, perhaps before the note existed",
            false => "none of its files was opened",
        };
        format!("{p}: {why}")
    });

    let mut bare: Vec<_> = used
        .iter()
        .filter(|(file, (_, changed))| changed.len() > 1 && !about(file))
        .map(|(file, (_, changed))| (*file, changed.len()))
        .collect();
    bare.sort_by_key(|f| (std::cmp::Reverse(f.1), f.0));
    let head = "Files that several sessions changed, without a rule, decision or task about them:";
    list(&mut out, head, &bare, |(file, n)| {
        format!("{file}: changed in {n} sessions")
    });

    let mut calls: BTreeMap<&str, Vec<&Row>> = BTreeMap::new();
    for row in of(Event::Call) {
        calls.entry(&row.tool).or_default().push(row);
    }
    let calls: Vec<_> = calls.into_iter().collect();
    list(
        &mut out,
        "Calls that agents made to Undercar:",
        &calls,
        |(tool, rows)| {
            let time = middle(rows.iter().filter_map(|r| r.ms).collect());
            let sessions: BTreeSet<_> = rows.iter().map(|r| &r.session).collect();
            format!(
                "{tool}: {} in {}, usually {time} ms",
                count(rows.len(), "time"),
                count(sessions.len(), "session")
            )
        },
    );

    // A line replaces the one before it of the same session.
    let mut counts: BTreeMap<&str, BTreeMap<&str, (usize, &str)>> = BTreeMap::new();
    for row in of(Event::Count) {
        let n = row.result.parse().unwrap_or_default();
        let sessions = counts.entry(&row.tool).or_default();
        sessions.insert(&row.session, (n, &row.detail));
    }
    let (failures, counts): (Vec<_>, Vec<_>) = counts
        .into_iter()
        .partition(|(what, _)| what.starts_with(FAILED));
    let counted: BTreeSet<_> = of(Event::Count).map(|r| &r.session).collect();
    let say = |(what, sessions): &(&str, BTreeMap<&str, (usize, &str)>)| {
        let all: usize = sessions.values().map(|(n, _)| n).sum();
        let some = sessions.values().filter(|(n, _)| *n > 0).count();
        let names: BTreeSet<_> = sessions.values().flat_map(|(_, d)| d.split(' ')).collect();
        let names: Vec<_> = names.into_iter().filter(|n| !n.is_empty()).collect();
        let names = match names.is_empty() {
            true => String::new(),
            false => format!(" ({})", names.join(", ")),
        };
        format!(
            "{what}: {all}, in {some} of {}{names}",
            // A failure is only written down where it happened.
            count(
                match what.starts_with(FAILED) {
                    true => counted.len(),
                    false => sessions.len(),
                },
                "session"
            )
        )
    };
    let head = "What happened in the sessions, as their own files say:";
    let (searches, counts): (Vec<_>, Vec<_>) = counts
        .into_iter()
        .partition(|(what, _)| what.starts_with("searches"));
    list(&mut out, head, &counts, say);
    let head = "Searches with Undercar, and what the agent did next:";
    list(&mut out, head, &searches, say);
    let head =
        "Calls of tools that failed, without the exit codes of commands. Codex does not tell:";
    list(&mut out, head, &failures, say);

    procedures(&mut out, rows);
    told(&mut out, rows);
    outcomes(&mut out, here, rows);
    tokens(&mut out, rows);

    let mut failed: BTreeMap<(&str, &str), Vec<&Row>> = BTreeMap::new();
    for row in of(Event::Failed) {
        failed
            .entry((&row.tool, &row.detail))
            .or_default()
            .push(row);
    }
    let mut failed: Vec<_> = failed.into_iter().collect();
    failed.sort_by_key(|f| std::cmp::Reverse(f.1.len()));
    list(
        &mut out,
        "What failed in Undercar:",
        &failed,
        |((tool, why), rows)| {
            format!(
                "{tool}, {}: {}",
                count(rows.len(), "time"),
                if why.is_empty() {
                    "no reason logged"
                } else {
                    why
                }
            )
        },
    );

    let hook = [Event::Start, Event::Run, Event::Open, Event::Change];
    let hook = rows.iter().filter(|r| hook.contains(&r.event));
    let hook: Vec<u64> = hook.filter_map(|r| r.ms).collect();
    if let Some(most) = hook.iter().max() {
        let _ = writeln!(
            out,
            "\nThe hook ran {}, usually {} ms, at most {most} ms.",
            count(hook.len(), "time"),
            middle(hook.clone())
        );
    }

    // The newest sessions are the ones whose full text most likely still exists.
    let mut latest: HashMap<&str, &str> = HashMap::new();
    for row in rows {
        latest.insert(&row.session, &row.time);
    }
    let mut latest: Vec<_> = latest.into_iter().collect();
    latest.sort_by_key(|(id, time)| std::cmp::Reverse((*time, *id)));
    let latest: Vec<_> = latest.iter().take(3).map(|(id, _)| *id).collect();
    let _ = writeln!(
        out,
        "\nThese are counts, not causes. A note that was shown may not have been read or followed. \
         Before you suggest a change, look at what happened in the sessions behind a number: \
         undercar log --csv lists every event, and the client keeps the whole session, for Claude \
         Code in ~/.claude/projects/*/SESSION.jsonl and for Codex under ~/.codex/sessions. \
         Suggest it as a pull request with that evidence, once it happened in several sessions. \
         A person decides.\nLast active: {}",
        latest.join(", ")
    );
    out
}

/// One event as a line for a person.
fn line(row: &Row) -> String {
    let time = row.time.parse::<jiff::Timestamp>().ok();
    let time = time.map(|t| t.to_zoned_datetime(jiff::tz::TimeZone::system()));
    let time = time.map_or_else(String::new, |t| t.strftime("%H:%M:%S").to_string());
    let session: String = row.session.chars().take(4).collect();
    let agent = if row.agent.is_empty() { "" } else { "+" };
    let (what, about) = match row.event {
        Event::Start => ("starts", format!("{} {}", row.tool, row.detail)),
        Event::Open => ("opens", row.target.clone()),
        Event::Change => ("changes", row.target.clone()),
        Event::Renewed => ("gets", format!("another {}", row.target)),
        Event::Run => ("runs", row.target.clone()),
        Event::Shown => {
            let name = row.target.rsplit('/').next().unwrap_or_default();
            let old = if row.result == "outdated" {
                ", out of date"
            } else {
                ""
            };
            ("is shown", format!("{name}{old}"))
        }
        Event::Hint if row.detail == tasks::TOLD => {
            ("is told", format!("who works on {}", row.target))
        }
        Event::Hint => ("is shown", format!("tests of {}", row.target)),
        Event::Function => ("changes", format!("{} in {}", row.detail, row.target)),
        Event::Call => (
            "asks",
            format!("undercar {} {} {}", row.tool, row.target, row.result),
        ),
        Event::Rule => ("tests", format!("{} {}", row.target, row.result)),
        Event::Finish => ("finishes", row.result.clone()),
        Event::Share => ("shares", "its log".into()),
        Event::Elsewhere => ("is told", format!("{} {}", row.target, row.result)),
        Event::Fetch => ("fetches", "the branches of others".into()),
        Event::Count => ("counts", format!("{} {}", row.result, row.tool)),
        Event::Used => ("used", format!("{} {}", row.tool, row.result)),
        Event::Told => ("is told", format!("{} characters", row.result)),
        Event::Branch => ("works on", row.target.clone()),
        Event::Lesson => ("learns", row.target.clone()),
        Event::Followed => ("follows", row.target.clone()),
        Event::Skill => ("loads", row.target.clone()),
        Event::Saved => ("saves", row.target.clone()),
        Event::Seen => ("knows", "the newest of main and the notes".into()),
        Event::New => ("creates", row.target.clone()),
        Event::Asked => ("is asked", "to save what broke its change".into()),
        Event::Unreviewed => ("is asked", "for a second look at its repairs".into()),
        Event::Reminded => ("is told", format!("to look again at {}", row.target)),
        Event::Unrecorded => ("is asked", format!("for the need behind {}", row.target)),
        Event::Untested => ("is told", "that a command ran no test".into()),
        Event::Outdated => ("is told", format!("{} is out of date", row.target)),
        Event::Failed => ("FAILED", format!("undercar {}: {}", row.tool, row.detail)),
        Event::Other => ("other", format!("{} {}", row.target, row.result)),
    };
    // Names of files come from the repository, and could hold codes that control a terminal.
    let about = about.trim().replace(char::is_control, " ");
    format!("{time}  {session}{agent:1}  {what:8}  {about}")
}

/// Prints what agents do in this repository as it happens. Without a terminal it stops after
/// the newest events, so that an agent cannot get stuck in it.
pub fn watch(here: &Here) -> Result<()> {
    let repository = &*here.name;
    let folder = log::folder()?;
    let all = read(&here.root, Some(repository), None)?.rows;
    let mut out = std::io::stdout();
    for row in &all[all.len().saturating_sub(RECENT)..] {
        println!("{}", line(row));
    }
    if !out.is_terminal() {
        return Ok(());
    }
    writeln!(out, "Waiting for agents in {repository}. Ctrl-C ends this")?;
    // A session's rows only grow, so their number says what is new.
    let mut done: HashMap<PathBuf, (u64, usize)> = HashMap::new();
    let mut started = false;
    loop {
        let mut new = Vec::new();
        for path in log::files(&folder) {
            let size = fs::metadata(&path).map_or(0, |m| m.len());
            let (old, told) = done.get(&path).copied().unwrap_or_default();
            if size == old {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&path) else {
                continue;
            };
            // The last line may still be on its way.
            let raw = &raw[..raw.rfind('\n').map_or(0, |n| n + 1)];
            let (rows, _) = log::parse(raw);
            done.insert(path, (raw.len() as u64, rows.len()));
            new.extend(rows.into_iter().skip(told));
        }
        new.sort_by(|a, b| a.time.cmp(&b.time));
        if started {
            for row in new.iter().filter(|r| r.repository == repository) {
                writeln!(out, "{}", line(row))?;
            }
        }
        started = true;
        std::thread::sleep(Duration::from_millis(500));
    }
}
