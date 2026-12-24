//! What a person wants in each new repository on GitHub, from one file on their computer. The
//! settings in it have GitHub's own names, so they are passed on as they are and nothing here has
//! to follow GitHub. This prints commands for an agent to show and then run. It never runs one.
use crate::{Result, personal};
use serde_json::{Map, Value};
use std::fmt::Write as _;

const FILE: &str = "github.yaml";
const TEMPLATE: &str = include_str!("templates/github.txt");
const SECTIONS: [&str; 9] = [
    "visibility",
    "starts_with",
    "repository",
    "actions",
    "turn_on",
    "labels",
    "rulesets",
    "agents",
    "ask",
];
/// What a repository can have that GitHub turns on by an address of its own, without a body.
const SWITCHES: [&str; 3] = [
    "vulnerability-alerts",
    "automated-security-fixes",
    "private-vulnerability-reporting",
];
/// Settings that publish, hide or rename a repository. Someone may use the commands on one that
/// exists already, so these never come from a file.
const NEVER: [&str; 5] = [
    "private",
    "visibility",
    "archived",
    "name",
    "default_branch",
];

#[derive(Default)]
struct Wishes {
    visibility: Option<String>,
    starts_with: Vec<String>,
    repository: Map<String, Value>,
    actions: Map<String, Value>,
    turn_on: Vec<String>,
    labels: Vec<Value>,
    rulesets: Vec<Value>,
    agents: Vec<String>,
    ask: Vec<String>,
    /// What was left out, and why.
    faults: Vec<String>,
}

impl Wishes {
    fn parse(raw: &str) -> Result<Self> {
        let all = match personal::yaml(raw)? {
            Value::Object(all) => all,
            Value::Null => Map::new(),
            _ => return Err("it has to hold sections, such as repository:".into()),
        };
        let mut wishes = Self::default();
        for key in all.keys().filter(|k| !SECTIONS.contains(&k.as_str())) {
            wishes.faults.push(format!(
                "{key:?} is no known section. They are {}",
                SECTIONS.join(", ")
            ));
        }
        let get = |section: &str| all.get(section).unwrap_or(&Value::Null);
        match get("visibility") {
            Value::Null => {}
            Value::String(v) if ["private", "public", "internal"].contains(&v.as_str()) => {
                wishes.visibility = Some(v.clone());
            }
            _ => wishes
                .faults
                .push("visibility: has to be private, public or internal".into()),
        }
        wishes.starts_with = wishes.texts("starts_with", get("starts_with"));
        wishes.agents = wishes.texts("agents", get("agents"));
        wishes.ask = wishes.texts("ask", get("ask"));
        wishes.repository = wishes.settings("repository", get("repository"));
        for key in NEVER {
            if wishes.repository.remove(key).is_some() {
                wishes.faults.push(format!(
                    "{key} under repository: could publish, hide or rename a repository that exists already. For a new one there is visibility: at the top"
                ));
            }
        }
        wishes.actions = wishes.settings("actions", get("actions"));
        wishes.turn_on = wishes.texts("turn_on", get("turn_on"));
        let (known, unknown): (Vec<_>, Vec<_>) = wishes
            .turn_on
            .drain(..)
            .partition(|s| SWITCHES.contains(&s.as_str()));
        wishes.turn_on = known;
        for one in unknown {
            wishes.faults.push(format!(
                "{one:?} under turn_on: is not known. There are {}",
                SWITCHES.join(", ")
            ));
        }
        wishes.labels = wishes.named("labels", get("labels"));
        wishes.rulesets = wishes.named("rulesets", get("rulesets"));
        Ok(wishes)
    }

    /// A list of texts. A single text is a list of one.
    fn texts(&mut self, section: &str, value: &Value) -> Vec<String> {
        let all = match value {
            Value::Null => return Vec::new(),
            Value::Array(all) => all.as_slice(),
            one => std::slice::from_ref(one),
        };
        let mut texts = Vec::new();
        for one in all {
            match one {
                Value::String(text) => texts.push(text.trim().replace('\n', "\n  ")),
                // `- License: MIT` without quotes is no text in YAML, but means the same.
                Value::Object(pair) if pair.len() == 1 && pair.values().all(Value::is_string) => {
                    let one = pair.iter().next();
                    texts.extend(one.map(|(k, v)| format!("{k}: {}", v.as_str().unwrap_or(""))));
                }
                _ => self.faults.push(format!(
                    "{section}: takes a list of texts. Put one in quotes if it holds a colon"
                )),
            }
        }
        texts
    }

    /// Settings by name. A name goes into a command, so it can only be a plain word.
    fn settings(&mut self, section: &str, value: &Value) -> Map<String, Value> {
        let all = match value {
            Value::Null => return Map::new(),
            Value::Object(all) => all.clone(),
            _ => {
                let fault = format!("{section}: has to hold settings, each with its value");
                self.faults.push(fault);
                return Map::new();
            }
        };
        let plain = |name: &str| {
            let word = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
            name.starts_with(|c: char| c.is_ascii_lowercase()) && name.chars().all(word)
        };
        let (good, bad): (Map<_, _>, Map<_, _>) =
            all.into_iter().partition(|(k, v)| plain(k) && !v.is_null());
        for key in bad.keys() {
            self.faults.push(format!(
                "{key:?} under {section}: is no setting with a value"
            ));
        }
        good
    }

    fn named(&mut self, section: &str, value: &Value) -> Vec<Value> {
        let all = match value {
            Value::Null => return Vec::new(),
            Value::Array(all) => all.clone(),
            _ => {
                self.faults.push(format!("{section}: has to be a list"));
                return Vec::new();
            }
        };
        let (good, bad): (Vec<_>, Vec<_>) = all.into_iter().partition(|v| v["name"].is_string());
        if !bad.is_empty() {
            let fault = format!("{} under {section}: without a name:", bad.len());
            self.faults.push(fault);
        }
        good
    }
}

/// A command that sends this to GitHub. In a heredoc with quotes, a shell reads nothing in it, and
/// no line of JSON can end it early.
fn send(method: &str, address: &str, body: &Value) -> Result<String> {
    let body = serde_json::to_string_pretty(body)?;
    Ok(format!(
        "gh api --method {method} {address} --input - <<'JSON'\n{body}\nJSON\n"
    ))
}

fn name(repository: &str) -> Result<&str> {
    let part = |p: &str| {
        let fits = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
        !p.is_empty() && !p.starts_with(['-', '.']) && p.chars().all(fits)
    };
    match repository.split_once('/') {
        Some((owner, name)) if part(owner) && part(name) => Ok(repository),
        _ => Err("expected the new repository as OWNER/NAME".into()),
    }
}

/// The answer to `undercar github`.
pub fn plan(repository: Option<&str>) -> Result<String> {
    let to = repository.map_or(Ok("OWNER/NAME"), name)?;
    let path = personal::path(FILE)?;
    let Some(wishes) = personal::read(FILE, Wishes::parse)? else {
        return Ok(format!(
            "Nobody has written down on this computer how a new repository should be.\nThe file would be {}, and undercar github --new makes it from a template with instructions.\nA cloud container doesn't have the person's file. Ask them for it, and save it there.\n",
            path.display()
        ));
    };
    print(&wishes, to, &path.display().to_string())
}

fn print(wishes: &Wishes, to: &str, path: &str) -> Result<String> {
    let mut out = format!(
        "How the person wants a new repository, from {path}. Nothing has been changed.\nTell them in plain words what you will do, and run the commands only after their yes. What they say now goes before the file.\n"
    );
    if !wishes.ask.is_empty() {
        writeln!(out, "\n## Ask first\n")?;
        wishes.ask.iter().try_for_each(|a| writeln!(out, "- {a}"))?;
    }
    writeln!(out, "\n## Create it, if it isn't there yet\n")?;
    if wishes.visibility.is_none() {
        writeln!(
            out,
            "The file doesn't say who may see it. It begins private, because what was public once can't be taken back.\n"
        )?;
    }
    let visibility = wishes.visibility.as_deref().unwrap_or("private");
    writeln!(out, "gh repo create {to} --{visibility}")?;
    if !wishes.starts_with.is_empty() {
        writeln!(out, "\n## Put in the first commit, and push it\n")?;
        let mut all = wishes.starts_with.iter();
        all.try_for_each(|s| writeln!(out, "- {s}"))?;
    }
    if !wishes.agents.is_empty() {
        writeln!(
            out,
            "\n## Write down for agents, in AGENTS.md or where the repository keeps its guides\n"
        )?;
        wishes
            .agents
            .iter()
            .try_for_each(|a| writeln!(out, "- {a}"))?;
    }
    let at = format!("repos/{to}");
    let mut check = Vec::new();
    if !(wishes.repository.is_empty() && wishes.actions.is_empty() && wishes.turn_on.is_empty()) {
        writeln!(out, "\n## Settings\n")?;
        let mut all = |method, address: String, body: &Map<String, Value>| -> Result<()> {
            if !body.is_empty() {
                out += &send(method, &address, &Value::Object(body.clone()))?;
                let keys: Vec<_> = body.keys().map(String::as_str).collect();
                check.push(format!("gh api {address} --jq '{{{}}}'", keys.join(", ")));
            }
            Ok(())
        };
        all("PATCH", at.clone(), &wishes.repository)?;
        all(
            "PUT",
            format!("{at}/actions/permissions/workflow"),
            &wishes.actions,
        )?;
        for switch in &wishes.turn_on {
            writeln!(out, "gh api --method PUT {at}/{switch}")?;
            check.push(format!("gh api {at}/{switch} --include"));
        }
    }
    if !wishes.labels.is_empty() {
        writeln!(
            out,
            "\n## Labels\n\nIf one exists already, use --method PATCH {at}/labels/ITS-NAME.\n"
        )?;
        for label in &wishes.labels {
            out += &send("POST", &format!("{at}/labels"), label)?;
        }
        check.push(format!("gh api {at}/labels --paginate --jq '.[].name'"));
    }
    if !wishes.rulesets.is_empty() {
        writeln!(
            out,
            "\n## Rules for branches, last, because they can stop the first push\n\nIf one of that name exists already, use --method PUT {at}/rulesets/ITS-ID. A check that a rule requires has to have run once, or nothing can be merged.\n"
        )?;
        for ruleset in &wishes.rulesets {
            out += &send("POST", &format!("{at}/rulesets"), ruleset)?;
        }
        check.push(format!(
            "gh api {at}/rulesets --jq '.[] | {{id, name, enforcement}}'"
        ));
    }
    if !check.is_empty() {
        writeln!(
            out,
            "\n## Compare with what GitHub has now\n\nGitHub accepts some settings without applying them, such as auto-merge in a private repository on the free plan. It ignores a misspelled name. So read them back, and tell the person what differs:\n\n{}\n\nIf GitHub refuses with 403 or 404, your sign-in may not change settings, or the plan lacks it: rules need a public repository or a paid plan. Don't look for a way around. Give the person the JSON of a rule as a file. They import it under Settings, Rules, Rulesets, New ruleset, Import a ruleset. For a setting, give them https://github.com/{to}/settings.",
            check.join("\n")
        )?;
    }
    if !wishes.faults.is_empty() {
        writeln!(out, "\n## Left out, to put right in the file\n")?;
        let mut all = wishes.faults.iter();
        all.try_for_each(|f| writeln!(out, "- {f}"))?;
    }
    writeln!(out, "\nThe way to go: undercar skill set-up-repository")?;
    Ok(out)
}

/// Writes the template to fill in. An existing file stays as it is.
pub fn new() -> Result<String> {
    let path = personal::make(FILE, TEMPLATE)?;
    Ok(format!(
        "{}\nIts first lines say how to fill it in. An agent can do that with you. See what comes of it: undercar github\n",
        path.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_examples_of_the_template_are_right_and_not_taken_for_real() {
        let empty = Wishes::parse(TEMPLATE).unwrap();
        assert_eq!(empty.faults, [""; 0]);
        let plan = print(&empty, "acme/shop", "x").unwrap();
        assert!(!plan.contains("gh api"), "{plan}");
        // An example is a line that begins with "#  ".
        let (_, below) = TEMPLATE.split_once("\nvisibility:\n").unwrap();
        let filled: String = below
            .lines()
            .map(|l| match l.starts_with("#  ") {
                true => format!("{}\n", &l[1..]),
                false => format!("{l}\n"),
            })
            .collect();
        let full = Wishes::parse(&filled).unwrap();
        assert_eq!(full.faults, [""; 0]);
        for section in SECTIONS.iter().filter(|s| **s != "visibility") {
            assert!(filled.contains(&format!("\n{section}:\n  ")), "{section}");
        }
        assert!(!full.rulesets.is_empty() && !full.actions.is_empty());
        for ruleset in &full.rulesets {
            for field in ["target", "enforcement", "conditions", "rules"] {
                assert!(!ruleset[field].is_null(), "{field} of {ruleset}");
            }
        }
    }
}
