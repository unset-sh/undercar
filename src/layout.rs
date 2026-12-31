//! The order of `.undercar.toml`: what a person can choose comes first, each with a line on what
//! it does, and the long list of names after it. Only comments and the order differ, so every
//! version of Undercar reads it.
use crate::hooks;
use std::fmt::Write as _;

const HEAD: &str =
    "# Undercar's settings for this repository. They hold for everyone who works in it.\n";
/// These two lines show that a file has this order.
const CHOICES: &str = "# ===== WHAT YOU CAN CHOOSE. A line with # in front only shows an example or the usual value =====\n";
const NAMES: &str = "# ===== NAMES. Run `undercar codes --write` after a change. Notes use them, so they rarely change =====\n";
const BRANCH: &str = "# Notes are in the same branch as the code. `undercar branch` gives them branches of their own.\n";
/// Choices without a section. TOML wants them before the first one.
const SINGLE: [(&str, &str); 3] = [
    (
        "approve",
        "# Types of notes that change only with a person's yes. Only used if notes have their own branches.\n\
         # approve = [\"040\", \"210\", \"220\", \"230\", \"510\", \"520\"]\n",
    ),
    (
        "related",
        "# Other repositories that are worth connecting. It only suggests them.\n\
         # related = [\"owner/repository\"]\n",
    ),
    (
        "reports",
        "# Reports of tests and other tools that lie elsewhere than usual.\n\
         # reports = [\"build/coverage.lcov\"]\n",
    ),
];
/// Each section with choices: its name, what it is for, and what stands there without it.
const SECTIONS: [(&str, &str, &str); 5] = [
    (
        "hooks",
        "# What runs by itself. `undercar hooks` lists all of it.\n",
        "# task = true         # rules and unfinished work, when an agent gets a task\n\
         # file_open = true    # the notes about a file, when an agent opens it\n\
         # finish = true       # the tests of rules that were touched, when an agent finishes\n",
    ),
    (
        "log",
        "# Where the logs of agents' sessions are collected. Without it, they stay on each computer.\n",
        "# share = \"github.com/OWNER/PRIVATE-REPOSITORY\"\n",
    ),
    (
        "sync",
        "# What is sent and fetched: \"both\", \"fetch\" or \"off\". repos and github can only be fetched.\n",
        "# notes = \"both\"\n# logs = \"both\"         # only if [log] names a place\n\
         # repos = \"fetch\"\n# github = \"fetch\"\n",
    ),
    (
        "tools",
        "# What agents are told about existing tools. Change it, then run `undercar upgrade`.\n",
        "# checks = [\"make test\"]    # `undercar tools` lists what fits here and adds it\n",
    ),
    (
        "skills",
        "# Which skills are listed for a kind of task, best first. `undercar skill` lists both.\n",
        "# bug = [\"diagnose-bug\"]\n",
    ),
];
const SYSTEMS: &str = "# Topics of this repository. System 00 is built in and enough to begin with.\n\
    # [systems]\n# 01 = \"short-name\"\n\n\
    # [components]\n# 01-01-01 = { name = \"Topic\", holds = \"what belongs here, in one sentence\", status = \"proposed\" }\n";
/// What `init` wrote at the top until the end of 2026.
const OLD_HEAD: &str = "# Undercar's names. Run `undercar codes --write` after a change here.\n";

fn example(name: &str, lines: &str) -> String {
    format!("# [{name}]\n{lines}")
}

/// The settings of a new repository. `name` is quoted already.
pub fn new(name: &str, product: &str, notes: &str) -> String {
    let raw = format!(
        "# The two letters start every code, and cannot change once there are notes.\n\
         name = {name}\nproduct = \"{product}\"\nnotes = \"{notes}\"\n\n{SYSTEMS}"
    );
    arrange(&raw).unwrap_or(raw)
}

fn is_header(line: &str) -> bool {
    line.trim_start().starts_with('[')
}

fn is_value(line: &str) -> bool {
    let line = line.trim_start();
    !line.is_empty() && !line.starts_with('#')
}

/// The first name in the header of a section, such as `components` in `[components.01-01-01]`.
fn section_name(header: &str) -> &str {
    let inner = header.trim_start().trim_start_matches('[');
    let end = inner.find(['.', ']']).unwrap_or(inner.len());
    inner[..end].trim().trim_matches(['"', '\''])
}

/// The file in this order, with everything that it said. `None` if it has the order already, or
/// if it can't be sorted without a change in meaning.
pub fn arrange(raw: &str) -> Option<String> {
    if raw.contains(CHOICES) && raw.contains(NAMES) {
        return None;
    }
    let lines: Vec<_> = raw.lines().collect();
    // A comment belongs to what follows it, so each part ends with its last value.
    let mut parts: Vec<(&str, String)> = Vec::new();
    let mut name = "";
    let mut start = 0;
    for (at, line) in lines.iter().enumerate() {
        let next = lines[at + 1..].iter().find(|l| is_value(l));
        if is_header(line) {
            name = section_name(line);
        }
        if is_value(line) && next.is_none_or(|l| is_header(l)) {
            parts.push((name, lines[start..=at].join("\n").trim().to_owned() + "\n"));
            start = at + 1;
        }
    }
    let rest = lines[start..].join("\n").trim().to_owned();
    let single = parts.iter().filter(|p| p.0.is_empty());
    let single: String = single.map(|p| p.1.replace(OLD_HEAD, "")).collect();
    let values = hooks::parse(".toml", raw).ok()?;

    let mut out = format!("{HEAD}\n{}\n\n{CHOICES}\n", single.trim());
    if values.get("branch").is_none() {
        let _ = writeln!(out, "{BRANCH}");
    }
    for (key, hint) in SINGLE {
        if values.get(key).is_none() {
            let _ = writeln!(out, "{hint}");
        }
    }
    for (name, about, lines) in SECTIONS {
        let mut own = parts.iter().filter(|p| p.0 == name).peekable();
        if own.peek().is_none() {
            let _ = writeln!(out, "{about}{}", example(name, lines));
        }
        for (at, (_, text)) in own.enumerate() {
            // Whoever wrote a comment of their own keeps it alone.
            let about = if at == 0 && is_header(text) {
                about
            } else {
                ""
            };
            let _ = writeln!(out, "{about}{text}");
        }
    }
    out += NAMES;
    let known = |name: &str| name.is_empty() || SECTIONS.iter().any(|s| s.0 == name);
    for (_, text) in parts.iter().filter(|p| !known(p.0)) {
        let _ = write!(out, "\n{text}");
    }
    if !rest.is_empty() {
        let _ = write!(out, "\n{rest}\n");
    }
    if raw.contains("\r\n") {
        out = out.replace('\n', "\r\n");
    }
    // A text over several lines can look like a section. Then it stays as it was.
    (hooks::parse(".toml", &out).ok()? == values).then_some(out)
}

/// Replaces the values of one section, or takes it out if there are none.
pub fn section(raw: &str, name: &str, body: &str) -> String {
    let about = SECTIONS.iter().find(|s| s.0 == name);
    let (about, lines) = about.map_or(("", ""), |s| (s.1, s.2));
    let arranged = raw.contains(CHOICES) && raw.contains(NAMES);
    let hint = format!("{about}{}", example(name, lines));
    let new = match (body.is_empty(), arranged) {
        (false, _) => format!("{about}[{name}]\n{body}"),
        (true, true) => hint.clone(),
        (true, false) => String::new(),
    };
    if arranged && raw.contains(&hint) {
        return raw.replacen(&hint, &new, 1);
    }
    let all: Vec<_> = raw.lines().collect();
    if let Some(at) = all
        .iter()
        .position(|l| is_header(l) && l.trim() == format!("[{name}]"))
    {
        let mut end = at + 1;
        for (n, line) in all.iter().enumerate().skip(at + 1) {
            if is_header(line) {
                break;
            }
            if is_value(line) {
                end = n + 1;
            }
        }
        let own = at > 0 && all[at - 1] == about.trim_end();
        let before = all[..at - usize::from(own)].join("\n");
        let after = all[end..].join("\n");
        let parts = [before.trim_end(), new.trim_end(), after.trim_matches('\n')];
        let parts: Vec<_> = parts.into_iter().filter(|p| !p.is_empty()).collect();
        return parts.join("\n\n") + "\n";
    }
    match raw.split_once(NAMES) {
        _ if body.is_empty() => raw.to_owned(),
        Some((before, after)) if arranged => format!("{before}{new}\n{NAMES}{after}"),
        _ => format!("{}\n\n{new}", raw.trim_end()),
    }
}

/// Says at the top that the notes have branches of their own.
pub fn own_branches(raw: &str, prefix: &str) -> String {
    let new = format!(
        "# Notes live on the branches {prefix}/notes and {prefix}/rules. undercar sync fetches them.\nbranch = {prefix:?}\n"
    );
    match raw.contains(BRANCH) {
        true => raw.replacen(BRANCH, &new, 1),
        false => new + raw,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codes::Config;

    const OLD: &str = "# Mine.\nname = \"o/a\"\nproduct = \"XX\"\n\n[systems]\n01 = \"x\"\n\n\
        [components]\n01-01-01 = { name = \"a\", holds = \"b\" }\n\n# Quiet.\n[log]\nshare = \"origin\"\n\n\
        [tools]\nchecks = [\n  \"make\", # fast\n]\n\n# The end.\n";

    #[test]
    fn choices_come_first_and_nothing_gets_lost() {
        let new = arrange(OLD).unwrap();
        let places = [
            "# Mine.\nname",
            CHOICES,
            "# approve =",
            "# [hooks]",
            "# Quiet.\n[log]\nshare = \"origin\"\n",
            "`undercar upgrade`.\n[tools]\nchecks = [\n  \"make\", # fast\n]\n",
            NAMES,
            "[systems]",
            "[components]",
            "# The end.",
        ];
        let at: Vec<_> = places.iter().map(|p| new.find(p).expect(p)).collect();
        assert!(at.is_sorted(), "{new}");
        assert_eq!(arrange(&new), None);
        // A text that looks like a section.
        let odd = format!("{OLD}[tags]\na = \"\"\"\n[log]\nb\"\"\"\n[hooks]\ntask = false\n");
        if let Some(new) = arrange(&odd) {
            let values = |raw: &str| hooks::parse(".toml", raw).unwrap();
            assert_eq!(values(&odd), values(&new));
        }
    }

    #[test]
    fn every_example_can_be_switched_on() {
        let new = new("\"o/a\"", "XX", "undercar");
        assert!(Config::parse(&new).unwrap().unknown.is_empty());
        let on: String = new
            .lines()
            .map(|l| match l.strip_prefix("# ") {
                Some(l) if l.starts_with('[') || l.split(' ').nth(1) == Some("=") => l,
                _ => l,
            })
            .map(|l| format!("{l}\n"))
            .collect();
        let all = Config::parse(&on).unwrap();
        assert!(all.unknown.is_empty(), "{:?}", all.unknown);
        assert!(all.share.is_some() && all.task && all.file_open && all.finish);
        assert_eq!(
            (all.sync.len(), all.related.len(), all.reports.len()),
            (4, 1, 1)
        );
        assert!(all.tools.contains_key("checks") && all.skills.contains_key("bug"));
        assert!(all.components.contains_key("01-01-01"));
        // The usual values are the real ones.
        let usual = Config::parse(&new).unwrap();
        for path in [
            "040-a", "210-a", "220-a", "230-a", "510-a", "520-a", "530-a",
        ] {
            let path = format!("00-common/XX-00-00-00-{}-001-a.md", &path[..3]);
            assert_eq!(all.needs_yes(&path), usual.needs_yes(&path), "{path}");
        }
    }

    #[test]
    fn a_section_is_put_in_its_place_and_taken_out_again() {
        let first = new("\"o/a\"", "XX", "undercar");
        let on = section(&first, "hooks", "task = false\n");
        assert!(!on.contains("# [hooks]") && on.find("[hooks]") < on.find(NAMES));
        assert!(!Config::parse(&on).unwrap().task);
        assert_eq!(section(&on, "hooks", "task = false\n"), on);
        assert_eq!(section(&on, "hooks", ""), first);
        // An older file, where another section with a comment follows.
        let old = "name = \"o/a\"\n\n[tools]\na = [\"b\"]\n\n# Kept.\n[log]\nshare = \"origin\"\n";
        assert_eq!(
            section(old, "tools", ""),
            "name = \"o/a\"\n\n# Kept.\n[log]\nshare = \"origin\"\n"
        );
        let branch = own_branches(&first, "undercar");
        assert!(!branch.contains(BRANCH));
        assert!(Config::parse(&branch).unwrap().branch.is_some());
    }
}
