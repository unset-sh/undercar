//! How a person wants agents to work: what they may do alone, when work is finished and what the
//! computer can take. It is one private file on the computer, so nothing here goes into the log.
//! An agent sees only the part for its moment. This is guidance: it stops nobody, and it says
//! that it gives no permission.
use crate::{Result, computer::untold, environment::password, guides::runs, personal, snapshot};
use serde_json::{Map, Value};
use std::{fmt::Write as _, path::Path, time::Duration};

const FILE: &str = "work.yaml";
const TEMPLATE: &str = include_str!("templates/work.txt");
/// The lists, each with the words that an agent sees before a line of it. What limits comes
/// first, so that a text that is too long loses what allows.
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
        Ok(work)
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
        let own = |(name, _): &&(String, Part)| {
            let name = name.trim().trim_matches('/');
            project.is_some_and(|p| p.eq_ignore_ascii_case(name))
        };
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
        let (mut out, mut length, mut more) = (String::new(), 0, 0);
        for (head, part) in &here {
            let mut begun = here.len() == 1;
            for (list, words) in lists {
                for (_, line) in part.lines.iter().filter(|l| l.0 == *list) {
                    // Nothing may follow a gap, or it would look complete.
                    if more > 0 || length >= long {
                        more += 1;
                        continue;
                    }
                    if !std::mem::replace(&mut begun, true) {
                        let _ = writeln!(out, "{head}");
                    }
                    let _ = writeln!(out, "- {words}: {line}");
                    length += line.chars().count();
                }
            }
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
        let (mut out, more) = self.text(project, lists, LONG);
        if more > 0 {
            let _ = writeln!(
                out,
                "- {more} more, read them before you go on: undercar work"
            );
        }
        if !self.faults.is_empty() {
            let _ = writeln!(
                out,
                "- Some of the file is not readable, so a limit can be missing here. undercar work says what. Tell the person"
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
    let others = others.filter(|p| !project.is_some_and(|here| here.eq_ignore_ascii_case(p)));
    let others: Vec<_> = others.map(named).collect();
    if !others.is_empty() {
        let here = project.unwrap_or("a folder without an address");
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
    Ok(format!(
        "{}\nOnly you can read it. Its first lines say what goes in. An agent can fill it in with you.\n",
        path.display()
    ))
}

/// What an agent hears at its first task, and again after its history was shortened: what it may
/// do alone, and the numbers, because it decides about helpers before the computer is busy.
pub(crate) fn begin(session: &str, root: &Path, again: bool) -> Option<String> {
    let work = match read() {
        Ok(work) => work?,
        // Its limits still hold, and nobody else would say that they are missing.
        Err(e) => {
            untold("work-", (session, "", "broken"), AGAIN)?;
            return Some(format!(
                "The person wrote down how agents may work, but Undercar {e}. Tell them, and ask before anything that can't be undone.\n"
            ));
        }
    };
    let project = snapshot::origin(root);
    let mut out = work
        .say(project.as_deref(), &[NEVER, ASK, MAY])
        .unwrap_or_default();
    if let Some(numbers) = work.numbers(project.as_deref()) {
        let _ = writeln!(out, "- {numbers}");
    }
    if out.is_empty() || !again && untold("work-", (session, "", "begin"), AGAIN).is_none() {
        return None;
    }
    Some(format!(
        "How the person you work for wants agents to work:\n{out}{LIMITS}\n"
    ))
}

/// What an agent hears once when it commits, pushes or opens a pull request: when work is
/// finished.
pub(crate) fn end(who: (&str, &str), root: &Path, command: &str) -> Option<String> {
    if !ENDS.iter().any(|end| runs(command, end)) {
        return None;
    }
    let work = read().ok()??;
    let out = work.say(snapshot::origin(root).as_deref(), &[FINISHED])?;
    untold("work-", (who, "end"), AGAIN)?;
    Some(format!(
        "Before you tell the person that it is done, from their private file:\n{out}"
    ))
}

/// What the person wants when the computer is overloaded, below the warning about that.
pub(crate) fn busy(root: &Path) -> Option<String> {
    let work = read().ok()??;
    let project = snapshot::origin(root);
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
    }
}
