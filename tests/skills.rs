//! The general skills: each one is short, fits any agent and repository, and says where it is from.
use serde::Deserialize;
use std::{collections::BTreeMap, fs, path::Path};

/// Kinds of task that a skill can be for.
const TASKS: [&str; 15] = [
    "understand",
    "idea",
    "plan",
    "feature",
    "bug",
    "refactor",
    "speed",
    "interface",
    "test",
    "review",
    "release",
    "docs",
    "continue",
    "improve",
    "setup",
];
/// What Undercar can show with a skill about the files of the task.
const CONTEXT: [&str; 8] = [
    "rules",
    "changes",
    "others",
    "unfinished",
    "findings",
    "failures",
    "runbooks",
    "questions",
];
/// Names that tie a text to one client, model, host or person's setup.
const FOREIGN: [&str; 14] = [
    "undercar",
    "claude",
    "codex",
    "cursor",
    "copilot",
    "gemini",
    "openai",
    "anthropic",
    "gpt",
    "opus",
    "sonnet",
    "github",
    "subagent",
    "slash command",
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Head {
    name: String,
    description: String,
    /// The specification of skills allows only text here.
    metadata: BTreeMap<String, String>,
}

/// The file's name, its header and its text.
fn all() -> Vec<(String, Head, String)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/templates/skills");
    let mut all = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let text = fs::read_to_string(&path).unwrap();
        let mut parts = text.splitn(3, "---\n");
        assert_eq!(parts.next(), Some(""), "{path:?} starts with its header");
        let head = serde_saphyr::from_str(parts.next().unwrap());
        let head = head.unwrap_or_else(|e| panic!("{path:?}: {e}"));
        let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
        all.push((name, head, parts.next().unwrap().to_owned()));
    }
    assert!(!all.is_empty());
    all
}

fn list<'a>(head: &'a Head, field: &str) -> Vec<&'a str> {
    let text = head.metadata.get(field).map_or("", String::as_str);
    let parts = text.split(',').map(str::trim);
    parts.filter(|s| !s.is_empty()).collect()
}

#[test]
fn a_header_uses_only_words_that_undercar_knows() {
    let all = all();
    for (file, head, _) in &all {
        assert_eq!(&head.name, file);
        // A task and a skill with one name could not be told apart in the command.
        assert!(!TASKS.contains(&file.as_str()), "{file} is a kind of task");
        assert!(head.description.len() <= 120, "{file}: description");
        for field in head.metadata.keys() {
            let known = ["tasks", "context", "next", "files", "sources"].contains(&field.as_str());
            assert!(known, "{file}: {field}");
        }
        let tasks = list(head, "tasks");
        assert!(!tasks.is_empty(), "{file} is for no task");
        for task in tasks {
            assert!(TASKS.contains(&task), "{file}: task {task}");
        }
        for word in list(head, "context") {
            assert!(CONTEXT.contains(&word), "{file}: context {word}");
        }
        for next in list(head, "next") {
            let there = all.iter().any(|(name, ..)| name == next);
            assert!(there && next != file, "{file}: next {next}");
        }
    }
}

#[test]
fn a_source_is_pinned_to_one_commit() {
    for (file, head, _) in all() {
        let sources = list(&head, "sources");
        assert!(!sources.is_empty(), "{file} names no source");
        for source in sources {
            // https://github.com/OWNER/REPOSITORY/blob/COMMIT/PATH
            let parts: Vec<_> = source.splitn(8, '/').collect();
            let one = parts.len() == 8 && parts[5] == "blob";
            let plain = !source.contains(char::is_whitespace);
            assert!(one && plain, "{file}: {source}");
            let commit = parts[6];
            let hex = commit.bytes().all(|b| b.is_ascii_hexdigit());
            assert!(commit.len() == 40 && hex, "{file}: {source}");
        }
    }
}

#[test]
fn a_text_is_short_and_fits_any_agent() {
    for (file, head, text) in all() {
        let words = text.split_whitespace().count();
        assert!(words <= 350, "{file} has {words} words");
        let last = text.trim_end().rsplit("\n\n").next().unwrap();
        let done = ["You are done when ", "You have taken over when "];
        let says = done.iter().any(|d| last.starts_with(d));
        assert!(says, "{file} doesn't end with when it is done");
        let said = format!("{} {text}", head.description).to_lowercase();
        for word in FOREIGN {
            assert!(!said.contains(word), "{file} names {word}");
        }
    }
}
