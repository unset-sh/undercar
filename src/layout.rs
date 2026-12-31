//! The order of `.undercar.toml`: what a person can choose comes first, each with a line on what
//! it does, and the long list of names after it. Only comments and the order differ, so every
//! version of Undercar reads it.
use crate::hooks;
use std::fmt::Write as _;

const HEAD: &str =
    "# Undercar's settings for this repository. They hold for everyone who works in it.\n";
/// A line that begins like one of these shows that a file has this order. The rest of the line can
/// get other words later.
const MARKS: [&str; 2] = ["# ===== WHAT YOU CAN CHOOSE", "# ===== NAMES"];
const CHOICES: &str = "# ===== WHAT YOU CAN CHOOSE. A line with # in front only shows an example or the usual value =====\n";
const NAMES: &str = "# ===== NAMES. Run `undercar codes --write` after a change. Notes use them, so they rarely change =====\n";
const BRANCH: &str = "# Notes are in the same branch as the code. `undercar branch` gives them branches of their own.\n";
/// Choices without a section. TOML wants them before the first one.
const SINGLE: [(&str, &str, &str); 4] = [
    (
        "branch",
        "# Notes live on branches of their own. `undercar sync` fetches them.\n",
        BRANCH,
    ),
    (
        "approve",
        "# Types of notes that change only with a person's yes. Only used if notes have their own branches.\n",
        "# approve = [\"040\", \"210\", \"220\", \"230\", \"510\", \"520\"]\n",
    ),
    (
        "related",
        "# Other repositories that are worth connecting. It only suggests them.\n",
        "# related = [\"owner/repository\"]\n",
    ),
    (
        "reports",
        "# Reports of tests and other tools that lie elsewhere than usual.\n",
        "# reports = [\"build/coverage.lcov\"]\n",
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

fn is_comment(line: &str) -> bool {
    line.trim_start().starts_with('#')
}

fn is_arranged(raw: &str) -> bool {
    raw.lines().any(|l| MARKS.iter().any(|m| l.starts_with(m)))
}

/// Works on lines that end in `\n`, and gives back the line ends that the file had.
fn in_lf<T>(raw: &str, edit: impl FnOnce(&str) -> T, back: impl FnOnce(T, bool) -> T) -> T {
    let windows = raw.contains("\r\n");
    back(edit(&raw.replace("\r\n", "\n")), windows)
}

fn ends(text: String, windows: bool) -> String {
    match windows {
        true => text.replace('\n', "\r\n"),
        false => text,
    }
}

/// The settings above the first section, each with its name and the comments before it, and what
/// follows them.
fn singles(raw: &str) -> (Vec<(String, String)>, String) {
    let mut all = Vec::new();
    let mut text = String::new();
    let mut lines = raw.split_inclusive('\n').peekable();
    while let Some(line) = lines.next_if(|l| !is_header(l) || text.lines().any(is_value)) {
        text += line;
        // A list over several lines can be read only once it is whole.
        if is_value(line)
            && let Ok(one) = text.parse::<toml_edit::DocumentMut>()
            && let Some((name, _)) = one.iter().next()
        {
            all.push((name.to_owned(), text.trim().to_owned() + "\n"));
            text.clear();
        }
    }
    // An example of a setting works only above the first section, so it stays there. What stands
    // right before the section belongs to it, and an example of a section to the names.
    let section = |l: &str| l.trim_start_matches(['#', ' ', '\t']).starts_with('[');
    let stays = match lines.peek() {
        Some(_) => text.rfind("\n\n").map_or(0, |at| at + 2),
        None => text.len(),
    };
    let above = text[..stays].trim();
    if let Some((_, last)) = all.last_mut()
        && !above.is_empty()
        && !above.lines().any(section)
    {
        let gap = if text.starts_with('\n') { "\n" } else { "" };
        let _ = writeln!(last, "{gap}{above}");
        text.drain(..stays);
    }
    (all, text + &lines.collect::<String>())
}

/// The sections, each with the comments that belong to it, and what follows the last one. A
/// comment belongs to what comes right after it, or else to what stands right before it.
fn sections(raw: &str) -> (Vec<(&str, String)>, String) {
    let lines: Vec<_> = raw.lines().collect();
    let mut parts = Vec::new();
    let (mut name, mut start) = ("", 0);
    for (at, line) in lines.iter().enumerate() {
        if is_header(line) {
            name = section_name(line);
        }
        let next = lines[at + 1..].iter().find(|l| is_value(l));
        if is_value(line) && next.is_none_or(|l| is_header(l)) {
            let below = lines[at + 1..].iter().take_while(|l| is_comment(l)).count();
            let end = match lines.get(at + 1 + below) {
                Some(line) if is_header(line) => at + 1,
                _ => at + 1 + below,
            };
            parts.push((name, lines[start..end].join("\n").trim().to_owned() + "\n"));
            start = end;
        }
    }
    (parts, lines[start..].join("\n").trim().to_owned())
}

/// The file in this order, with everything that it said. `None` if it has the order already, or
/// if it can't be sorted without a change in meaning.
pub fn arrange(raw: &str) -> Option<String> {
    in_lf(raw, sorted, |new, windows| Some(ends(new?, windows)))
}

fn sorted(raw: &str) -> Option<String> {
    if is_arranged(raw) {
        return None;
    }
    let values = hooks::parse(".toml", raw).ok()?;
    // Undercar's own examples would otherwise go with whatever section follows them.
    let text = raw.replacen(OLD_HEAD, "", 1).replacen(SYSTEMS, "", 1);
    let (single, below) = singles(&text);
    let (parts, rest) = sections(&below);
    let choice =
        |name: &str| SINGLE.iter().any(|s| s.0 == name) || SECTIONS.iter().any(|s| s.0 == name);
    // Whoever wrote a comment of their own keeps it alone.
    let explained = |about: &str, text: &str| match is_comment(text) {
        true => text.to_owned(),
        false => format!("{about}{text}"),
    };

    let mut out = format!("{HEAD}\n");
    for (_, text) in single.iter().filter(|s| !choice(&s.0)) {
        out += text;
    }
    let _ = writeln!(out, "\n{CHOICES}");
    for (name, about, hint) in SINGLE {
        let own = single.iter().find(|s| s.0 == name);
        let text = match own {
            Some((_, text)) => explained(about, text),
            None if name == "branch" => hint.to_owned(),
            None => format!("{about}{hint}"),
        };
        let _ = writeln!(out, "{text}");
    }
    // A section can also be written as `hooks.task = false`, which has to stand before the others.
    for (name, about, _) in SECTIONS {
        let mut own = single.iter().filter(|s| s.0 == name).map(|s| &s.1);
        if let Some(first) = own.next() {
            let more: String = own.map(String::as_str).collect();
            let _ = writeln!(out, "{}{more}", explained(about, first));
        }
    }
    for (name, about, lines) in SECTIONS {
        let mut own = parts.iter().filter(|p| p.0 == name).map(|p| &p.1);
        if let Some(first) = own.next() {
            let _ = writeln!(out, "{}", explained(about, first));
            own.for_each(|text| out = format!("{out}{text}\n"));
        } else if values.get(name).is_none() {
            let _ = writeln!(out, "{about}{}", example(name, lines));
        }
    }
    out += NAMES;
    for (_, text) in parts.iter().filter(|p| !choice(p.0)) {
        let _ = write!(out, "\n{text}");
    }
    if raw.contains(SYSTEMS) {
        let _ = write!(out, "\n{SYSTEMS}");
    }
    if !rest.is_empty() {
        let _ = write!(out, "\n{rest}\n");
    }
    // A text over several lines can look like a section. Then it stays as it was.
    (hooks::parse(".toml", &out).ok()? == values).then_some(out)
}

/// Replaces the values of one section, or takes it out if there are none.
pub fn section(raw: &str, name: &str, body: &str) -> String {
    in_lf(raw, |raw| replaced(raw, name, body), ends)
}

fn replaced(raw: &str, name: &str, body: &str) -> String {
    let about = SECTIONS.iter().find(|s| s.0 == name);
    let (about, lines) = about.map_or(("", ""), |s| (s.1, s.2));
    let arranged = is_arranged(raw);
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
    let here = |l: &&str| is_header(l) && section_name(l) == name;
    if let Some(at) = all.iter().position(here) {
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
        // A comment of a person right above it stays there, in place of the usual one.
        let theirs = !own && !body.is_empty() && at > 0 && is_comment(all[at - 1]);
        let (gap, new) = match theirs {
            true => ("\n", new.strip_prefix(about).unwrap_or(&new)),
            false => ("\n\n", new.as_str()),
        };
        let mut out = before.trim_end().to_owned();
        for (gap, part) in [(gap, new.trim_end()), ("\n\n", after.trim_matches('\n'))] {
            if !part.is_empty() {
                let gap = if out.is_empty() { "" } else { gap };
                let _ = write!(out, "{gap}{part}");
            }
        }
        return out + "\n";
    }
    // Written as `hooks.task = false`. TOML would refuse a second place for the same section.
    let (single, _) = singles(raw);
    if single.iter().any(|s| s.0 == name) {
        let mut rest = raw.to_owned();
        for (_, text) in single.iter().filter(|s| s.0 == name) {
            let from = text.lines().take_while(|l| !is_value(l));
            let from: usize = from.map(|l| l.len() + 1).sum();
            let (comments, values) = text.split_at(from);
            // Comments below the value stay, as those above it do.
            let below = values.lines().rev().take_while(|l| !is_value(l));
            let below: usize = below.map(|l| l.len() + 1).sum();
            let values = &values[..values.len() - below];
            let own = comments.ends_with(about) && !about.is_empty();
            let all = if own {
                format!("{about}{values}")
            } else {
                values.to_owned()
            };
            rest = rest.replacen(&all, "", 1);
        }
        return replaced(&rest, name, body);
    }
    if body.is_empty() {
        return raw.to_owned();
    }
    let names = all.iter().position(|l| l.starts_with(MARKS[1]));
    match names {
        Some(at) => format!(
            "{}\n\n{new}\n{}\n",
            all[..at].join("\n").trim_end(),
            all[at..].join("\n")
        ),
        None => format!("{}\n\n{new}", raw.trim_end()),
    }
}

/// Says at the top that the notes have branches of their own.
pub fn own_branches(raw: &str, prefix: &str) -> String {
    let new = format!(
        "# Notes live on the branches {prefix}/notes and {prefix}/rules. undercar sync fetches them.\nbranch = {prefix:?}\n"
    );
    let put = |raw: &str| match raw.contains(BRANCH) {
        true => raw.replacen(BRANCH, &new, 1),
        false => format!("{new}{raw}"),
    };
    in_lf(raw, put, ends)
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
    fn a_file_is_sorted_once_whatever_it_looks_like() {
        let old = format!(
            "{OLD_HEAD}name = \"o/a\"\nproduct = \"XX\"\nrelated = [\n  \"x/y\",\n]\nlog.share = \"origin\"\n\n\
             {SYSTEMS}\n[hooks]\ntask = false\n# finish = false\n\n[tags]\na = \"b\"\n# c = \"d\"\n\n[sync]\nlogs = \"off\"\n"
        );
        let new = arrange(&old).unwrap();
        let names = new.find(NAMES).unwrap();
        for text in [
            "suggests them.\nrelated = [\n  \"x/y\",\n]\n",
            "each computer.\nlog.share",
            "[hooks]\ntask = false\n# finish = false\n",
        ] {
            assert!(new.find(text).expect(text) < names, "{new}");
        }
        assert!(
            new.find(SYSTEMS) > Some(names) && !new.contains("# [log]"),
            "{new}"
        );
        assert!(new.contains("[tags]\na = \"b\"\n# c = \"d\"\n"), "{new}");
        // An example of a setting has to stay above the sections.
        let early = "name = \"o/a\"\nproduct = \"XX\"\n# related = [\"a/b\"]\n\n# reports = [\"c\"]\n\n# Mine.\n[tags]\na = \"b\"\n\n[hooks]\ntask = false\n";
        let early = arrange(early).unwrap();
        let on = early.replace("# related = [\"a/b\"]", "related = [\"a/b\"]");
        let on = on.replace("# reports = [\"c\"]", "reports = [\"c\"]");
        let on = Config::parse(&on).unwrap();
        assert_eq!((on.related.len(), on.reports.len()), (1, 1));
        assert!(early.contains("\n\n# Mine.\n[tags]\n"), "{early}");
        // A setting with a dot goes, and what stands around it stays in order.
        let dotted = "name = \"o/a\"\nproduct = \"XX\"\nhooks.task = false\n# Ann.\nlog.share = \"origin\"\n";
        let dotted = arrange(dotted).unwrap();
        let text = section(&dotted, "hooks", "finish = false\n");
        let places = [
            CHOICES,
            "# Ann.\nlog.share",
            "[hooks]\nfinish = false\n",
            NAMES,
        ];
        let at: Vec<_> = places.iter().map(|p| text.find(p).expect(p)).collect();
        assert!(at.is_sorted() && !text.contains("hooks.task"), "{text}");
        assert!(text.contains("\n\n# Other repositories"), "{text}");
        // With the line ends of Windows it is the same.
        let windows = |text: &str| text.replace('\n', "\r\n");
        assert_eq!(arrange(&windows(&old)).unwrap(), windows(&new));
        assert_eq!(arrange(&windows(&new)), None);
        for name in ["tools", "log"] {
            let body = if name == "log" {
                "share = \"origin\"\n"
            } else {
                "checks = [\"a\"]\n"
            };
            let changed = section(&new, name, body);
            assert!(Config::parse(&changed).is_ok(), "{changed}");
            assert_eq!(section(&windows(&new), name, body), windows(&changed));
            assert!(changed.find(&format!("[{name}]\n")) < changed.find(NAMES));
        }
        // One of the two lines is enough to know it.
        assert_eq!(arrange(&new.replace(NAMES, "")), None);
        assert_eq!(arrange(&new.replace(CHOICES, "")), None);
        // However its header is written.
        let odd = "name = \"o/a\"\nproduct = \"XX\"\n\n# Quiet.\n[ hooks ] # here\ntask = false\n";
        let text = section(odd, "hooks", "finish = false\n");
        assert!(
            text.ends_with("\n\n# Quiet.\n[hooks]\nfinish = false\n"),
            "{text}"
        );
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
