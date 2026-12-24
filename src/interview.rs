//! What nobody has decided yet: notes of the type question, in the order in which to ask them.
use crate::{
    Result,
    checkout::Checkout,
    codes::Code,
    header::Header,
    import::Person,
    links::{Index, Source, Trust},
    report::{Role, after_label, count, labelled, lead, role, short, stale},
    snapshot::Snapshot,
};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    fs,
};

/// Questions printed with all that is known about them. The others follow once these are answered.
const FULL: usize = 5;
/// Independent questions that a person may get at once.
const TOGETHER: usize = 3;
/// How long a question rests after "not now".
const REST: i32 = 14;
/// Sentences in other notes that are shown as perhaps undecided.
const DOUBTS: usize = 5;
/// Decisions named because what they rest on has changed.
const AGAIN: usize = 3;
/// A terminal cuts a line here without a word.
const LINE: usize = 4095;
/// What one part of a question may take.
const PART: usize = 400;
/// How notes say that a person has not decided something.
const PHRASES: [&str; 8] = [
    "not confirmed",
    "is unconfirmed",
    "not decided",
    "not yet decided",
    "not been decided",
    "nobody has decided",
    "is undecided",
    "still undecided",
];

struct Question {
    header: Header,
    path: String,
    text: String,
    /// Unanswered questions that come first.
    after: Vec<String>,
    /// What cannot go on without an answer.
    waits: Vec<String>,
}

impl Question {
    fn code(&self) -> &str {
        &self.header.code
    }

    fn rests(&self, today: jiff::civil::Date) -> Option<String> {
        let last = items(&self.text, "Asked").pop()?;
        let day: jiff::civil::Date = last.get(..10)?.parse().ok()?;
        // A day that is still to come is a slip of the pen.
        let days = day.until((jiff::Unit::Day, today)).ok()?.get_days();
        (0..REST).contains(&days).then_some(last)
    }

    /// The question with what is known. Codes help only an agent.
    fn show(&self, number: usize, codes: bool) -> String {
        let mut out = format!("{number}  {}", self.header.title);
        if codes {
            let _ = write!(out, "  ({})", self.code());
        }
        out.push('\n');
        let options = items(&self.text, "Options").into_iter().enumerate();
        let options: String = options
            .map(|(i, text)| format!("\n     {}. {}", i + 1, short(&text, PART)))
            .collect();
        let waits = match codes {
            true => self.waits.clone(),
            false => items(&self.text, "Waits for this"),
        };
        let after = codes.then(|| self.after.join(", "));
        // The first questions had another word for it.
        let today = labelled(&self.text, "Today");
        let parts = [
            ("Why", lead(&self.text, PART)),
            ("Today", today.or_else(|| labelled(&self.text, "Known"))),
            ("Options", Some(options)),
            ("Waits", Some(waits.join("; "))),
            ("After", after),
            ("Suggested", labelled(&self.text, "Suggested")),
            ("Against", labelled(&self.text, "Against it")),
        ];
        for (name, text) in parts {
            if let Some(text) = text.filter(|t| !t.is_empty()) {
                let text = match name {
                    "Options" => text,
                    _ => format!(
                        "{:width$}{}",
                        "",
                        short(&text, PART),
                        width = 10 - name.len()
                    ),
                };
                let _ = writeln!(out, "   {name}:{text}");
            }
        }
        out
    }
}

/// The items of a list under a label, without those that only hold a hint of the template.
fn items(note: &str, label: &str) -> Vec<String> {
    let (_, items) = after_label(note, label).unwrap_or_default();
    let texts = items.into_iter().map(|(_, text)| text);
    texts.filter(|t| !t.is_empty() && t != ":").collect()
}

pub(crate) fn is_question(path: &str) -> bool {
    Code::of_file(path).is_some_and(|c| c.kind == "540")
}

/// What a person answered, if a note that decides it is still missing.
pub(crate) fn answer(note: &str) -> Option<String> {
    labelled(note, "Answer")
}

/// All questions that are not archived. Those that most work waits for come first.
fn questions(files: &Snapshot) -> Vec<Question> {
    let mut all: BTreeMap<String, Question> = BTreeMap::new();
    let mut rest = Vec::new();
    for (path, text) in files.texts().filter(|(p, _)| Code::of_file(p).is_some()) {
        let Ok((header, _)) = Header::parse(text) else {
            continue;
        };
        if role(files, path) != Role::Note {
            continue;
        }
        rest.push((header.code.clone(), header.based_on.clone()));
        if is_question(path) {
            let question = Question {
                path: path.to_owned(),
                text: text.to_owned(),
                after: Vec::new(),
                waits: items(text, "Waits for this"),
                header,
            };
            all.insert(question.code().to_owned(), question);
        }
    }
    let open: BTreeSet<_> = all
        .values()
        .filter(|q| answer(&q.text).is_none())
        .map(|q| q.code().to_owned())
        .collect();
    for (code, based_on) in &rest {
        for first in based_on.iter().filter(|c| open.contains(*c) && *c != code) {
            if let Some(question) = all.get_mut(first)
                && !question.waits.iter().any(|w| w.contains(code))
            {
                question.waits.push(code.clone());
            }
            if let Some(question) = all.get_mut(code) {
                question.after.push(first.clone());
            }
        }
    }
    let mut all: Vec<_> = all.into_values().collect();
    // The id begins with the time at which the note was created.
    all.sort_by_key(|q| (std::cmp::Reverse(q.waits.len()), q.header.id));
    all
}

/// The questions to ask now: those that wait for no other one. Questions that wait for each other
/// are asked too, because nothing else would ever free them.
fn frontier(all: &[Question], today: jiff::civil::Date) -> Vec<&Question> {
    let open = all.iter().filter(|q| answer(&q.text).is_none());
    let open: Vec<_> = open.collect();
    // What the answers to come will free, step by step. The rest stands in or behind a circle.
    let mut free = BTreeSet::new();
    loop {
        let ready = |q: &&&Question| q.after.iter().all(|c| free.contains(c.as_str()));
        let new: BTreeSet<_> = open.iter().filter(ready).map(|q| q.code()).collect();
        if new.len() == free.len() {
            break;
        }
        free = new;
    }
    let now = open
        .into_iter()
        .filter(|q| q.after.is_empty() || !free.contains(q.code()));
    now.filter(|q| q.rests(today).is_none()).collect()
}

/// Sentences in other notes which say that something is not decided. A note that a question names
/// is on the list already.
fn doubts(files: &Snapshot, all: &[Question]) -> Vec<String> {
    let mut out = Vec::new();
    for (path, text) in files.texts() {
        let Some(code) = Code::of_file(path).map(|c| c.to_string()) else {
            continue;
        };
        let named = all.iter().any(|q| q.text.contains(&code));
        if named || is_question(path) || role(files, path) != Role::Note {
            continue;
        }
        let Ok((_, yaml)) = Header::parse(text) else {
            continue;
        };
        let body = text[yaml..].strip_prefix("---").unwrap_or_default();
        for sentence in sentences(body) {
            let low = sentence.to_lowercase();
            // What stands in quotation marks is an example of the words.
            let own: String = low.split(['"', '“', '”']).step_by(2).collect();
            if PHRASES.iter().any(|p| own.contains(p)) {
                out.push(format!("{code}: {}", short(&sentence, PART)));
            }
        }
    }
    out
}

/// Decisions that cite code which has changed, or rest on a note that was put away. Whether the
/// reason still holds is for a reader to say.
fn shaken(files: &Snapshot) -> Vec<String> {
    let index = Index::build(files);
    let changed: BTreeMap<_, _> = stale(&index)
        .filter(|(l, _)| l.trust != Trust::Moved)
        .map(|(l, _)| (l.from.as_str(), l.to.as_str()))
        .collect();
    let headers = files
        .texts()
        .filter_map(|(p, t)| Some((p, t, Header::parse(t).ok()?.0)));
    let headers: Vec<_> = headers.collect();
    let gone = headers.iter().filter(|(_, _, h)| h.is_archived());
    let gone: BTreeSet<_> = gone.map(|(_, _, h)| h.code.as_str()).collect();
    let mut out = Vec::new();
    for (path, text, h) in &headers {
        let decision = Code::of_file(path).is_some_and(|c| c.kind == "520");
        if !decision || h.is_archived() {
            continue;
        }
        let basis = h.based_on.iter().find(|c| gone.contains(c.as_str()));
        let why = match (basis, changed.get(path)) {
            (Some(code), _) => format!("It rests on {code}, which is archived."),
            (None, Some(to)) => format!("It cites lines of {to}, which have changed since."),
            (None, None) => continue,
        };
        let when = labelled(text, "Change it when");
        let when = when.map_or(String::new(), |w| {
            format!(" Change it when: {}", short(&w, PART))
        });
        out.push(format!("{} {} {why}{when}", h.code, h.title));
    }
    out
}

/// The sentences of a text, without code blocks.
fn sentences(body: &str) -> Vec<String> {
    let (mut out, mut text, mut code) = (Vec::new(), String::new(), false);
    for event in Parser::new_ext(body, Options::ENABLE_TABLES) {
        match event {
            Event::Start(Tag::CodeBlock(_)) => code = true,
            Event::End(TagEnd::CodeBlock) => code = false,
            Event::Text(t) if !code => text += &t,
            // An example in code decides nothing.
            Event::Code(t) => {
                let _ = write!(text, "\"{t}\"");
            }
            Event::SoftBreak | Event::HardBreak => text.push(' '),
            Event::End(TagEnd::Heading(_)) => text.clear(),
            Event::Start(Tag::Item)
            | Event::End(TagEnd::Paragraph | TagEnd::Item | TagEnd::TableCell) => {
                let all = std::mem::take(&mut text);
                let all = all.split_inclusive(". ").map(|s| s.trim().to_owned());
                out.extend(all.filter(|s| !s.is_empty()));
            }
            _ => {}
        }
    }
    out
}

pub(crate) fn today() -> jiff::civil::Date {
    jiff::Timestamp::now()
        .to_zoned_datetime(jiff::tz::TimeZone::system())
        .date()
}

/// The list that `undercar interview` prints.
pub fn list(files: &Snapshot, whole: bool) -> String {
    let most = |n: usize| if whole { usize::MAX } else { n };
    let (all, today) = (questions(files), today());
    let now = frontier(&all, today);
    let mut out = match now.len() {
        0 => "No open question to ask now.\n".to_owned(),
        n => format!(
            "{} to ask now, those that most work waits for first.\n",
            count(n, "open question")
        ),
    };
    if now.len() > 1 && now.iter().all(|q| q.after.is_empty()) {
        let _ = writeln!(
            out,
            "None of these depends on another one, so up to {TOGETHER} can be asked together."
        );
    }
    for (i, question) in now.iter().take(most(FULL)).enumerate() {
        let _ = write!(out, "\n{}", question.show(i + 1, true));
    }
    if now.len() > most(FULL) {
        out += "\nThen:\n";
        for question in &now[FULL..] {
            let _ = writeln!(out, "- {} {}", question.code(), question.header.title);
        }
    }
    let told: BTreeSet<_> = now.iter().map(|q| q.code()).collect();
    let mut section = |head: &str, lines: Vec<String>| {
        if !lines.is_empty() {
            let _ = write!(out, "\n{head}\n- {}\n", lines.join("\n- "));
        }
    };
    let (mut done, mut rest, mut blocked) = (Vec::new(), Vec::new(), Vec::new());
    for q in all.iter().filter(|q| !told.contains(q.code())) {
        let name = format!("{} {}", q.code(), q.header.title);
        if let Some(answer) = answer(&q.text) {
            done.push(format!("{name} Answer: {}", short(&answer, PART)));
        } else if let Some(asked) = q.rests(today) {
            rest.push(format!("{name} {}", short(&asked, PART)));
        } else {
            blocked.push(format!("{name} After {}", q.after.join(", ")));
        }
    }
    section(
        "Answered, but no note says so yet. Write each answer into the note that covers it, or into a new decision. Then run undercar archive CODE --replaced-by NOTE:",
        done,
    );
    section("Waits for another question:", blocked);
    section(&format!("Rests for {REST} days after \"not now\":"), rest);
    let cut = |mut lines: Vec<String>, max: usize| {
        let more = lines.len().saturating_sub(max);
        lines.truncate(max);
        if more > 0 {
            lines.push(format!("{more} more: undercar interview --all"));
        }
        lines
    };
    section(
        "Other notes that say something is not decided. If it still is, add a question that names the note:",
        cut(doubts(files, &all), most(DOUBTS)),
    );
    section(
        "Decisions whose ground has changed. Ask again only if the reason no longer holds:",
        cut(shaken(files), most(AGAIN)),
    );
    if !now.is_empty() {
        out += "\nKeep an answer:   undercar interview CODE \"ANSWER\" --by WHO\nNot now:          undercar interview CODE --later\nDoesn't matter:   undercar archive CODE --reason \"WHY\"\n";
    }
    out
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A text that Markdown shows as it is.
fn escaped(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if "\\`*_[]<>&~".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Puts an answer into a note, in place of an earlier one with all of its lines.
fn with_answer(note: &str, answer: &str) -> String {
    let mut lines: Vec<_> = note.trim_end().lines().collect();
    let line = format!("**Answer:** {answer}");
    match lines.iter().position(|l| l.starts_with("**Answer:**")) {
        Some(at) => {
            let old = lines[at..].iter().take_while(|l| !l.trim().is_empty());
            let end = at + old.count();
            lines.splice(at..end, [line.as_str()]);
        }
        None => lines.extend(["", &line]),
    }
    lines.join("\n") + "\n"
}

/// Adds a time at which somebody asked and got no answer, after the earlier ones.
fn with_later(note: &str, entry: &str) -> String {
    let mut lines: Vec<_> = note.trim_end().lines().collect();
    let Some(at) = lines.iter().position(|l| l.starts_with("**Asked:**")) else {
        let entry = format!("- {entry}");
        lines.extend(["", "**Asked:**", "", &entry]);
        return lines.join("\n") + "\n";
    };
    // The list ends where another part starts.
    let rest = lines[at + 1..].iter();
    let mut end = at
        + 1
        + rest
            .take_while(|l| !l.starts_with("**") && !l.starts_with('#'))
            .count();
    while lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    // Another mark would start a second list.
    let mut marks = lines[at + 1..end].iter().filter_map(|l| l.chars().next());
    let mark = marks.rfind(|c| "-*+".contains(*c)).unwrap_or('-');
    let entry = format!("{mark} {entry}");
    lines.insert(end, &entry);
    if end == at + 1 {
        lines.insert(end, "");
    }
    lines.join("\n") + "\n"
}

/// Writes down what a person said to a question: an answer, or "not now" if there is none.
pub fn keep(files: &Snapshot, code: &str, said: Option<&str>, by: &str) -> Result<String> {
    let all = questions(files);
    let question = all.iter().find(|q| q.code() == code);
    let question = question.ok_or_else(|| format!("no open question has the code {code}"))?;
    let (by, day) = (one_line(by), today());
    if by.is_empty() {
        return Err("say who answered with --by NAME".into());
    }
    let windows = question.text.contains("\r\n");
    let note = question.text.replace("\r\n", "\n");
    let (text, good) = match said.map(one_line) {
        Some(said) if said.is_empty() => return Err("the answer is empty".into()),
        Some(said) => {
            let said = format!("{said} ({by}, {day})");
            // Plain words need no marks that hinder reading.
            let same = |text: &str| answer(text).as_ref() == Some(&said);
            let plain = with_answer(&note, &said);
            let text = match same(&plain) {
                true => plain,
                false => with_answer(&note, &escaped(&said)),
            };
            let good = same(&text);
            (text, good)
        }
        None => {
            let text = with_later(&note, &escaped(&format!("{day}, not now, said {by}")));
            let good = items(&text, "Asked").len() == items(&note, "Asked").len() + 1;
            (text, good)
        }
    };
    if !good {
        return Err(format!(
            "cannot add this to {}. Write it there by hand",
            question.path
        )
        .into());
    }
    let text = match windows {
        true => text.replace('\n', "\r\n"),
        false => text,
    };
    fs::write(files.root().join(&question.path), text)?;
    Ok(question.path.clone())
}

/// Asks a person one question after the other, until none is left or the person stops.
pub fn ask(person: &mut Person, by: &str) -> Result<String> {
    let (mut seen, mut kept) = (Vec::<String>::new(), BTreeSet::new());
    // The question that a person wants to see once more, and the one that they answered last.
    let (mut again, mut last) = (None::<String>, None::<String>);
    loop {
        // An answer can open the next question.
        let files = Snapshot::worktree()?;
        let all = questions(&files);
        let question = match again.take() {
            Some(code) => all.iter().find(|q| q.code() == code),
            None => {
                let mut now = frontier(&all, today()).into_iter();
                now.find(|q| !seen.iter().any(|s| s == q.code()))
            }
        };
        let Some(question) = question else {
            break;
        };
        let code = question.code().to_owned();
        if !seen.contains(&code) {
            seen.push(code.clone());
        }
        let number = seen.iter().position(|s| *s == code).map_or(0, |i| i + 1);
        person.show(&format!("\n{}", question.show(number, false)))?;
        let suggested = labelled(&question.text, "Suggested");
        let options = items(&question.text, "Options");
        let mut ways = "Answer in your own words".to_owned();
        if !options.is_empty() {
            ways += ", with the number of an option";
        }
        if suggested.is_some() {
            ways += ", or with yes to the suggestion";
        }
        let back = last.as_ref().filter(|l| **l != code);
        let back = back.map_or("", |_| " back changes the last answer.");
        person.show(&format!(
            "{ways}.\nOr type later, never if it doesn't matter to you, or stop. Enter alone skips it.{back}"
        ))?;
        let line = loop {
            let line = person.asks("> ")?;
            let odd = line
                .trim_end()
                .contains(|c: char| c.is_control() && c != '\t');
            if odd || line.len() >= LINE {
                person.show("This cannot be read: an arrow key is in it, or it is too long. Please type it again")?;
                continue;
            }
            break line;
        };
        // Without a line end, nobody is there any more.
        if !line.ends_with('\n') {
            break;
        }
        let said = one_line(&line);
        let plain = said.to_lowercase();
        let plain = plain.trim_end_matches(['.', '!']);
        let option = plain.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
        let option = option.and_then(|n| options.get(n));
        match (plain, &suggested) {
            ("", _) => continue,
            ("stop", _) => break,
            ("back", _) if last.is_some() => {
                // The question that is on the screen now comes again after it.
                seen.retain(|s| *s != code || kept.contains(s));
                again = last.clone();
                continue;
            }
            ("later", _) => drop(keep(&files, &code, None, by)?),
            ("never", _) => {
                let why = format!("It doesn't matter, said {}", one_line(by));
                Checkout::open()?.archive(&code, Some(&why), None)?;
            }
            _ => {
                let words = match (plain, &suggested) {
                    ("yes" | "y", Some(text)) => format!("Yes. {text}"),
                    _ => option.unwrap_or(&said).clone(),
                };
                drop(keep(&files, &code, Some(&words), by)?);
                // A number can also be the answer itself, so say how it was taken.
                person.show(&format!("Written down: {words}"))?;
            }
        }
        // An archived question cannot come back.
        last = (plain != "never").then(|| code.clone());
        kept.insert(code);
    }
    Ok(match (seen.len(), kept.len()) {
        (0, _) => "No open question to ask now\n".into(),
        (_, 0) => "Nothing was written down\n".into(),
        (_, n) => format!(
            "\nWritten down for {}. undercar save \"Answers from an interview\" shares them. An agent then writes the decisions\n",
            count(n, "question")
        ),
    })
}
