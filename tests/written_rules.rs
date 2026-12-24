//! Finding the rules that stand in a project: which lines, from which files, and what is not read.
use std::{fs, path::Path, process::Command};
use undercar::written_rules::find;

fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let path = folder.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    git(folder.path(), &["init", "-q"]);
    git(folder.path(), &["add", "-A"]);
    folder
}

fn git(folder: &Path, args: &[&str]) {
    let done = Command::new("git").args(args).current_dir(folder).output();
    assert!(done.unwrap().status.success());
}

/// The lines under one heading.
fn part<'a>(text: &'a str, title: &str) -> &'a str {
    let start = text.find(&format!("## {title}\n"));
    let rest = start.map_or("", |at| &text[at + 3..]);
    rest.split("\n## ").next().unwrap()
}

#[test]
fn a_line_is_quoted_with_its_place_and_kind() {
    let folder = project(&[(
        "AGENTS.md",
        "# Shop\n\nUse two spaces.\n\n- Ask before you\n  push anything. Names are short.\n- Before a pull request, run `make test`.\n- Never start more than 2 helpers at the same time.\n- Never call `session.commit()` here.\n\n```\nNever push from an example.\n```\n\n## Limits\n\n- **Ask first**\n  - Large changes.\n- **Never**\n  - Use destructive git operations unless asked.\n\n### Allowed\n\nRead every file.\n",
    )]);
    let text = find(folder.path()).unwrap();
    let limits = part(&text, "May be a limit for agents");
    for line in [
        "- AGENTS.md:5 Ask before you push anything.\n",
        "- AGENTS.md:18 [Ask first] Large changes.\n",
        // Without the line above it, this would say the opposite.
        "- AGENTS.md:20 [Never] Use destructive git operations unless asked.\n",
        "- AGENTS.md:24 [Allowed] Read every file.\n",
    ] {
        assert!(limits.contains(line), "{line}{text}");
    }
    let finished = part(&text, "May say when work is finished");
    assert!(finished.contains("AGENTS.md:7 Before a pull request, run make test."));
    let computer = part(&text, "May be about the load on the computer");
    assert!(computer.contains("AGENTS.md:8 Never start more than 2"));
    for other in ["two spaces", "Names are short", "session.commit", "example"] {
        assert!(!text.contains(other), "{other}: {text}");
    }
}

#[test]
fn what_a_client_may_do_is_kept_apart() {
    let folder = project(&[
        (
            ".claude/settings.json",
            "{\n \"env\": {\"API_KEY\": \"hunter2hunter2\"},\n \"permissions\": {\n  \"allow\": [\n   \"Bash(git push:*)\",\n   \"Bash(curl -u me:hunter2 nas)\"],\n  \"deny\": [\"Bash(git push:*)\"],\n  \"defaultMode\": \"bypassPermissions\"\n },\n \"hooks\": {\"Stop\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"make check\"}]}]}\n}\n",
        ),
        (
            ".codex/config.toml",
            "approval_policy = \"never\"\nsandbox_mode = \"read-only\"\n",
        ),
        (
            ".pre-commit-config.yaml",
            "repos:\n- repo: local\n  hooks:\n  - id: lint\n  # - id: gone\n",
        ),
        ("sub/.claude/settings.json", "{ \"API_KEY\": hunter2"),
    ]);
    let text = find(folder.path()).unwrap();
    let allows = part(&text, "Settings that allow more");
    assert!(allows.contains("Don't draft them"), "{text}");
    for line in [
        ".claude/settings.json:5 allow: Bash(git push:*)",
        ".claude/settings.json:8 defaultMode: bypassPermissions",
        ".codex/config.toml:1 approval_policy: never",
    ] {
        assert!(allows.contains(line), "{line}: {text}");
    }
    let strict = part(&text, "Settings that refuse or ask");
    assert!(strict.contains(".claude/settings.json:7 deny: Bash(git push:*)"));
    assert!(strict.contains(".codex/config.toml:2 sandbox_mode: read-only"));
    let runs = part(&text, "Runs by itself");
    assert!(runs.contains(".claude/settings.json:10 Stop: make check"));
    assert!(runs.contains("1 check before a commit or push: lint\n"));
    assert!(text.contains("sub/.claude/settings.json: not valid"));
    assert!(!text.contains("hunter2"), "{text}");
}

#[test]
fn it_follows_what_a_file_includes_and_says_what_it_did_not_read() {
    let folder = project(&[
        (
            "CLAUDE.md",
            "@docs/rules.md\n@~/private.md\nAsk @someone.\n",
        ),
        ("docs/rules.md", "Never force-push.\n"),
        ("docs/other.md", "Never merge.\n"),
        ("node_modules/a/AGENTS.md", "Never merge.\n"),
        (".husky/pre-push", "make test\n"),
        ("gone/AGENTS.md", "Never merge.\n"),
    ]);
    fs::remove_file(folder.path().join("gone/AGENTS.md")).unwrap();
    fs::write(folder.path().join("CLAUDE.local.md"), "Never merge.\n").unwrap();
    // A folder that was replaced by a link must not open a file elsewhere.
    #[cfg(unix)]
    {
        let elsewhere = tempfile::tempdir().unwrap();
        fs::write(elsewhere.path().join("AGENTS.md"), "Never merge.\n").unwrap();
        fs::create_dir(folder.path().join("linked")).unwrap();
        fs::write(folder.path().join("linked/AGENTS.md"), "x").unwrap();
        git(folder.path(), &["add", "linked"]);
        fs::remove_dir_all(folder.path().join("linked")).unwrap();
        let link = folder.path().join("linked");
        std::os::unix::fs::symlink(elsewhere.path(), link).unwrap();
        let text = find(folder.path()).unwrap();
        assert!(text.contains("linked/AGENTS.md: leads out of the project"));
        assert!(!text.contains("Never merge"), "{text}");
    }
    let text = find(folder.path()).unwrap();
    for line in [
        "docs/rules.md (instructions for agents, 1 line, included by CLAUDE.md:1)",
        "- docs/rules.md:1 Never force-push.",
        "CLAUDE.md:2 includes ~/private.md, which Git doesn't track",
        "samples: node_modules/a/AGENTS.md\n",
        "doesn't read: .husky/pre-push\n",
        "gone/AGENTS.md: not on disk",
        "such as CLAUDE.local.md",
    ] {
        assert!(text.contains(line), "{line}: {text}");
    }
    assert!(!text.contains("Never merge"), "{text}");
}

#[test]
fn a_long_file_names_the_lines_that_it_does_not_quote() {
    let folder = project(&[("AGENTS.md", &"- Never push here.\n".repeat(23))]);
    let text = find(folder.path()).unwrap();
    assert!(
        text.contains("AGENTS.md, not quoted, lines 21, 22, 23\n"),
        "{text}"
    );
    let empty = find(project(&[("a.txt", "Never push.\n")]).path()).unwrap();
    assert!(empty.contains("No file with instructions"), "{empty}");
}
