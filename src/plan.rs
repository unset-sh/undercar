//! What a note promises about the code under `**Done when:**`, such as a function that has to be
//! gone. Undercar compares it with the files, so that nobody has to believe a tick.
use crate::{
    codes::Code,
    header::Header,
    history,
    links::{Source, matching},
    report::{Role, count, items_after, role},
    snapshot::Snapshot,
};
use std::fmt::Write;

/// Places that an answer names before it only counts them.
const PLACES: usize = 3;

/// One line of the list.
pub(crate) struct Line {
    /// As the note has it, without its tick.
    pub text: String,
    pub ticked: bool,
    /// `None` if only a person or a test can tell. `Err` if it begins like a promise and is none.
    pub promise: Option<Result<Promise, ()>>,
}

pub(crate) struct Promise {
    /// Whether it has to be there, or gone.
    there: bool,
    what: What,
}

enum What {
    /// A path, a folder or a pattern.
    File(String),
    /// Exact words, and where to look for them. Everywhere but in the notes without a place.
    Text(String, Option<String>),
}

/// How a promise compares with the files.
#[derive(PartialEq)]
pub(crate) enum State {
    Holds,
    /// Why it does not hold.
    Open(String),
    /// Why nobody can say.
    Unsure(String),
}

/// `` no text `a` in `b` ``, `` text `a` ``, `` no file `a` `` or `` file `a` ``.
fn promise(line: &str) -> Option<Result<Promise, ()>> {
    let (there, rest) = match line.strip_prefix("no ") {
        Some(rest) => (false, rest),
        None => (true, line),
    };
    let (text, rest) = match (rest.strip_prefix("text `"), rest.strip_prefix("file `")) {
        (Some(rest), _) => (true, rest),
        (_, Some(rest)) => (false, rest),
        _ => return None,
    };
    let rest = rest.strip_suffix('.').unwrap_or(rest);
    let rest = rest.strip_suffix('`');
    let words = |w: &str| (!w.trim().is_empty() && !w.contains('`')).then(|| w.to_owned());
    let what = rest.and_then(|rest| match rest.split_once("` in `") {
        Some((a, place)) if text => Some(What::Text(words(a)?, Some(words(place)?))),
        Some(_) => None,
        None if text => Some(What::Text(words(rest)?, None)),
        None => Some(What::File(words(rest)?)),
    });
    Some(what.map(|what| Promise { there, what }).ok_or(()))
}

/// The list of a note under `**Done when:**`.
pub(crate) fn lines(note: &str) -> Vec<Line> {
    // Most notes have none, and reading Markdown takes time.
    if !note.contains("Done when") {
        return Vec::new();
    }
    let (_, items) = items_after(note, "Done when", "`").unwrap_or_default();
    let items = items.into_iter().map(|(_, all)| {
        let ticked = all.starts_with("[x]") || all.starts_with("[X]");
        let text = match ticked {
            true => &all[3..],
            false => all.trim_start_matches("[ ]"),
        };
        let text = text.trim();
        Line {
            text: text.to_owned(),
            ticked,
            promise: promise(text),
        }
    });
    items.collect()
}

/// The lines where words stand alone, so that `old` is not found in `older`.
fn found(text: &str, words: &str) -> Vec<usize> {
    let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let (first, last) = (words.chars().next(), words.chars().next_back());
    let alone = |at: usize| {
        let before = text[..at].chars().next_back();
        let after = text[at + words.len()..].chars().next();
        !(part(first) && part(before) || part(last) && part(after))
    };
    let mut lines: Vec<_> = text
        .match_indices(words)
        .filter(|(at, _)| alone(*at))
        .map(|(at, _)| at)
        .collect();
    // Counts each line break once, however many places there are.
    let (mut line, mut from) = (1, 0);
    for at in &mut lines {
        line += text[from..*at].matches('\n').count();
        from = *at;
        *at = line;
    }
    lines.dedup();
    lines
}

/// The first places, and how many more there are.
fn places(all: &[String]) -> String {
    let first = all[..all.len().min(PLACES)].join(", ");
    match all.len() {
        n if n > PLACES => format!("{}, such as {first}", count(n, "place")),
        _ => first,
    }
}

impl Promise {
    pub fn state(&self, files: &Snapshot) -> State {
        // A plan names what has to go, so notes never count as a place where it still is.
        let notes = files.config.as_ref().map(|c| format!("{}/", c.notes));
        let notes = |p: &str| {
            let inside = notes.as_ref().is_some_and(|n| p.starts_with(n.as_str()));
            inside || Code::of_file(p).is_some()
        };
        let all = files.files.keys().map(String::as_str);
        match &self.what {
            What::File(path) => {
                let there = matching(path, all);
                match (self.there, there.is_empty()) {
                    (true, false) => State::Holds,
                    (true, true) => State::Open("no such file".into()),
                    (false, false) => {
                        let there: Vec<_> = there.iter().map(|p| (*p).to_owned()).collect();
                        State::Open(format!("still there: {}", places(&there)))
                    }
                    (false, true) => match path.contains(['*', '?', '[']) {
                        // A plan with a slip of the pen must not look finished.
                        false if !history::had(files, path.trim_end_matches('/')) => {
                            State::Unsure(match !matches!(files.repository().is_shallow(), Ok(false)) {
                                true => "this clone lacks older commits, so it may never have been there".into(),
                                false => "no commit here ever had it. Is the path right?".into(),
                            })
                        }
                        _ => State::Holds,
                    },
                }
            }
            What::Text(words, place) => {
                let within: Vec<_> = match place {
                    Some(place) => matching(place, all),
                    None => all.filter(|p| !notes(p)).collect(),
                };
                if within.is_empty() {
                    let place = place.as_deref().unwrap_or("this repository");
                    return match self.there {
                        true => State::Open(format!("{place} has no file")),
                        false => State::Unsure(format!(
                            "{place} has no file, so nothing was searched. Is the path right?"
                        )),
                    };
                }
                let mut hits = Vec::new();
                let mut unread = Vec::new();
                for path in within {
                    match &files.files[path].text {
                        Ok(text) => hits.extend(
                            found(text, words)
                                .iter()
                                .map(|line| format!("{path}:{line}")),
                        ),
                        // No text can be in there.
                        Err("binary") => {}
                        Err(_) => unread.push(path.to_owned()),
                    }
                }
                match (self.there, hits.is_empty(), unread.is_empty()) {
                    (true, false, _) | (false, true, true) => State::Holds,
                    (false, false, _) => State::Open(format!("still in {}", places(&hits))),
                    (true, true, true) => State::Open("not found".into()),
                    (_, true, false) => {
                        State::Unsure(format!("not found, but not read: {}", places(&unread)))
                    }
                }
            }
        }
    }
}

/// Every note that promises something about the code and still counts.
fn plans(files: &Snapshot) -> impl Iterator<Item = (&str, Header, Vec<Line>)> {
    let notes = files.texts().filter(|(p, _)| Code::of_file(p).is_some());
    notes.filter_map(|(path, text)| {
        let lines = lines(text);
        if !lines.iter().any(|l| l.promise.is_some()) || role(files, path) != Role::Note {
            return None;
        }
        Some((path, Header::parse(text).ok()?.0, lines))
    })
}

/// What `check` says about all of them. With an older version, only what the change since then
/// finished or undid.
pub(crate) fn check(files: &Snapshot, since: Option<&Snapshot>) -> String {
    let mut plans = plans(files).peekable();
    if plans.peek().is_none() {
        return String::new();
    }
    if let Some(then) = since {
        return changed(files, then, plans);
    }
    let main = files.main();
    let main = main.and_then(|commit| {
        let there = Snapshot::at_in(files.root(), &commit).ok()?;
        Some((commit, there))
    });
    let mut out = String::from("\nPLANS. What notes promise about the code, compared with it");
    let _ = match &main {
        Some((commit, _)) => writeln!(
            out,
            " here and on the main branch at the last fetch ({commit})"
        ),
        None => writeln!(out, " here. No main branch was fetched to compare with"),
    };
    for (path, header, lines) in plans {
        let (mut all, mut here, mut merged, mut people) = (0, 0, 0, 0);
        let mut rest = String::new();
        for line in &lines {
            let promise = match &line.promise {
                None => {
                    people += usize::from(!line.ticked);
                    continue;
                }
                Some(Err(())) => {
                    let _ = writeln!(
                        rest,
                        "      not understood: {}. Write it like: no text `NAME` in `PATH`",
                        line.text
                    );
                    continue;
                }
                Some(Ok(promise)) => promise,
            };
            all += 1;
            let there = main.as_ref().map(|(_, m)| promise.state(m) == State::Holds);
            merged += usize::from(there == Some(true));
            let (label, why) = match promise.state(files) {
                State::Holds => {
                    here += 1;
                    if there != Some(false) {
                        continue;
                    }
                    ("only here, not on the main branch", String::new())
                }
                State::Open(why) if there == Some(true) => ("only on the main branch", why),
                State::Open(why) if line.ticked => ("ticked off, but not so", why),
                State::Open(why) => ("not yet", why),
                State::Unsure(why) => ("not sure", why),
            };
            let _ = write!(rest, "      {label}: {}", line.text);
            let _ = match why.is_empty() {
                true => writeln!(rest),
                false => writeln!(rest, " ({why})"),
            };
        }
        let _ = write!(
            out,
            "  {path} \"{}\": {here} of {all} hold here",
            header.title
        );
        if main.is_some() {
            let _ = write!(out, ", {merged} on the main branch");
        }
        if people > 0 {
            let _ = write!(out, ". {people} more only a person or a test can tell");
        }
        let _ = writeln!(out, "\n{}", rest.trim_end_matches('\n'));
        if rest.is_empty() {
            // The line above ends with an empty one.
            out.pop();
        }
    }
    out
}

fn changed<'a>(
    files: &Snapshot,
    then: &Snapshot,
    plans: impl Iterator<Item = (&'a str, Header, Vec<Line>)>,
) -> String {
    let (mut undone, mut done) = (String::new(), String::new());
    for (path, _, lines) in plans {
        for line in lines {
            let Some(Ok(promise)) = line.promise else {
                continue;
            };
            let _ = match (promise.state(then), promise.state(files)) {
                (State::Holds, State::Open(why)) => {
                    writeln!(undone, "  {path}: {} ({why})", line.text)
                }
                (State::Open(_), State::Holds) => writeln!(done, "  {path}: {}", line.text),
                _ => continue,
            };
        }
    }
    let mut out = String::new();
    if !undone.is_empty() {
        let _ = write!(
            out,
            "\nUNDONE. These held before your change. Repair it, or correct the plan with a person's yes\n{undone}"
        );
    }
    if !done.is_empty() {
        let _ = write!(out, "\nDONE by this change, as planned\n{done}");
    }
    out
}

/// The list of a task without what is done, for an agent that works on it.
pub(crate) fn open(files: &Snapshot, path: &str) -> Vec<String> {
    let lines = files.text(path).map(lines).unwrap_or_default();
    let open = lines.into_iter().filter_map(|line| {
        let plain = line.text.replace('`', "");
        match &line.promise {
            Some(Ok(promise)) => match promise.state(files) {
                State::Holds => None,
                State::Open(why) | State::Unsure(why) => Some(format!("{} ({why})", line.text)),
            },
            _ => (!line.ticked).then_some(plain),
        }
    });
    open.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_exact_form_is_a_promise() {
        for good in [
            "no text `a b` in `src/**`",
            "text `a`.",
            "no file `src/old.rs`",
            "file `docs`",
        ] {
            assert!(matches!(promise(good), Some(Ok(_))), "{good}");
        }
        for wrong in [
            "no text `a` in src",
            "no file `a` in `b`",
            "file `a` and `b`",
            "text ``",
            "no text `a`, `b`",
        ] {
            assert!(matches!(promise(wrong), Some(Err(()))), "{wrong}");
        }
        for other in ["The pump is quiet", "no text is lost", "file the report"] {
            assert!(promise(other).is_none(), "{other}");
        }
    }

    #[test]
    fn words_are_found_only_where_they_stand_alone() {
        assert_eq!(found("old\nolder\n(old) old\n_old\nbold", "old"), [1, 3]);
        assert_eq!(found("a \"pg\": 1\npg", "\"pg\""), [1]);
        assert_eq!(found("é.old\n.old.x", ".old"), [1, 2]);
    }
}
