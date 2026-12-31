//! What a person wants in each new repository on GitHub, from one file on their computer. The
//! settings in it have GitHub's own names, so they are passed on as they are and nothing here has
//! to follow GitHub. This prints commands for an agent to show and then run. It never runs one.
use crate::{Result, personal};
use serde_json::{Map, Value};
use std::fmt::Write as _;

pub(crate) const FILE: &str = "github.yaml";
const TEMPLATE: &str = include_str!("templates/github.txt");
const SECTIONS: [&str; 10] = [
    "visibility",
    "starts_with",
    "repository",
    "actions",
    "turn_on",
    "labels",
    "rulesets",
    "agents",
    "ask",
    "kinds",
];
/// The settings under `actions:`. GitHub keeps them at two addresses.
pub(crate) const ACTIONS: [(&str, &[&str]); 2] = [
    (
        "actions/permissions",
        &["enabled", "allowed_actions", "sha_pinning_required"],
    ),
    (
        "actions/permissions/workflow",
        &[
            "default_workflow_permissions",
            "can_approve_pull_request_reviews",
        ],
    ),
];
/// What a repository can have that GitHub turns on by an address of its own, without a body. The
/// second needs the first.
pub(crate) const SWITCHES: [&str; 3] = [
    "vulnerability-alerts",
    "automated-security-fixes",
    "private-vulnerability-reporting",
];
/// Settings that publish, hide or rename a repository, and what to do instead. Someone may use the
/// commands on one that exists already, so these never come from a file.
const NEVER: [(&str, &str); 5] = [
    ("private", "Say it with visibility: at the top"),
    ("visibility", "Say it with visibility: at the top"),
    ("archived", "A new repository is never archived"),
    ("name", "It is given with undercar github OWNER/NAME"),
    (
        "default_branch",
        "It is the first branch that is pushed. Name it under starts_with:",
    ),
];

#[derive(Default)]
pub(crate) struct Wishes {
    pub visibility: Option<String>,
    starts_with: Vec<String>,
    pub repository: Map<String, Value>,
    pub actions: Map<String, Value>,
    pub turn_on: Vec<String>,
    pub labels: Vec<Value>,
    pub rulesets: Vec<Value>,
    agents: Vec<String>,
    ask: Vec<String>,
    /// Kinds of repositories that differ, and when each is meant.
    pub kinds: Vec<(String, String)>,
    /// What was left out, and why.
    faults: Vec<String>,
}

impl Wishes {
    /// With a kind, what is written under it is added to the rest.
    pub fn parse(raw: &str, kind: Option<&str>) -> Result<Self> {
        let mut all = match personal::yaml(raw)? {
            Value::Object(all) => all,
            Value::Null => Map::new(),
            _ => return Err("it has to hold sections, such as repository:".into()),
        };
        let mut wishes = Self::default();
        let kinds = all.remove("kinds").unwrap_or_default();
        let mut kinds = match kinds {
            Value::Object(kinds) => kinds,
            Value::Null => Map::new(),
            _ => return Err("kinds: has to hold a name for each, with sections under it".into()),
        };
        for (name, own) in &mut kinds {
            if own.is_null() {
                *own = Value::Object(Map::new());
            }
            let Value::Object(own) = own else {
                return Err(format!("the kind {name:?} has to hold sections").into());
            };
            let when = match own.remove("when") {
                Some(Value::String(when)) => line(&when),
                _ => {
                    wishes.faults.push(format!(
                        "the kind {name:?} doesn't say when: it is meant, as a text"
                    ));
                    "the file doesn't say when".into()
                }
            };
            wishes.kinds.push((line(name), when));
        }
        if let Some(kind) = kind {
            let Some(Value::Object(own)) = kinds.remove(kind) else {
                let known: Vec<_> = wishes.kinds.iter().map(|(name, _)| name.as_str()).collect();
                let known = match known.is_empty() {
                    true => "none".into(),
                    false => known.join(", "),
                };
                return Err(format!("it has no kind {kind:?}. There are: {known}").into());
            };
            if own.contains_key("kinds") {
                return Err(format!("the kind {kind:?} can hold no kinds of its own").into());
            }
            for (section, more) in own {
                let common = all.entry(section.as_str()).or_insert(Value::Null);
                if !add(&section, common, more) {
                    wishes.faults.push(format!(
                        "{section}: of the kind {kind:?} has another form than the common one, so only the common one counts"
                    ));
                }
            }
        }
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
        for (key, instead) in NEVER {
            if wishes.repository.remove(key).is_some() {
                wishes.faults.push(format!(
                    "{key} under repository: could change a repository that exists already in a way nobody expects. {instead}"
                ));
            }
        }
        wishes.actions = wishes.settings("actions", get("actions"));
        wishes.check_actions();
        wishes.turn_on = wishes.texts("turn_on", get("turn_on"));
        for one in &wishes.turn_on {
            if !SWITCHES.contains(&one.as_str()) {
                wishes.faults.push(format!(
                    "{one:?} under turn_on: is not known. There are {}",
                    SWITCHES.join(", ")
                ));
            }
        }
        wishes.labels = wishes.named("labels", get("labels"));
        wishes.check_colors();
        wishes.rulesets = wishes.named("rulesets", get("rulesets"));
        Ok(wishes)
    }

    /// What GitHub would ignore or refuse without saying what is wrong.
    fn check_actions(&mut self) {
        let known = || ACTIONS.iter().flat_map(|(_, keys)| keys.iter().copied());
        let faults = &mut self.faults;
        self.actions.retain(|key, _| {
            let good = known().any(|k| k == key);
            if !good {
                let all = known().collect::<Vec<_>>().join(", ");
                faults.push(format!(
                    "{key} under actions: is not known. There are {all}"
                ));
            }
            good
        });
        if self
            .actions
            .get("allowed_actions")
            .is_some_and(|v| v == "selected")
        {
            self.actions.remove("allowed_actions");
            self.faults.push(
                "allowed_actions: selected under actions: needs a list that has no place in this file, and without it the checks can stop. Choose them on GitHub: Settings, Actions, General".into(),
            );
        }
        if !self.actions.contains_key("enabled") {
            for key in ["allowed_actions", "sha_pinning_required"] {
                if self.actions.remove(key).is_some() {
                    self.faults.push(format!(
                        "{key} under actions: works only with enabled: true beside it"
                    ));
                }
            }
        }
    }

    /// Without quotes, YAML takes 000000 and 5319e7 for numbers, and what was written is lost.
    fn check_colors(&mut self) {
        let faults = &mut self.faults;
        self.labels.retain(|label| {
            let good = label["color"].as_str().is_some_and(|color| {
                color.len() == 6 && color.bytes().all(|b| b.is_ascii_hexdigit())
            });
            if !good {
                faults.push(format!(
                    "the label {} needs a color of six digits in quotes and without #, such as \"0052cc\"",
                    label["name"]
                ));
            }
            good
        });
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
                Value::String(text) => texts.push(line(text)),
                // `- License: MIT` without quotes is no text in YAML, but means the same.
                Value::Object(pair) if pair.len() == 1 && pair.values().all(Value::is_string) => {
                    let one = pair.iter().next();
                    texts.extend(
                        one.map(|(k, v)| line(&format!("{k}: {}", v.as_str().unwrap_or("")))),
                    );
                }
                _ => self.faults.push(format!(
                    "{} under {section}: is no text. Put it in quotes",
                    line(&one.to_string())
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
        for one in bad {
            self.faults.push(format!(
                "{} under {section}: has no name: that is a text. Put it in quotes",
                line(&one.to_string())
            ));
        }
        good
    }
}

/// Lists grow, settings of the same name are replaced, and what is left empty changes nothing.
/// Whether the two fit together. If they don't, the common one stays.
fn add(section: &str, to: &mut Value, more: Value) -> bool {
    // Also a value that is refused later. Then the repository begins private.
    if section == "visibility" {
        if !more.is_null() {
            *to = more;
        }
        return true;
    }
    // A single text is a list of one, also `LICENSE: MIT` without quotes.
    let texts = ["starts_with", "turn_on", "agents", "ask"].contains(&section);
    let list = |v: Value| match v {
        Value::String(_) | Value::Object(_) if texts => Value::Array(vec![v]),
        v => v,
    };
    let common = list(to.take());
    let (all, good) = match (common, list(more)) {
        (common, Value::Null) => (common, true),
        (Value::Null, more) => (more, true),
        (Value::Array(mut all), Value::Array(more)) => {
            all.extend(more);
            (Value::Array(all), true)
        }
        (Value::Object(mut all), Value::Object(more)) => {
            all.extend(more);
            (Value::Object(all), true)
        }
        (common, _) => (common, false),
    };
    *to = all;
    good
}

/// A text on one line, so that none can pass for a heading or a command of this answer.
pub(crate) fn line(text: &str) -> String {
    let plain = text.replace(char::is_control, " ");
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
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
        !matches!(p, "" | "." | "..") && !p.starts_with('-') && p.chars().all(fits)
    };
    match repository.split_once('/') {
        Some((owner, name)) if part(owner) && part(name) => Ok(repository),
        _ => Err("expected the new repository as OWNER/NAME".into()),
    }
}

/// The answer to `undercar github`.
pub fn plan(repository: Option<&str>, kind: Option<&str>) -> Result<String> {
    let to = repository.map_or(Ok("OWNER/NAME"), name)?;
    let path = personal::path(FILE)?;
    let Some(wishes) = personal::read(FILE, |raw| Wishes::parse(raw, kind))? else {
        return Ok(format!(
            "Nobody has written down on this computer how a new repository should be.\nThe file would be {}, and undercar github --new makes it from a template with instructions.\nA cloud container doesn't have the person's file. Ask them for it, and save it there.\n",
            path.display()
        ));
    };
    if kind.is_none() && !wishes.kinds.is_empty() {
        let mut out = format!(
            "{} describes more than one kind of repository. Nothing has been changed.\nChoose the one that fits and tell the person which, or ask if you can't tell. Then run undercar github {to} --kind NAME\n\n",
            path.display()
        );
        for (name, when) in &wishes.kinds {
            writeln!(out, "- {name}: {when}")?;
        }
        if !wishes.faults.is_empty() {
            writeln!(out, "\n## To put right in the file\n")?;
            let mut all = wishes.faults.iter();
            all.try_for_each(|f| writeln!(out, "- {f}"))?;
        }
        return Ok(out);
    }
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
            "The file doesn't say who may see it, or not in a way that is known. It begins private, because what was public once can't be taken back.\n"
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
        for (address, keys) in ACTIONS {
            let of = wishes.actions.iter();
            let of = of.filter(|(k, _)| keys.contains(&k.as_str()));
            let body = of.map(|(k, v)| (k.clone(), v.clone())).collect();
            all("PUT", format!("{at}/{address}"), &body)?;
        }
        for switch in SWITCHES {
            if !wishes.turn_on.iter().any(|t| t == switch) {
                continue;
            }
            writeln!(out, "gh api --method PUT {at}/{switch}")?;
            check.push(match switch {
                "vulnerability-alerts" => {
                    format!("gh api {at}/{switch} --include")
                }
                _ => format!("gh api {at}/{switch} --jq .enabled"),
            });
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
        check.push(format!(
            "gh api {at}/labels --paginate --jq '.[] | {{name, color, description}}'"
        ));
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
            "gh api '{at}/rulesets?includes_parents=false&per_page=100' --jq '.[].id' | while read -r id; do gh api {at}/rulesets/$id --jq '{{name, target, enforcement, conditions, rules, bypass_actors}}'; done"
        ));
    }
    if !check.is_empty() {
        writeln!(
            out,
            "\n## Compare with what GitHub has now\n\nGitHub accepts some settings without applying them, such as auto-merge in a private repository on the free plan. It ignores a misspelled name. So read them back, and tell the person what differs. For what is turned on, 204 or true means on, and 404 or false means off:\n\n{}\n\nIf GitHub refuses to change something with 403 or 404, your sign-in may not change settings, or the plan lacks it: rules need a public repository or a paid plan, and private reports of security holes a public one. Don't look for a way around. Give the person the JSON of a rule as a file. They import it under Settings, Rules, Rulesets, New ruleset, Import a ruleset. For a setting, give them https://github.com/{to}/settings.",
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
    let mut out = format!(
        "{}\nIts first lines say how to fill it in. An agent can do that with you. See what comes of it: undercar github\n",
        path.display()
    );
    if let Some(fault) = personal::in_git(&path) {
        writeln!(out, "Careful: {fault}")?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_adds_to_lists_and_replaces_settings() {
        let raw = "repository: {has_wiki: false, allow_merge_commit: false}\nagents: [a]\nask:\n\
            kinds: {live: {when: Used, repository: {allow_merge_commit: true}, agents: [b], ask: c, actions:}}";
        let live = Wishes::parse(raw, Some("live")).unwrap();
        assert_eq!(live.repository["allow_merge_commit"], true);
        assert_eq!(live.repository["has_wiki"], false);
        assert_eq!(
            (live.agents, live.ask),
            (vec!["a".into(), "b".into()], vec!["c".into()])
        );
        assert_eq!(live.faults, [""; 0]);
        let common = Wishes::parse(raw, None).unwrap();
        assert_eq!(common.repository["allow_merge_commit"], false);
        assert_eq!(common.kinds, [("live".into(), "Used".into())]);
        let mixed = "agents: Never push\nvisibility: private\nrulesets: [{name: a}]\nagnets: x\n\
            kinds: {small: , live: {agents: [b], visibility: public, rulesets: {name: b}}}";
        let live = Wishes::parse(mixed, Some("live")).unwrap();
        assert_eq!(live.agents, ["Never push", "b"]);
        assert_eq!(live.visibility.as_deref(), Some("public"));
        assert_eq!(live.rulesets.len(), 1);
        // Both kinds without when:, the rulesets of another form, and the unknown section.
        assert_eq!(live.faults.len(), 4, "{:?}", live.faults);
        let odd = "visibility: public\nstarts_with: {LICENSE: MIT}\n\
            kinds: {live: {when: x, visibility: [private], starts_with: {README: hi}}}";
        let live = Wishes::parse(odd, Some("live")).unwrap();
        assert_eq!(live.visibility, None);
        assert_eq!(live.starts_with, ["LICENSE: MIT", "README: hi"]);
        for (raw, kind) in [
            (raw, "small"),
            ("kinds: [live]", "live"),
            ("kinds: {live: yes}", "live"),
        ] {
            assert!(Wishes::parse(raw, Some(kind)).is_err(), "{raw}");
        }
    }

    #[test]
    fn a_choice_of_actions_without_its_list_is_left_out() {
        let raw = "actions: {enabled: true, allowed_actions: selected}";
        let wishes = Wishes::parse(raw, None).unwrap();
        assert!(!wishes.actions.contains_key("allowed_actions"));
        assert!(wishes.faults[0].contains("needs a list"));
    }

    #[test]
    fn the_examples_of_the_template_are_right_and_not_taken_for_real() {
        let empty = Wishes::parse(TEMPLATE, None).unwrap();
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
        let full = Wishes::parse(&filled, None).unwrap();
        assert_eq!(full.faults, [""; 0]);
        assert_eq!(full.kinds.len(), 2);
        for (kind, when) in &full.kinds {
            let one = Wishes::parse(&filled, Some(kind)).unwrap();
            assert!(one.faults.is_empty() && !when.is_empty(), "{kind}");
        }
        let live = Wishes::parse(&filled, Some("live")).unwrap();
        assert!(live.rulesets.len() > full.rulesets.len());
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
