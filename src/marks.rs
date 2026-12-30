//! What agents said about a note, guide or skill that they used: wrong, useless or right. Each
//! mark is a small file of its own in `marks/` of the notes folder, so no two agents ever change
//! the same one. A mark counts only for the words that it was made about. Once someone changes
//! them, it is over by itself.
use crate::{
    Result,
    branch::{self, Notes},
    codes::Code,
    guides,
    header::Header,
    links::Source,
    log::{self, Event, Row},
    others,
    report::{LEAD, count, short},
    skills,
    snapshot::Snapshot,
};
use pulldown_cmark::{Event as Text, Parser};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    time::Duration,
};

/// The word for taking back one's own mark, in the place of a verdict.
pub const WITHDRAW: &str = "withdraw";
/// How many agents have to find a note useless for a file before only its title is left there.
const ENOUGH: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Wrong,
    Useless,
    Right,
}

impl Verdict {
    pub const NAMES: [&str; 3] = ["wrong", "useless", "right"];

    pub fn parse(word: &str) -> Option<Self> {
        Some(match word {
            "wrong" => Self::Wrong,
            "useless" => Self::Useless,
            "right" => Self::Right,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mark {
    /// The ID of a note, which stays when the note gets a new code, or the path of another file.
    pub about: String,
    pub says: Verdict,
    pub why: String,
    /// In UTC.
    pub time: String,
    /// Stands for the words that it is about.
    pub words: String,
    /// The files for which it was useless.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
}

impl Mark {
    fn day(&self) -> &str {
        self.time.get(..10).unwrap_or(&self.time)
    }
}

/// Takes the marks out of the files of a checkout, because they are no text about the code.
/// Returns also how many cannot be read.
pub fn take(
    files: &mut BTreeMap<String, crate::snapshot::File>,
    notes: &str,
) -> (Vec<Mark>, usize) {
    let inside = format!("{notes}/marks/");
    let (mut all, mut bad) = (Vec::new(), 0);
    files.retain(|path, file| {
        let mark = path.starts_with(&inside) && path.ends_with(".json");
        if mark {
            let text = file.text.as_deref().unwrap_or_default();
            match serde_json::from_str(text) {
                Ok(mark) => all.push(mark),
                Err(_) => bad += 1,
            }
        }
        !mark
    });
    all.sort_by(|a: &Mark, b: &Mark| a.time.cmp(&b.time));
    (all, bad)
}

/// Stands for the visible words of a text. The header and the targets of links are left out,
/// because `undercar repin` and `undercar move` change them without changing what a note says.
pub fn words(text: &str) -> String {
    let at = Header::parse(text).map_or(0, |(_, at)| at);
    let mut out = String::new();
    for event in Parser::new(&text[at..]) {
        if let Text::Text(t) | Text::Code(t) = event {
            out += &t;
            out.push(' ');
        }
    }
    let kind = gix::hash::Kind::Sha1;
    let id = gix::objs::compute_hash(kind, gix::object::Kind::Blob, out.as_bytes());
    id.map_or_else(|_| String::new(), |id| id.to_hex_with_len(12).to_string())
}

/// What the marks and the header say about how far a note can be trusted.
#[derive(Default)]
pub struct Standing<'a> {
    /// The newest doubt that nobody answered since.
    pub doubt: Option<&'a Mark>,
    /// The file with its text for the code of this branch.
    pub later: Option<&'a str>,
    /// The day on which someone last compared it with the code.
    pub checked: Option<&'a str>,
    /// How many agents had no use for it at each file.
    useless: BTreeMap<&'a str, usize>,
}

impl<'a> Standing<'a> {
    pub fn of(files: &'a Snapshot, text: &str, header: &'a Header) -> Self {
        let day = header.verified.as_deref().and_then(|v| v.get(..10));
        let day = day.filter(|d| d.parse::<jiff::civil::Date>().is_ok());
        let mut out = Self {
            checked: day,
            ..Self::default()
        };
        let later = files.later.iter();
        let mut later = later.filter(|l| l.own && l.about() == Some(header.id));
        out.later = later.next().map(|l| l.place.as_str());
        let id = header.id.to_string();
        let mut mine = files.marks.iter().filter(|m| m.about == id).peekable();
        if mine.peek().is_none() {
            return out;
        }
        let now = words(text);
        // The oldest comes first, so the last word wins.
        for mark in mine.filter(|m| m.words == now) {
            match mark.says {
                Verdict::Wrong => out.doubt = Some(mark),
                Verdict::Right => {
                    out.doubt = None;
                    out.checked = out.checked.max(Some(mark.day()));
                }
                Verdict::Useless => {
                    for file in &mark.files {
                        *out.useless.entry(file).or_default() += 1;
                    }
                }
            }
        }
        out
    }

    pub fn useless(&self, file: &str) -> usize {
        self.useless.get(file).copied().unwrap_or_default()
    }

    /// Whether enough agents had no use for it at this file.
    pub fn idle(&self, file: &str) -> bool {
        self.useless(file) >= ENOUGH
    }

    /// The line that an agent sees below the note.
    pub fn warning(&self, code: &str) -> Option<String> {
        let later = self.later.map(|place| {
            format!(
                "Its text for the code of this branch waits in {place}. Read and change that one."
            )
        });
        let all: Vec<_> = later.into_iter().chain(self.doubted(code)).collect();
        (!all.is_empty()).then(|| all.join(" "))
    }

    fn doubted(&self, code: &str) -> Option<String> {
        let mark = self.doubt?;
        let why = short(&mark.why.replace(char::is_control, " "), LEAD);
        Some(format!(
            "Doubted on {}: \"{why}\" Check it before you rely on it. Then correct the note, or run undercar mark {code} right \"HOW YOU CHECKED\".",
            mark.day()
        ))
    }
}

/// Whether a name in a header stands for an agent and not for a person.
fn is_agent(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["agent", "an agent", "claude", "codex"].contains(&name.as_str())
}

/// Who stands behind a note and how it was checked, in a few words. It says only what the note
/// and its history show, because an agent cannot tell a guess from a fact.
pub fn sure(header: &Header, standing: &Standing, approved: bool, tested: bool) -> String {
    let by = header.by();
    let person = by.iter().any(|n| !is_agent(n));
    let mut out = Vec::new();
    // Only the role, because a name helps no agent and the text goes into its answers.
    let agent = by.iter().any(|n| is_agent(n));
    let who = match (person, agent) {
        (true, true) => "by a person and an agent",
        (true, false) => "by a person",
        (false, true) => "by an agent",
        (false, false) => "",
    };
    if !who.is_empty() {
        out.push(who.to_owned());
    }
    if approved {
        out.push("approved".into());
    }
    if tested {
        out.push("has tests".into());
    }
    if let Some(day) = standing.checked {
        out.push(format!("checked {day}"));
    }
    if !person && !approved && !tested && standing.checked.is_none() {
        out.push("unchecked".into());
    }
    out.join(", ")
}

/// What a call named.
struct Target {
    about: String,
    /// How the answer calls it.
    name: String,
    words: String,
    note: bool,
}

/// Name, path and shared text of each guide and skill.
fn named(files: &Snapshot) -> Vec<(String, String, String)> {
    let guides = guides::all(files).into_iter();
    let guides = guides.map(|g| (g.name.clone(), g.path.clone(), g.shared()));
    guides.chain(skills::shared(files)).collect()
}

/// Finds what a call named. A new mark needs a text that others see too, and an old one does not.
fn target(files: &Snapshot, raw: &str, new: bool) -> Result<(Target, String)> {
    let raw = raw.strip_prefix("./").unwrap_or(raw);
    let code = Code::parse(raw).or_else(|| Code::of_file(raw));
    if let Some(code) = code {
        let mut paths = files.files.keys();
        let path = paths.find(|p| p.ends_with(".md") && Code::of_file(p).as_ref() == Some(&code));
        let path = path.ok_or_else(|| format!("there is no note {code}"))?;
        let text = files
            .text(path)
            .ok_or_else(|| format!("{path} was not read"))?;
        let (header, _) = Header::parse(text)?;
        if new && header.is_archived() {
            return Err(format!("{code} is archived, so no agent is shown it").into());
        }
        if new && files.files[path].uncommitted {
            if files
                .notes
                .as_ref()
                .is_some_and(|n| n.proposed.contains_key(path))
            {
                return Err(format!("{code} is changed here and waits for a person's yes, so others see another text. Say what is wrong with it in its pull request").into());
            }
            return Err(format!(
                "{code} has edits here that nobody else has. Save or undo them first"
            )
            .into());
        }
        let found = Target {
            about: header.id.to_string(),
            name: code.to_string(),
            words: words(text),
            note: true,
        };
        return Ok((found, path.clone()));
    }
    let mut all = named(files).into_iter();
    let (path, text) = match all.find(|(name, path, _)| name == raw || path == raw) {
        Some((_, path, text)) => (path, text),
        None => {
            let file = files.files.get(raw).ok_or_else(|| {
                format!(
                    "{raw} is no code of a note, no guide, no skill and no file of this repository"
                )
            })?;
            let text = file.text.as_deref();
            (
                raw.to_owned(),
                text.map_err(|why| format!("{raw}: {why}"))?.to_owned(),
            )
        }
    };
    let found = Target {
        about: path.clone(),
        name: raw.into(),
        words: words(&text),
        note: false,
    };
    Ok((found, path))
}

/// How the names of the marks of one agent end.
pub fn ending(session: &str) -> String {
    format!("{}.json", words(session))
}

/// The file of the mark that one agent made about something, in the notes folder. There is one for
/// each session and note, so whoever changes their mind replaces their own word.
fn file_of(about: &str, session: &str) -> String {
    format!("marks/{}-{}", words(about), ending(session))
}

/// What a save says beside that it saved one thing, such as that a note got two versions.
fn news(text: &str) -> &str {
    let one = text.starts_with("Saved ") && text.lines().count() <= 2;
    match one || text == "nothing to save\n" {
        true => "",
        false => text,
    }
}

/// Takes back the mark that this agent made. Returns what to say, and whether all went well.
pub fn withdraw(
    files: &Snapshot,
    raw: &str,
    why: Option<&str>,
    limit: Duration,
) -> Result<(String, bool)> {
    let config = files
        .config
        .as_ref()
        .ok_or("Undercar is not set up here. Run undercar init")?;
    let session = log::session().ok_or(
        "Undercar knows whose a mark is by the session of the client, and there is none here. So it can't tell which one is yours",
    )?;
    let (target, _) = target(files, raw, false)?;
    let mut reason = format!("Withdraw a mark on {}", target.name);
    if let Some(why) = why.map(str::trim).filter(|w| !w.is_empty()) {
        if let Some(what) = branch::private(why) {
            return Err(
                format!("nothing was withdrawn. The reason looks as if it holds {what}").into(),
            );
        }
        reason += &format!(": {why}");
    }
    let name = file_of(&target.about, &session);
    let at = files.root().join(&config.notes).join(&name);
    let notes = match config.branch.is_some() {
        true => Some(Notes::new(files.root(), config)?),
        false => None,
    };
    // A withdrawal that did not reach the server is repeated until it does.
    let mine = |n: &Notes| n.has(&name) || n.leaves(&name);
    if !notes.as_ref().map_or_else(|| at.exists(), mine) {
        return Err(format!(
            "this session has no mark on {} here. If you made it in another checkout, run undercar sync notes first. A mark of someone else can only be answered with right",
            target.name
        )
        .into());
    }
    let old = fs::read_to_string(&at).ok();
    let old = old.and_then(|t| serde_json::from_str::<Mark>(&t).ok());
    let said = old.map_or_else(String::new, |m| match m.files.is_empty() {
        true => format!(", which said {}", m.says.name()),
        false => format!(", which said {} at {}", m.says.name(), m.files.join(", ")),
    });
    let mut out = format!("withdrew your mark on {}{said}. ", target.name);
    let Some(notes) = notes else {
        fs::remove_file(at)?;
        out += &format!("{}/{name} leaves with your next commit\n", config.notes);
        return Ok((out, true));
    };
    let done = notes.withdraw(&name, &reason, limit).map_err(|e| {
        // The steps before it are those of every save.
        e.to_string()
            .replacen("nothing was saved", "nothing was withdrawn", 1)
    })?;
    if done.good && notes.send {
        out += "Whoever gets the newest notes no longer sees it. Its text stays in their history\n";
        out += news(&done.text);
    } else {
        out += &format!("Others may still see it:\n{}", done.text);
    }
    Ok((out, done.good))
}

/// Writes a mark down and shares it like a note. Returns what to say, and whether all went well.
pub fn mark(
    files: &Snapshot,
    raw: &str,
    says: Verdict,
    why: &str,
    file: Option<&str>,
    limit: Duration,
) -> Result<(String, bool)> {
    let config = files
        .config
        .as_ref()
        .ok_or("Undercar is not set up here. Run undercar init")?;
    let why = why.trim();
    if why.is_empty() {
        return Err("say why, in one sentence".into());
    }
    let (target, path) = target(files, raw, true)?;
    let session = log::session();
    let mut places = Vec::new();
    if says == Verdict::Useless && target.note {
        let shown = session.as_deref().and_then(|s| {
            let here = crate::snapshot::here(files.root()).ok()?;
            let rows = log::Log::open(s, here).ok()?.rows;
            let last =
                |r: &&Row| r.event == Event::Shown && r.target == path && !r.detail.is_empty();
            Some(rows.iter().rfind(last)?.detail.clone())
        });
        let place = file.map(str::to_owned).or(shown).ok_or(
            "say at which file it was useless, with --file PATH. Undercar did not show it here",
        )?;
        let place = match std::path::Path::new(&place).strip_prefix(fs::canonicalize(files.root())?)
        {
            Ok(inside) => inside.to_string_lossy().into_owned(),
            Err(_) => place.strip_prefix("./").unwrap_or(&place).to_owned(),
        };
        if !files.files.contains_key(&place) {
            return Err(format!("{place} is no file here").into());
        }
        places.push(place);
    }
    let known = session.is_some();
    let who = session.unwrap_or_else(|| uuid::Uuid::now_v7().to_string());
    let name = file_of(&target.about, &who);
    let at = files.root().join(&config.notes).join(&name);
    if let Ok(old) = fs::read_to_string(&at)
        && let Ok(old) = serde_json::from_str::<Mark>(&old)
        && old.says == says
        && old.words == target.words
    {
        places.extend(old.files);
        places.sort();
        places.dedup();
    }
    let mark = Mark {
        about: target.about,
        says,
        why: why.into(),
        time: format!("{:.0}", jiff::Timestamp::now()),
        words: target.words,
        files: places.clone(),
    };
    let text = serde_json::to_string_pretty(&mark)? + "\n";
    if let Some(what) = branch::private(why).or_else(|| branch::private(&text)) {
        return Err(format!("nothing was marked. The reason looks as if it holds {what}").into());
    }
    let folder = at.parent().ok_or("expected a folder")?;
    let notes = match config.branch.is_some() {
        true => Some(Notes::new(files.root(), config)?),
        false => None,
    };
    if notes.is_some() && !branch::mounted(files.root(), config) {
        return Err("there is no notes folder here yet. Run undercar sync".into());
    }
    fs::create_dir_all(folder)?;
    fs::write(&at, text)?;

    let effect = match says {
        Verdict::Wrong if target.note => {
            "Whoever is shown it now also gets your reason, until someone corrects the note or marks it as right. If you know what is right, correct it yourself"
        }
        Verdict::Useless if target.note => {
            "It comes after other notes at that file now. If a second agent says so too, only its title is left there. A rule always stays whole"
        }
        Verdict::Right => "That ends earlier doubts, and agents see the day of your check",
        _ => "undercar log lists it for whoever improves it",
    };
    let mut out = format!("marked {} as {}. {effect}\n", target.name, says.name());
    // Whoever runs what is printed must not run the name of a file.
    if known && others::plain(&target.name) && !target.name.contains(' ') {
        out += &format!(
            "A mistake? undercar mark {} {WITHDRAW} takes it back\n",
            target.name
        );
    }
    let Some(notes) = notes else {
        out += &format!("{}/{name} goes into your next commit\n", config.notes);
        return Ok((out, true));
    };
    let mut edits = notes.edits()?;
    // Notes that someone is still writing stay as they are.
    edits.retain(|e| e.path == name);
    for edit in &mut edits {
        edit.why = Some(format!("Mark {} as {}: {why}", target.name, says.name()));
    }
    let done = notes.save(&edits, limit)?;
    out += match done.good {
        true => news(&done.text),
        false => &done.text,
    };
    Ok((out, done.good))
}

/// The marks that still hold, for whoever improves the notes.
pub fn list(files: &Snapshot) -> Vec<String> {
    let mut now: BTreeMap<String, (String, String)> = BTreeMap::new();
    let wanted: BTreeSet<&str> = files.marks.iter().map(|m| m.about.as_str()).collect();
    for (path, file) in &files.files {
        let Ok(text) = &file.text else { continue };
        if Code::of_file(path).is_some()
            && let Ok((h, _)) = Header::parse(text)
            && !h.is_archived()
        {
            let id = h.id.to_string();
            if wanted.contains(id.as_str()) {
                now.insert(id, (h.code, words(text)));
            }
        } else if wanted.contains(path.as_str()) {
            now.insert(path.clone(), (path.clone(), words(text)));
        }
    }
    for (name, path, text) in named(files) {
        now.insert(path, (name, words(&text)));
    }
    let mut out: Vec<String> = Vec::new();
    for mark in files.marks.iter().rev() {
        let Some((name, words)) = now.get(&mark.about) else {
            continue;
        };
        if *words != mark.words {
            continue;
        }
        let at = match mark.files.is_empty() {
            true => String::new(),
            false => format!(" at {}", mark.files.join(", ")),
        };
        let why = short(&mark.why.replace(char::is_control, " "), LEAD);
        out.push(format!(
            "{name}: {}{at} on {}, \"{why}\"",
            mark.says.name(),
            mark.day()
        ));
    }
    out
}

/// Says that a note was shortened, because nothing may go missing in silence.
pub fn shortened(times: usize) -> String {
    format!(
        ", short because {} had no use for it here",
        count(times, "agent")
    )
}
