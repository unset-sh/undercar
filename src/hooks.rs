//! What runs by itself in a repository: when, and where a person changes it.
//! Undercar only adds entries. prek or pre-commit runs them, and their file holds the settings.
use crate::{Result, codes::Config, links::Source, setup::Plan, snapshot::Snapshot, tools};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fmt::Write};

/// When something can run, the stage that prek and pre-commit know it by, and what it is for.
pub const MOMENTS: [(&str, Option<&str>, &str); 6] = [
    (
        "task",
        None,
        "when an agent gets a task, it sees unfinished work, the guides that it can choose from, and the rules and requirements that the task names",
    ),
    (
        "file_open",
        None,
        "when an agent opens a file or runs a command, it sees the notes about that file and the guide that names it, and it hears when a command ran no test or used a built file that is out of date",
    ),
    (
        "finish",
        None,
        "when an agent finishes, the tests that name a rule it touched run, and it hears once if one does not pass",
    ),
    ("pre_commit", Some("pre-commit"), "before each commit"),
    ("pre_push", Some("pre-push"), "before each push"),
    (
        "pull_request",
        // The stage that never runs by itself on a person's machine.
        Some("manual"),
        "on GitHub, for the files that a pull request changes",
    ),
];

const PREK: &str = "prek.toml";
/// The files that prek reads, in its own order. pre-commit reads the last two.
pub const SETTINGS: [&str; 3] = [PREK, ".pre-commit-config.yaml", ".pre-commit-config.yml"];
const WORKFLOW: (&str, &str) = (
    ".github/workflows/undercar.yml",
    include_str!("templates/workflow.txt"),
);

/// Something that runs, in the terms of prek and pre-commit.
pub struct Entry {
    pub what: String,
    /// The repository that it comes from, the commit, and the name of that commit. `None` for a
    /// command of this repository.
    pub from: Option<(String, String, String)>,
    /// What stands in place of a repository without one, such as `local`.
    pub own: String,
    /// Its `id` and settings.
    pub hook: BTreeMap<String, Value>,
    /// The command in words that another hook manager can use.
    pub command: String,
}

fn remote(what: &str, repo: &str, commit: &str, version: &str, hook: Value) -> Entry {
    let from = [&format!("https://github.com/{repo}"), commit, version].map(str::to_owned);
    let [repo, commit, version] = from;
    let command = hook["id"].as_str().unwrap_or_default().to_owned();
    Entry {
        what: what.into(),
        from: Some((repo, commit, version)),
        own: String::new(),
        hook: hook
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
        command,
    }
}

fn local(what: String, command: &str, files: bool) -> Entry {
    let words = command.split(|c: char| !c.is_ascii_alphanumeric() && c != '-');
    let words: Vec<_> = words
        .filter(|w| !w.is_empty() && !w.starts_with('-'))
        .collect();
    // A hook starts a program and not a shell.
    let entry = match command.contains(['&', '|', ';', '(', '$', '>', '<']) {
        true => format!("sh -c '{}'", command.replace('\'', r"'\''")),
        false => command.to_owned(),
    };
    let hook = [
        ("id", json!(words[..words.len().min(4)].join("-"))),
        ("name", json!(command)),
        ("language", json!("system")),
        ("entry", json!(entry)),
        ("pass_filenames", json!(files)),
    ];
    Entry {
        what,
        from: None,
        own: "local".into(),
        hook: hook.map(|(k, v)| (k.to_owned(), v)).into(),
        command: command.to_owned(),
    }
}

/// What fits this repository at one moment. The commits were tried on 23 December 2026.
fn fitting(files: &Snapshot, config: &Config, moment: &str) -> Vec<Entry> {
    let any = |good: &dyn Fn(&str) -> bool| files.files.keys().any(|p| good(p));
    let named = |names: &[&str]| any(&|p| names.contains(&p.rsplit('/').next().unwrap_or(p)));
    let mut all = Vec::new();
    match moment {
        "pre_commit" => {
            let mut leaks = remote(
                "stops passwords and keys from being committed",
                "betterleaks/betterleaks",
                "bc75d2b1c15aa90276023ec7fd4c61ef5853af76",
                "v2.0.3",
                json!({"id": "betterleaks"}),
            );
            leaks.command = "git diff --cached | betterleaks stdin --git-diff --redact".into();
            all.push(leaks);
            if named(&["sgconfig.yml"]) {
                let what = "this repository's own ast-grep rules, on changed files".into();
                all.push(local(what, "ast-grep scan", true));
            }
        }
        "pre_push" => {
            let checks = tools::find("checks");
            let guess = checks.map(|t| t.fits(files)).unwrap_or_default();
            let chosen = checks.and_then(|t| t.chosen(config)).unwrap_or(&guess);
            // Capitals stand for what an agent changed, and nobody fills them in here.
            let whole = |c: &&String| !c.contains("PACKAGE") && !c.contains("FILES");
            let what = || "one of this repository's checks".to_owned();
            all.extend(chosen.iter().filter(whole).map(|c| local(what(), c, false)));
        }
        "pull_request" => {
            all.push(remote(
                "finds mistakes in GitHub workflows",
                "rhysd/actionlint",
                "914e7df21a07ef503a81201c76d2b11c789d3fca",
                "v1.7.12",
                json!({"id": "actionlint"}),
            ));
            all.push(remote(
                "finds security problems in GitHub workflows",
                "zizmorcore/zizmor-pre-commit",
                "c7d31dc612dffdd4d3b2f2b88b9660d3ab057ee8",
                "v1.33.1",
                json!({"id": "zizmor", "args": ["--no-progress", "--offline"]}),
            ));
            if any(&|p| p.ends_with(".sh") || p.ends_with(".bash")) {
                all.push(remote(
                    "finds mistakes in shell scripts",
                    "shellcheck-py/shellcheck-py",
                    "8dc88d495a00d8777322d609d3bbeb32fe16bfda",
                    "v0.12.0.1",
                    json!({"id": "shellcheck"}),
                ));
            }
            if named(&LOCKS) {
                all.push(remote(
                    "finds dependencies with known security holes, also old ones",
                    "google/osv-scanner",
                    "1ee9155198d8701459969e99cf07c9520a7f2111",
                    "v2.8.1",
                    json!({"id": "osv-scanner"}),
                ));
            }
        }
        _ => {}
    }
    all
}

/// Files that name exact versions of dependencies.
const LOCKS: [&str; 12] = [
    "Cargo.lock",
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "bun.lock",
    "uv.lock",
    "poetry.lock",
    "requirements.txt",
    "go.mod",
    "Gemfile.lock",
    "composer.lock",
    "gradle.lockfile",
];

/// The entries as text for one file. JSON values are valid in both TOML and YAML.
fn written(path: &str, indent: &str, stage: Option<&str>, entries: &[Entry]) -> String {
    let mut out = String::new();
    let toml = path.ends_with(".toml");
    for e in entries {
        let mut hook = e.hook.clone();
        if let Some(stage) = stage {
            hook.entry("stages".into())
                .or_insert_with(|| json!([stage]));
        }
        let id = hook.remove("id").unwrap_or_default();
        let fields = [("id".to_owned(), id)].into_iter().chain(hook);
        let between = if toml { " = " } else { ": " };
        let fields: Vec<_> = fields.map(|(k, v)| format!("{k}{between}{v}")).collect();
        let fields = fields.join(", ");
        let local = (e.own.clone(), String::new(), String::new());
        let (repo, commit, version) = e.from.as_ref().unwrap_or(&local);
        let (repo, what) = (json!(repo), &e.what);
        let _ = match toml {
            true => writeln!(out, "\n# {what}\n[[repos]]\nrepo = {repo}"),
            false => writeln!(out, "{indent}# {what}\n{indent}- repo: {repo}"),
        };
        if !commit.is_empty() {
            // The form that `prek update --freeze` keeps up to date.
            let frozen = match version == commit {
                true => String::new(),
                false => format!("  # frozen: {version}"),
            };
            let _ = match toml {
                true => writeln!(out, "rev = \"{commit}\"{frozen}"),
                false => writeln!(out, "{indent}  rev: {commit}{frozen}"),
            };
        }
        let _ = match toml {
            true => writeln!(out, "hooks = [{{ {fields} }}]"),
            false => writeln!(out, "{indent}  hooks:\n{indent}    - {{ {fields} }}"),
        };
    }
    out
}

fn marks(moment: &str) -> (String, String) {
    (
        format!("# undercar:start {moment}\n"),
        format!("# undercar:end {moment}\n"),
    )
}

/// Where Undercar's part for one moment starts and ends, with the space before its marks.
fn part(text: &str, moment: &str) -> Option<(usize, usize)> {
    let (start, end) = marks(moment);
    let at = text.find(&start)?;
    let end = at + text[at..].find(&end)? + end.len();
    let line = text[..at].rfind('\n').map_or(0, |i| i + 1);
    Some((line, end))
}

/// Puts entries into a settings file. `None` if it has no place for them.
fn insert(
    path: &str,
    old: &str,
    moment: Option<(&str, &str)>,
    entries: &[Entry],
) -> Option<String> {
    let (start, end) = moment.map(|m| marks(m.0)).unwrap_or_default();
    let stage = moment.map(|m| m.1);
    if path.ends_with(".toml") {
        let gap = if old.trim().is_empty() { "" } else { "\n" };
        let body = written(path, "", stage, entries);
        let old = old.trim_end();
        let gap = if old.is_empty() {
            gap.to_owned()
        } else {
            format!("\n{gap}")
        };
        let new = format!("{old}{gap}{start}{}{end}", body.trim_start());
        return new.parse::<toml_edit::DocumentMut>().ok().map(|_| new);
    }
    let count = |text: &str| {
        let all: Value = serde_saphyr::from_str(text).ok()?;
        Some(all["repos"].as_array()?.len())
    };
    let mut at = 0;
    let mut lines = old.split_inclusive('\n');
    lines.find(|line| {
        at += line.len();
        line.trim_end() == "repos:"
    })?;
    let first = lines.find(|l| l.trim_start().starts_with("- "))?;
    let indent = &first[..first.len() - first.trim_start().len()];
    let body = written(path, indent, stage, entries);
    let mark = |line: String| {
        if line.is_empty() {
            line
        } else {
            format!("{indent}{line}")
        }
    };
    let (start, end) = (mark(start), mark(end));
    let new = format!("{}{start}{body}{end}{}", &old[..at], &old[at..]);
    // The text was edited by position, so make sure that it still says the rest.
    (count(&new)? == count(old)? + entries.len()).then_some(new)
}

/// Another program that runs this repository's Git hooks.
fn other(files: &Snapshot) -> Option<&'static str> {
    let any = |good: &dyn Fn(&str) -> bool| files.files.keys().any(|p| good(p));
    if any(&|p| p.starts_with(".husky/")) {
        return Some("Husky");
    }
    if any(&|p| p.trim_start_matches('.').starts_with("lefthook.")) {
        return Some("Lefthook");
    }
    if any(&|p| p == ".overcommit.yml") {
        return Some("Overcommit");
    }
    let package = files.text("package.json").unwrap_or_default();
    package
        .contains("\"simple-git-hooks\"")
        .then_some("simple-git-hooks")
}

pub fn settings(plan: &Plan) -> Result<(&'static str, Option<String>)> {
    for path in SETTINGS {
        if let Some(text) = plan.read(path)? {
            return Ok((path, Some(text)));
        }
    }
    Ok((PREK, None))
}

fn moment(name: &str) -> Result<(&'static str, Option<&'static str>)> {
    let found = MOMENTS.iter().find(|m| m.0 == name.replace('-', "_"));
    let found = found.ok_or_else(|| {
        let names = MOMENTS.map(|m| m.0).join(", ");
        format!("there is no hook {name}. Use one of {names}")
    })?;
    Ok((found.0, found.1))
}

/// Plans what turns hooks on, or off with `out`.
pub fn choose(files: &Snapshot, names: &[&str], out: bool) -> Result<Plan> {
    let config = files.config.as_ref();
    let config = config.ok_or("Undercar is not set up here. Run undercar init")?;
    let mut plan = Plan::new(files.root());
    let names: Vec<_> = names.iter().map(|n| moment(n)).collect::<Result<_>>()?;
    let (mut run, mut own) = (Vec::new(), Vec::new());
    let (path, before) = settings(&plan)?;
    let mut now = before.clone();
    for (name, stage) in names {
        let Some(stage) = stage else {
            own.push(name);
            continue;
        };
        if out {
            now = now.and_then(|text| take(&text, name));
        } else if now.as_deref().is_some_and(|t| part(t, name).is_some()) {
            plan.say(format!("{name} is already on. Change it in {path}."));
        } else {
            add(
                files,
                config,
                &mut plan,
                (name, stage),
                path,
                &mut now,
                &mut run,
            )?;
        }
        if name == "pull_request" {
            workflow(&mut plan, out)?;
        }
    }
    if !own.is_empty() {
        crate::setup::client_hooks(&mut plan, &own, !out)?;
    }
    plan.set(path, before, now);
    if !run.is_empty() {
        install(&mut plan, path, &run);
    }
    if plan.is_empty() {
        plan.say("Nothing to change.".into());
    }
    Ok(plan)
}

fn add(
    files: &Snapshot,
    config: &Config,
    plan: &mut Plan,
    (name, stage): (&str, &'static str),
    path: &str,
    now: &mut Option<String>,
    run: &mut Vec<String>,
) -> Result<()> {
    let old = now.clone().unwrap_or_default();
    let mut entries = fitting(files, config, name);
    if entries.is_empty() {
        return Err(format!("nothing that Undercar knows fits {name} here").into());
    }
    if now.is_none()
        && stage != "manual"
        && let Some(other) = other(files)
    {
        let all: Vec<_> = entries.iter().map(|e| format!("  {}", e.command)).collect();
        plan.say(format!(
            "{other} runs the Git hooks of this repository, so {name} is not added. Put these commands there by hand:\n{}",
            all.join("\n")
        ));
        return Ok(());
    }
    entries.retain(|e| {
        let known = match &e.from {
            Some((repo, ..)) => old.contains(repo.as_str()),
            None => e.hook["entry"].as_str().is_some_and(|c| old.contains(c)),
        };
        if known {
            plan.say(format!(
                "{path} already runs {}, so it stays as it is.",
                e.command
            ));
        }
        !known
    });
    if entries.is_empty() {
        return Ok(());
    }
    match insert(path, &old, Some((name, stage)), &entries) {
        Some(new) => {
            *now = Some(new);
            if stage != "manual" {
                run.push(stage.to_owned());
            }
        }
        None => plan.say(format!(
            "Add this to {path} by hand:\n{}",
            written(path, "  ", Some(stage), &entries)
        )),
    }
    Ok(())
}

/// Reads settings in either format as one kind of value.
pub fn parse(path: &str, raw: &str) -> Result<Value> {
    let wrong = |e: String| format!("cannot read {path}: {e}");
    if !path.ends_with(".toml") {
        return Ok(serde_saphyr::from_str(raw).map_err(|e| wrong(e.to_string()))?);
    }
    fn plain(item: &toml_edit::Item) -> Value {
        use toml_edit::{Item, Value as V};
        let table = |t: &dyn toml_edit::TableLike| {
            Value::Object(t.iter().map(|(k, v)| (k.to_owned(), plain(v))).collect())
        };
        match item {
            Item::None => Value::Null,
            Item::Table(t) => table(t),
            Item::ArrayOfTables(all) => all.iter().map(|t| table(t)).collect(),
            Item::Value(V::InlineTable(t)) => table(t),
            Item::Value(V::Array(a)) => a.iter().map(|v| plain(&Item::Value(v.clone()))).collect(),
            Item::Value(V::String(s)) => json!(s.value()),
            Item::Value(V::Integer(i)) => json!(i.value()),
            Item::Value(V::Float(f)) => json!(f.value()),
            Item::Value(V::Boolean(b)) => json!(b.value()),
            Item::Value(V::Datetime(d)) => json!(d.value().to_string()),
        }
    }
    let doc = raw.parse::<toml_edit::DocumentMut>();
    let doc = doc.map_err(|e| wrong(e.to_string()))?;
    Ok(plain(doc.as_item()))
}

/// Whether settings already hold this hook, in any version.
pub fn has(all: &Value, entry: &Entry) -> bool {
    let from = entry.from.as_ref().map_or(&entry.own, |f| &f.0);
    let same = |url: &str| {
        url.trim_end_matches('/').trim_end_matches(".git")
            == from.trim_end_matches('/').trim_end_matches(".git")
    };
    let repos = all["repos"].as_array().into_iter().flatten();
    let mut repos = repos.filter(|r| r["repo"].as_str().is_some_and(same));
    repos.any(|r| {
        let mut hooks = r["hooks"].as_array().into_iter().flatten();
        hooks.any(|h| Some(&h["id"]) == entry.hook.get("id"))
    })
}

/// Plans to add entries that a person agreed to. They are that person's from then on, so they
/// carry no marks and stay when Undercar goes.
pub fn adopt(files: &Snapshot, entries: &[Entry]) -> Result<Plan> {
    let mut plan = Plan::new(files.root());
    let (path, old) = settings(&plan)?;
    match insert(path, old.as_deref().unwrap_or_default(), None, entries) {
        Some(new) => {
            plan.set(path, old, Some(new));
            let stages = crate::import::stages(entries);
            if !stages.is_empty() {
                install(&mut plan, path, &stages);
            }
        }
        None => plan.say(format!(
            "Add this to {path} by hand:\n{}",
            written(path, "  ", None, entries)
        )),
    }
    Ok(plan)
}

/// Says how a person gets the hooks into their clone.
fn install(plan: &mut Plan, path: &str, stages: &[String]) {
    let program = match path {
        PREK => "prek",
        _ if tools::on_path("prek") || !tools::on_path("pre-commit") => "prek",
        _ => "pre-commit",
    };
    if program == "prek" && !tools::on_path("prek") {
        plan.say("prek is not installed. Get it with: cargo install --locked prek, npm install --global @j178/prek, or uv tool install prek".into());
    }
    plan.say(format!(
    "Git does not share hooks, so each person runs this once in their clone: {program} install -t {}. Hooks that are there already keep running.",
    stages.join(" -t ")
));
}

/// The settings without Undercar's part. `None` if nothing else is left.
fn take(text: &str, moment: &str) -> Option<String> {
    let Some((start, end)) = part(text, moment) else {
        return Some(text.to_owned());
    };
    let (before, after) = (&text[..start], &text[end..]);
    // In TOML an empty line was added before it.
    let before = before
        .strip_suffix("\n\n")
        .map_or(before.to_owned(), |b| format!("{b}\n"));
    let rest = before + after;
    (!rest.trim().is_empty()).then_some(rest)
}

fn workflow(plan: &mut Plan, out: bool) -> Result<()> {
    let (path, new) = WORKFLOW;
    let old = plan.read(path)?;
    match (&old, out) {
        (None, true) => {}
        (None, false) => {
            if plan.read(".gitlab-ci.yml")?.is_some() {
                plan.say("Only GitHub is known. Elsewhere, let CI run: prek run --stage manual --from-ref BASE --to-ref HEAD".into());
            } else {
                plan.set(path, None, Some(new.into()));
            }
        }
        (Some(text), true) if text == new => plan.set(path, old, None),
        (Some(_), true) => plan.say(format!("Delete {path} by hand. It was edited.")),
        (Some(_), false) => plan.say(format!("{path} is there already and stays as it is.")),
    }
    Ok(())
}

/// Plans what takes every hook out, for `undercar remove`.
pub fn remove(plan: &mut Plan) -> Result<()> {
    let (path, before) = settings(plan)?;
    let mut now = before.clone();
    for (name, ..) in MOMENTS {
        now = now.and_then(|text| take(&text, name));
    }
    plan.set(path, before, now);
    if plan.read(WORKFLOW.0)?.is_some_and(|t| t == WORKFLOW.1) {
        workflow(plan, true)?;
    }
    Ok(())
}

/// Lists when something runs, what it is, and where to change it.
pub fn list(files: &Snapshot, config: &Config) -> Result<String> {
    let plan = Plan::new(files.root());
    let (path, text) = settings(&plan)?;
    let text = text.unwrap_or_default();
    let mut out = String::new();
    for (name, stage, when) in MOMENTS {
        let on = match stage {
            None if name == "finish" => config.finish,
            None if name == "task" => config.task,
            None => config.file_open,
            Some(_) => part(&text, name).is_some(),
        };
        let place = match (stage, on) {
            (Some(_), true) => format!(", in {path}"),
            _ => String::new(),
        };
        let _ = writeln!(
            out,
            "{name} ({}{place}): {when}",
            if on { "on" } else { "off" }
        );
        if stage.is_some() && !on {
            for e in fitting(files, config, name) {
                let _ = writeln!(
                    out,
                    "  {}: {}",
                    e.hook["id"].as_str().unwrap_or_default(),
                    e.what
                );
            }
        }
    }
    if let Some(other) = other(files).filter(|_| text.is_empty()) {
        let _ = writeln!(
            out,
            "\n{other} runs the Git hooks of this repository, and stays."
        );
    }
    out += "\nundercar hooks NAME turns one on, after showing the changes. Add --remove to turn it off.\n";
    Ok(out)
}
