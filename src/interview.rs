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
const REST: i64 = 14;
/// Sentences in other notes that are shown as perhaps undecided.
const DOUBTS: usize = 5;
/// Decisions named because what they rest on has changed.
const AGAIN: usize = 3;
/// What one part of a question may take.
const PART: usize = 400;
/// How notes say that a person has not decided something.
const PHRASES: [&str; 8] = [
    "not confirmed",
    "unconfirmed",
    "not decided",
    "not yet decided",
    "not been decided",
    "nobody has decided",
    "undecided",
    "open question",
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
        let (_, asked) = after_label(&self.text, "Asked").unwrap_or_default();
        let last = asked.into_iter().last()?.1;
        let day: jiff::civil::Date = last.get(..10)?.parse().ok()?;
        (today.since(day).ok()?.get_days() < REST as i32).then_some(last)
    }

    /// The question with what is known, for a person or an agent that asks one.
    fn show(&self, number: usize) -> String {
        let mut out = format!("{number}  {}  ({})\n", self.header.title, self.code());
        let options = after_label(&self.text, "Options").unwrap_or_default().1;
        let options: Vec<_> = options.into_iter().map(|(_, text)| text).collect();
        let parts = [
            ("Why", lead(&self.text, PART)),
            ("Known", labelled(&self.text, "Known")),
            ("Options", Some(options.join(" | "))),
            ("Waits", Some(self.waits.join("; "))),
            ("Suggested", labelled(&self.text, "Suggested")),
            ("Against", labelled(&self.text, "Against it")),
        ];
        for (name, text) in parts {
            if let Some(text) = text.filter(|t| !t.is_empty()) {
                let _ = writeln!(out, "   {:<11}{}", format!("{name}:"), short(&text, PART));
            }
        }
        out
    }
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
            let waits = after_label(text, "Waits for this").unwrap_or_default().1;
            let question = Question {
                path: path.to_owned(),
                text: text.to_owned(),
                after: Vec::new(),
                waits: waits.into_iter().map(|(_, text)| text).collect(),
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

/// The questions to ask now. If each waits for another one, nothing would ever be asked, so then
/// the order gives way.
fn frontier(all: &[Question], today: jiff::civil::Date) -> Vec<&Question> {
    let open = all.iter().filter(|q| answer(&q.text).is_none());
    let open: Vec<_> = open.collect();
    let free = |q: &&&Question| q.after.is_empty();
    let first: Vec<_> = match open.iter().any(|q| q.after.is_empty()) {
        true => open.iter().filter(free).copied().collect(),
        false => open,
    };
    let awake = first.into_iter().filter(|q| q.rests(today).is_none());
    awake.collect()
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
            Event::Start(Tag::Item)
            | Event::End(
                TagEnd::Paragraph | TagEnd::Item | TagEnd::TableCell | TagEnd::Heading(_),
            ) => {
                let all = std::mem::take(&mut text);
                let all = all.split_inclusive(". ").map(|s| s.trim().to_owned());
                out.extend(all.filter(|s| !s.is_empty()));
            }
            _ => {}
        }
    }
    out
}

fn today() -> jiff::civil::Date {
    jiff::Timestamp::now()
        .to_zoned_datetime(jiff::tz::TimeZone::system())
        .date()
}

/// The list that `undercar interview` prints.
pub fn list(files: &Snapshot) -> String {
    let (all, today) = (questions(files), today());
    let now = frontier(&all, today);
    let mut out = match now.len() {
        0 => "No open question to ask now.\n".to_owned(),
        n => format!(
            "{} to ask now, those that most work waits for first.\n",
            count(n, "open question")
        ),
    };
    if now.len() > 1 {
        let _ = writeln!(
            out,
            "None of these depends on another one, so up to {TOGETHER} can be asked together."
        );
    }
    for (i, question) in now.iter().take(FULL).enumerate() {
        let _ = write!(out, "\n{}", question.show(i + 1));
    }
    if now.len() > FULL {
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
            lines.push(format!("{more} more"));
        }
        lines
    };
    section(
        "Other notes that say something is not decided. If it still is, add a question that names the note:",
        cut(doubts(files, &all), DOUBTS),
    );
    section(
        "Decisions whose ground has changed. Ask again only if the reason no longer holds:",
        cut(shaken(files), AGAIN),
    );
    if !now.is_empty() {
        out += "\nKeep an answer:   undercar interview CODE \"ANSWER\" --by WHO\nNot now:          undercar interview CODE --later\nDoesn't matter:   undercar archive CODE --reason \"WHY\"\n";
    }
    out
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Puts an answer into a note, in place of an earlier one.
fn with_answer(note: &str, answer: &str) -> String {
    let line = format!("**Answer:** {answer}");
    let old = note.lines().position(|l| l.starts_with("**Answer:**"));
    match old {
        Some(at) => {
            let lines = note.lines().enumerate();
            let lines = lines.map(|(i, l)| if i == at { &line } else { l });
            lines.collect::<Vec<_>>().join("\n") + "\n"
        }
        None => format!("{}\n\n{line}\n", note.trim_end()),
    }
}

/// Adds a time at which somebody asked and got no answer.
fn with_later(note: &str, entry: &str) -> String {
    let mut lines: Vec<_> = note.trim_end().lines().map(str::to_owned).collect();
    let entry = format!("- {entry}");
    match lines.iter().position(|l| l.starts_with("**Asked:**")) {
        Some(at) => {
            let items = lines[at + 1..]
                .iter()
                .take_while(|l| l.is_empty() || l.starts_with("- "));
            let mut end = at + 1 + items.count();
            while lines[end - 1].is_empty() {
                end -= 1;
            }
            lines.insert(end, entry);
        }
        None => lines.extend([String::new(), "**Asked:**".into(), String::new(), entry]),
    }
    lines.join("\n") + "\n"
}

/// Writes down what a person said to a question: an answer, or "not now" if there is none.
pub fn keep(files: &Snapshot, code: &str, said: Option<&str>, by: &str) -> Result<String> {
    let all = questions(files);
    let question = all.iter().find(|q| q.code() == code);
    let question = question.ok_or_else(|| format!("no open question has the code {code}"))?;
    let (by, day) = (one_line(by), today());
    let text = match said.map(one_line) {
        Some(said) if said.is_empty() => return Err("the answer is empty".into()),
        Some(said) => with_answer(&question.text, &format!("{said} ({by}, {day})")),
        None => with_later(&question.text, &format!("{day}, not now, said {by}")),
    };
    let kept = match said {
        Some(_) => answer(&text).is_some(),
        None => after_label(&text, "Asked").is_some_and(|(_, items)| !items.is_empty()),
    };
    if !kept {
        return Err(format!(
            "cannot add this to {}. Write it there by hand",
            question.path
        )
        .into());
    }
    fs::write(files.root().join(&question.path), text)?;
    Ok(question.path.clone())
}

/// Asks a person one question after the other, until none is left or the person stops.
pub fn ask(person: &mut Person, by: &str) -> Result<String> {
    let (mut seen, mut kept) = (BTreeSet::new(), 0);
    loop {
        // An answer can open the next question.
        let files = Snapshot::worktree()?;
        let all = questions(&files);
        let now = frontier(&all, today());
        let Some(question) = now.into_iter().find(|q| !seen.contains(q.code())) else {
            break;
        };
        let code = question.code().to_owned();
        seen.insert(code.clone());
        person.show(&format!("\n{}", question.show(seen.len())))?;
        let suggested = labelled(&question.text, "Suggested");
        let yes = match suggested {
            Some(_) => "yes for the suggestion, ",
            None => "",
        };
        person.show(&format!(
            "Your answer, or: {yes}later, never if it doesn't matter, stop. Enter alone skips it"
        ))?;
        let line = person.asks("> ")?;
        // Without a line end, nobody is there any more.
        if !line.ends_with('\n') {
            break;
        }
        let said = one_line(&line);
        let plain = said.to_lowercase();
        match (plain.as_str(), &suggested) {
            ("", _) => continue,
            ("stop", _) => break,
            ("later", _) => drop(keep(&files, &code, None, by)?),
            ("never", _) => {
                let why = format!("It doesn't matter, said {}", one_line(by));
                Checkout::open()?.archive(&code, Some(&why), None)?;
            }
            ("yes" | "y", Some(text)) => {
                drop(keep(&files, &code, Some(&format!("Yes. {text}")), by)?);
            }
            _ => drop(keep(&files, &code, Some(&said), by)?),
        }
        kept += 1;
    }
    Ok(match (seen.len(), kept) {
        (0, _) => "No open question to ask now\n".into(),
        (_, 0) => "Nothing was written down\n".into(),
        (_, n) => format!(
            "\n{} written down. undercar save \"Answers from an interview\" shares them. An agent then writes the decisions\n",
            count(n, "answer")
        ),
    })
}
