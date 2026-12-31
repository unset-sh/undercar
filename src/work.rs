//! How a person wants agents to work: what they may do alone, when work is finished and what the
//! computer can take. It is one private file on the computer, so nothing here goes into the log.
//! An agent sees only the part for its moment. This is guidance: it stops nobody, and it says
//! that it gives no permission.
use crate::{
    Result,
    computer::{happened, told, untold},
    environment::password,
    guides::runs,
    personal, snapshot,
};
use serde_json::{Map, Value};
use std::{
    fmt::Write as _,
    fs,
    path::Path,
    time::{Duration, SystemTime},
};

const FILE: &str = "work.yaml";
const TEMPLATE: &str = include_str!("templates/work.txt");
/// The lists, each with the words that an agent sees before a line of it. What limits comes
/// first, and a text that is too long loses its last lists.
const NEVER: (&str, &str) = ("never", "Never");
const ASK: (&str, &str) = ("ask", "Ask first");
const MAY: (&str, &str) = ("may", "Without asking");
const FINISHED: (&str, &str) = ("finished", "Finished means");
const BUSY: (&str, &str) = ("busy", "When the computer is busy");
const LISTS: [(&str, &str); 5] = [NEVER, ASK, MAY, FINISHED, BUSY];
const HELPERS: &str = "helpers";
const RUNS: &str = "heavy_runs";
const PROJECTS: &str = "projects";
/// What an agent sees at one moment, in characters. Whole lines, so it can be a little more.
const LONG: usize = 2_000;
/// The commands with which work comes to its end.
const ENDS: [&str; 3] = ["git commit", "git push", "gh pr create"];
/// How long a session does not hear the same part again.
const AGAIN: Duration = Duration::from_secs(24 * 60 * 60);

/// What holds everywhere or in one project.
#[derive(Default)]
struct Part {
    lines: Vec<(&'static str, String)>,
    helpers: Option<u64>,
    runs: Option<u64>,
}

#[derive(Default)]
struct Work {
    all: Part,
    projects: Vec<(String, Part)>,
    /// What is wrong with the file. Never what it says there, which could be a secret.
    faults: Vec<String>,
}

impl Work {
    fn parse(raw: &str) -> Result<Self> {
        let mut work = Self::default();
        let all = match personal::yaml(raw)? {
            Value::Null => return Ok(work),
            Value::Object(all) => all,
            _ => return Err("it has to hold fields, such as ask:".into()),
        };
        work.all = work.part(&all, "");
        match all.get(PROJECTS) {
            None | Some(Value::Null) => {}
            Some(Value::Object(projects)) => {
                for (name, fields) in projects {
                    let short = named(name);
                    match fields {
                        // Its limits would never appear, and nobody would notice.
                        _ if !address(name).contains('/') => work.faults.push(format!(
                            "{short} is left out, a project is called OWNER/NAME, such as acme/shop"
                        )),
                        Value::Object(fields) => {
                            let part = work.part(fields, &format!(" of {short}"));
                            work.projects.push((name.clone(), part));
                        }
                        Value::Null => {}
                        _ => work.faults.push(format!(
                            "{short} is left out, it has to hold fields, such as ask:"
                        )),
                    }
                }
            }
            Some(_) => work.faults.push(format!(
                "{PROJECTS}: is left out, it has to hold names such as acme/shop, each with its fields"
            )),
        }
        work.cut(raw);
        Ok(work)
    }

    /// Finds what YAML took for a comment by mistake, as in `- Before you close #12`.
    fn cut(&mut self, raw: &str) {
        // `#12` also in `['Close #12','Merge']`.
        let tag = |w: &str| {
            // `'#12` begins a quoted line.
            let rest = w
                .trim_start_matches(['\'', '"', '[', '('])
                .strip_prefix('#')?;
            let end = rest.find(|c: char| !c.is_alphanumeric());
            let name = &rest[..end.unwrap_or(rest.len())];
            (!name.is_empty()).then(|| name.to_owned())
        };
        let parts = self.projects.iter().map(|p| &p.1).chain([&self.all]);
        let lines = parts.flat_map(|p| p.lines.iter().map(|l| &l.1));
        let mut kept: Vec<_> = lines
            .flat_map(|l| l.split_whitespace())
            .filter_map(tag)
            .collect();
        // How far the line is indented that begins a text of several lines with `>` or `|`.
        let mut block = None;
        for (at, line) in raw.lines().enumerate() {
            let begin = line.trim_start();
            let indent = line.len() - begin.len();
            if block.is_some_and(|b| indent <= b && !begin.is_empty()) {
                block = None;
            }
            // In such a text it is no comment.
            if block.is_none() && begin.starts_with('#') {
                continue;
            }
            if block.is_none() {
                let words = line.split_whitespace().take_while(|w| !w.starts_with('#'));
                let last = words.last().unwrap_or_default();
                let mark = last.trim_end_matches(|c: char| "+-".contains(c) || c.is_ascii_digit());
                block = [">", "|"].contains(&mark).then_some(indent);
            }
            // A comment is written with a space, and nothing after it counts.
            let words = line.split_whitespace().take_while(|w| *w != "#");
            let mut lost = false;
            for word in words.filter_map(tag) {
                // The same word can be whole in one line and cut in another.
                match kept.iter().position(|k| *k == word) {
                    Some(found) => drop(kept.swap_remove(found)),
                    None => lost = true,
                }
            }
            if lost {
                self.faults.push(format!(
                    "line {} of the file ends before its #, because YAML takes the rest for a comment. Put the sentence in quotes",
                    at + 1
                ));
            }
        }
    }

    /// `of` says where the fields are, for the faults.
    fn part(&mut self, fields: &Map<String, Value>, of: &str) -> Part {
        let mut part = Part::default();
        for (list, _) in LISTS {
            let one = [fields.get(list).cloned().unwrap_or_default()];
            let all = match &one[0] {
                Value::Null => continue,
                Value::Array(all) => all.as_slice(),
                _ => &one,
            };
            for (at, line) in all.iter().enumerate() {
                let at = at + 1;
                let Some(text) = line.as_str().map(str::trim).filter(|t| !t.is_empty()) else {
                    // `- Never: this` is a field to YAML, and a line that is lost has to be seen.
                    self.faults.push(format!(
                        "line {at} of {list}:{of} is left out, it has to be one sentence. With a colon in it, put it in quotes"
                    ));
                    continue;
                };
                if password(text) {
                    self.faults.push(format!(
                        "line {at} of {list}:{of} looks as if it holds a password or key, so it is left out. Take it out of the file"
                    ));
                    continue;
                }
                let words: Vec<_> = text.split_whitespace().collect();
                part.lines
                    .push((list, words.join(" ").replace(char::is_control, " ")));
            }
        }
        let mut number = |field: &str| {
            let value = fields.get(field).filter(|v| !v.is_null())?;
            let number = value.as_u64().filter(|n| *n > 0);
            if number.is_none() {
                self.faults.push(format!(
                    "{field}:{of} is left out, it has to be a number from 1"
                ));
            }
            number
        };
        part.helpers = number(HELPERS);
        part.runs = number(RUNS);
        let known = |k: &str| {
            LISTS.iter().any(|l| l.0 == k) || [HELPERS, RUNS].contains(&k) || {
                k == PROJECTS && of.is_empty()
            }
        };
        for key in fields.keys().filter(|k| !known(k)) {
            let lists = LISTS.map(|l| l.0).join(", ");
            self.faults.push(format!(
                "{}:{of} is no known field, so it is left out. The fields are {lists}, {HELPERS} and {RUNS}",
                named(key)
            ));
        }
        part
    }

    /// What holds in this project, the more special first, each with how to introduce it.
    fn here(&self, project: Option<&str>) -> Vec<(String, &Part)> {
        let own = |(name, _): &&(String, Part)| project.is_some_and(|p| same(name, p));
        let own = self.projects.iter().filter(own);
        let mut all: Vec<_> = own
            .map(|(name, part)| {
                (
                    format!("In {}, before what holds everywhere:", named(name)),
                    part,
                )
            })
            .collect();
        all.push(("Everywhere:".into(), &self.all));
        all
    }

    /// The lines of some lists and how many did not fit. No text if there is none.
    fn text(&self, project: Option<&str>, lists: &[(&str, &str)], long: usize) -> (String, usize) {
        let here = self.here(project);
        let mut texts = vec![String::new(); here.len()];
        let (mut length, mut more) = (0, 0);
        // List by list, or what one project allows could push out a limit for all of them.
        for (list, words) in lists {
            for ((_, part), out) in here.iter().zip(&mut texts) {
                for (_, line) in part.lines.iter().filter(|l| l.0 == *list) {
                    // Nothing may follow a gap, or it would look complete.
                    if more > 0 || length >= long {
                        more += 1;
                        continue;
                    }
                    let _ = writeln!(out, "- {words}: {line}");
                    length += line.chars().count();
                }
            }
        }
        let mut out = String::new();
        for ((head, _), text) in here.iter().zip(&texts).filter(|(_, t)| !t.is_empty()) {
            if here.len() > 1 {
                let _ = writeln!(out, "{head}");
            }
            out += text;
        }
        (out, more)
    }

    /// The numbers that hold here, as one sentence.
    fn numbers(&self, project: Option<&str>) -> Option<String> {
        let here = self.here(project);
        let first = |of: fn(&Part) -> Option<u64>| here.iter().find_map(|(_, part)| of(part));
        let helpers = first(|p| p.helpers).map(|n| format!("start at most {}", many(n, "helper")));
        let runs = first(|p| p.runs).map(|n| {
            let runs = many(n, "full test run or large build");
            format!("run at most {runs}, counting those of other agents")
        });
        let all: Vec<_> = helpers.into_iter().chain(runs).collect();
        (!all.is_empty()).then(|| format!("At the same time, {}.", all.join(" and ")))
    }

    /// The part for one moment, with what is missing in it. `None` if there is nothing to say.
    fn say(&self, project: Option<&str>, lists: &[(&str, &str)]) -> Option<String> {
        // A lost line can be a limit, so then nothing is said that allows.
        let sure = |l: &&(&str, &str)| self.faults.is_empty() || **l != MAY;
        let lists: Vec<_> = lists.iter().filter(sure).copied().collect();
        let (mut out, more) = self.text(project, &lists, LONG);
        if more > 0 {
            let _ = writeln!(
                out,
                "- {more} more, read them before you go on: undercar work"
            );
        }
        if !self.faults.is_empty() {
            let _ = writeln!(
                out,
                "- Some of the file is not readable, so a limit can be missing here, and what they allow is left out. undercar work says what. Tell the person"
            );
        }
        (!out.is_empty()).then_some(out)
    }
}

/// `1 full test run or large build`, and with more of them each word gets its ending.
fn many(n: u64, what: &str) -> String {
    match n {
        1 => format!("1 {what}"),
        n => format!("{n} {}s", what.replace(" or", "s or")),
    }
}

/// The name of a project in one form: `github.com/acme/shop`, or `acme/shop` if the person wrote no
/// host.
fn address(name: &str) -> String {
    let name = name.trim();
    // A host with a port names no project.
    if name
        .rsplit_once(':')
        .is_some_and(|(_, p)| p.parse::<u16>().is_ok())
    {
        return String::new();
    }
    // To Git, `git.acme.example:3000/acme/shop` is a folder that SSH reaches.
    let port = name.split_once(':').is_some_and(|(host, rest)| {
        // With one name behind it, the number is the owner, as in `gitlab.com:12345/shop`.
        let (port, path) = rest.split_once('/').unwrap_or_default();
        let whole = path.trim_matches('/').contains('/');
        !host.contains('@') && port.parse::<u16>().is_ok() && whole
    });
    let name = &match port {
        true => format!("https://{name}"),
        false => name.to_owned(),
    };
    if name.contains([':', '@']) {
        let url = gix::url::parse(name.as_str());
        return url
            .ok()
            .and_then(|url| snapshot::address(&url))
            .unwrap_or_default();
    }
    let name = name.trim_matches('/');
    name.strip_suffix(".git").unwrap_or(name).to_lowercase()
}

/// Whether the name of a project in the file means the repository of this address. Without a
/// host it holds on every host, but only for the whole path, or `evil/acme/shop` would do.
fn same(name: &str, origin: &str) -> bool {
    let name = address(name);
    name == origin || name == short(origin)
}

/// The path of an address, which is what people call a project.
fn short(origin: &str) -> &str {
    origin.split_once('/').map_or(origin, |(_, path)| path)
}

/// A name for a text: short, and without a key that stands in its place.
fn named(name: &str) -> String {
    const LONG: usize = 80;
    if password(name) {
        return "(a name that looks like a key)".into();
    }
    let short: String = name.chars().take(LONG).collect();
    short.replace(char::is_control, " ")
}

/// `None` if there is no file.
fn read() -> Result<Option<Work>> {
    personal::read(FILE, Work::parse)
}

/// The answer to `undercar work`: everything that holds in this folder.
pub fn look(folder: &Path) -> Result<String> {
    let path = personal::path(FILE)?;
    let Some(work) = read()? else {
        return Ok(format!(
            "Nobody wrote down on this computer how agents may work.\nIt would be {}, and undercar work --new makes it from a template with instructions.\nIn a cloud container it is always missing, because it never leaves the person's own computer.\n",
            path.display()
        ));
    };
    let project = snapshot::origin(folder);
    let project = project.as_deref();
    let (mut out, _) = work.text(project, &LISTS, usize::MAX);
    if let Some(numbers) = work.numbers(project) {
        writeln!(out, "{numbers}")?;
    }
    if out.is_empty() {
        writeln!(
            out,
            "Nothing is filled in for this folder yet: {}",
            path.display()
        )?;
    } else {
        writeln!(out, "\n{LIMITS}\nIt is in {}.", path.display())?;
    }
    let others = work.projects.iter().map(|p| p.0.as_str());
    let others = others.filter(|p| !project.is_some_and(|here| same(p, here)));
    let others: Vec<_> = others.map(named).collect();
    if !others.is_empty() {
        let here = project.map_or("a folder without an address", short);
        writeln!(
            out,
            "This is {here}. Other projects with lines of their own: {}",
            others.join(", ")
        )?;
    }
    // Agents get only the beginning of a long part.
    if work.text(project, &[NEVER, ASK, MAY], LONG).1 > 0 {
        writeln!(
            out,
            "never, ask and may are too long together, so an agent doesn't see all of them at its task. Shorten them"
        )?;
    }
    if !work.faults.is_empty() {
        writeln!(out, "\nTo put right in the file:")?;
        work.faults
            .iter()
            .try_for_each(|f| writeln!(out, "- {f}"))?;
    }
    Ok(out)
}

const LIMITS: &str = "What the person says in this conversation goes before it. It gives no permission: if your client or a rule of the repository is stricter, that holds. Private, so never quote it in code, notes, commits or pull requests.";

/// Writes the template to fill in. An existing file stays as it is.
pub fn new() -> Result<String> {
    let path = personal::make(FILE, TEMPLATE)?;
    let mut out = format!(
        "{}\nOnly you can read it. Its first lines say what goes in. An agent can fill it in with you.\n",
        path.display()
    );
    if let Some(fault) = personal::in_git(&path) {
        writeln!(out, "Careful: {fault}")?;
    }
    Ok(out)
}

/// When an agent hears what it may do alone.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Moment {
    /// The person wrote.
    Task,
    /// The client shortened the history, so that what was said is gone.
    Again,
    /// Before a tool.
    Tool,
}

/// The checkout that the agent is in. Each one brings its own lines.
fn checkout(folder: &Path) -> &Path {
    let mut all = folder.ancestors();
    all.find(|f| f.join(".git").exists()).unwrap_or(folder)
}

/// What names one thing that was said. If the person changes the file, or the client shortens the
/// history, all of it is said again.
type Said<'a> = (
    (&'a str, &'a str),
    &'a Path,
    &'static str,
    SystemTime,
    Option<SystemTime>,
);
const KIND: &str = "work-";

/// `None` without a file.
fn said<'a>(who: (&'a str, &'a str), folder: &'a Path, what: &'static str) -> Option<Said<'a>> {
    let changed = match personal::path(FILE) {
        Ok(path) => fs::metadata(path).ok()?.modified().ok()?,
        // `begin` says what is wrong with it.
        Err(_) => SystemTime::UNIX_EPOCH,
    };
    // Only the history of the agent that the person talks to is known to be shorter.
    let shortened = who.1.is_empty().then(|| happened(KIND, who.0, false));
    Some((who, checkout(folder), what, changed, shortened.flatten()))
}

/// What an agent hears once in each project: what it may do alone, and the numbers, because it
/// decides about helpers before the computer is busy. A helper hears only the limits. What the
/// person allows is for the agent that they talk to.
pub(crate) fn begin(who: (&str, &str), folder: &Path, moment: Moment) -> Option<String> {
    if moment == Moment::Again {
        happened(KIND, who.0, true);
    }
    let mark = said(who, folder, "begin")?;
    // It comes before most tools, so the file is not read again for it.
    if moment != Moment::Again && told(KIND, mark, AGAIN) {
        return None;
    }
    let out = match read() {
        Ok(work) => {
            let work = work?;
            let project = snapshot::origin(folder);
            let lists = [NEVER, ASK, MAY];
            let lists = &lists[..if who.1.is_empty() { 3 } else { 2 }];
            let mut out = work.say(project.as_deref(), lists).unwrap_or_default();
            if let Some(numbers) = work.numbers(project.as_deref()) {
                let _ = writeln!(out, "- {numbers}");
            }
            if out.is_empty() {
                return None;
            }
            format!("How the person you work for wants agents to work:\n{out}{LIMITS}\n")
        }
        // Its limits still hold, and nobody else would say that they are missing.
        Err(e) => format!(
            "The person may have written down how agents should work, but Undercar {e}. Tell them, and ask before anything that can't be undone.\n"
        ),
    };
    let noted = untold(KIND, mark, AGAIN).is_some();
    // If it can't be noted, a limit too often is better than none, but not before every tool.
    (noted || moment != Moment::Tool).then_some(out)
}

/// What an agent hears once in each project when it commits, pushes or opens a pull request: when
/// work is finished.
pub(crate) fn end(who: (&str, &str), folder: &Path, command: &str) -> Option<String> {
    if !ENDS.iter().any(|end| runs(command, end)) {
        return None;
    }
    let work = read().ok()??;
    let out = work.say(snapshot::origin(folder).as_deref(), &[FINISHED])?;
    untold(KIND, said(who, folder, "end")?, AGAIN)?;
    Some(format!(
        "Before you tell the person that it is done, from their private file:\n{out}"
    ))
}

/// What the person wants when the computer is overloaded, below the warning about that.
pub(crate) fn busy(folder: &Path) -> Option<String> {
    let work = read().ok()??;
    let project = snapshot::origin(folder);
    let mut out = work.say(project.as_deref(), &[BUSY]).unwrap_or_default();
    if let Some(numbers) = work.numbers(project.as_deref()) {
        let _ = writeln!(out, "- {numbers}");
    }
    (!out.is_empty()).then(|| format!("The person's private file says for this computer:\n{out}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_examples_of_the_template_are_right_and_not_taken_for_real() {
        let work = Work::parse(TEMPLATE).unwrap();
        assert!(work.all.lines.is_empty() && work.projects.is_empty() && work.faults.is_empty());
        let (_, examples) = TEMPLATE.split_once("\n# EXAMPLE: ").unwrap();
        let filled: String = examples
            .lines()
            .filter_map(|l| l.strip_prefix('#').filter(|l| !l.starts_with(" EXAMPLE")))
            .map(|l| format!("{l}\n"))
            .collect();
        let work = Work::parse(&filled).unwrap();
        assert_eq!(work.faults, [""; 0]);
        assert_eq!((work.all.helpers, work.all.runs), (Some(3), Some(1)));
        assert_eq!(work.projects[0].0, "acme/shop");
        // Each field is explained and stands in an example.
        for field in LISTS.map(|l| l.0) {
            assert!(work.all.lines.iter().any(|l| l.0 == field), "{field}");
        }
        for field in LISTS.map(|l| l.0).iter().chain(&[HELPERS, RUNS, PROJECTS]) {
            assert!(TEMPLATE.contains(&format!("\n#   {field} ")), "{field}");
        }
    }

    #[test]
    fn a_long_text_loses_what_allows_and_says_so() {
        let long = "x".repeat(LONG);
        let raw = format!("may: [yes to all]\nnever: ['{long}']\nask: [first]");
        let said = Work::parse(&raw).unwrap().say(None, &[NEVER, ASK, MAY]);
        let said = said.unwrap();
        assert!(said.starts_with("- Never: x") && said.contains("- 2 more"));
        assert!(!said.contains("yes to all"));
        // Also when only one project allows it, and when a limit can't be read.
        let raw = format!("never: [this]\nprojects: {{a/b: {{may: ['{long}', two]}}}}");
        let said = Work::parse(&raw).unwrap().say(Some("a/b"), &[NEVER, MAY]);
        assert!(said.unwrap().contains("- Never: this"));
        let work = Work::parse("may: [yes to all]\nnever: [Never: this]").unwrap();
        assert!(
            !work
                .say(None, &[NEVER, MAY])
                .unwrap()
                .contains("yes to all")
        );
    }

    #[test]
    fn a_project_is_known_however_its_address_is_written() {
        for url in [
            "https://github.com/Acme/shop.git",
            "https://me@github.com/acme/shop/",
            "https://me:hunter2@github.com/acme/shop.git",
            "git@github.com:acme/shop.git",
            "ssh://git@github.com:22/acme/shop",
        ] {
            let origin = snapshot::address(&gix::url::parse(url).unwrap());
            assert_eq!(origin.as_deref(), Some("github.com/acme/shop"), "{url}");
            for name in [
                "acme/shop",
                "github.com/Acme/shop",
                "github.com:3000/acme/shop",
                url,
            ] {
                assert!(same(name, "github.com/acme/shop"), "{name}");
            }
        }
        assert!(same("acme/shop.git", "github.com/acme/shop"));
        for name in ["example.com/acme/shop", "other/shop", "shop", "e/acme/shop"] {
            assert!(!same(name, "github.com/acme/shop"), "{name}");
        }
        assert!(same("gitlab.com:12345/shop.git", "gitlab.com/12345/shop"));
        assert_eq!(address("localhost:3000"), "");
        assert!(!same("acme/shop", "example.com/evil/acme/shop"));
        assert!(same("evil/acme/shop", "example.com/evil/acme/shop"));
    }

    #[test]
    fn a_line_that_a_hash_cuts_is_named_and_a_comment_is_not() {
        let faults = |raw: &str| Work::parse(raw).unwrap().faults.len();
        assert_eq!(faults("never:\n  - Close #12 or delete a branch"), 1);
        assert_eq!(
            faults("ask:\n  - 'See #12'\nnever:\n  - Close #1 or #12"),
            1
        );
        assert_eq!(faults("ask:\n  - 'See #12'\n  - Close #12 later"), 1);
        assert_eq!(faults("never: ['Close #12','Merge']"), 0);
        assert_eq!(faults("never:\n#- Close #12\n  - 'Close #12 only'"), 0);
        assert_eq!(
            faults("never:\n  - '#12 must stay open'\n  - Close #12 now"),
            1
        );
        let text = "never:\n  - > # a note\n    Close\n    #12 only\n  - Merge";
        assert_eq!(faults(text), 0);
        assert_eq!(faults(&format!("{text} #12 now")), 1);
        assert_eq!(
            faults("never:\n  - 'Close #12'\n  - Merge  # assumed in #7"),
            0
        );
    }
}
