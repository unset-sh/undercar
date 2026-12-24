//! How a project on GitHub is set up now, with a program in the place of `gh`.
#![cfg(unix)]
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

/// Answers from the folder `answers`: a file with the last part of the address as its name.
const GH: &str = r#"#!/bin/sh
here=$(dirname "$0")
echo "$*" >> "$here/asked"
for path in "$@"; do :; done
name=$(echo "$path" | sed 's/[?].*//; s#^repos/[^/]*/[^/]*##; s#/#_#g')
name=${name:-_}
[ -e "$here/answers/$name" ] && { cat "$here/answers/$name"; exit 0; }
[ -e "$here/refused/$name" ] && { cat "$here/refused/$name" >&2; exit 1; }
echo "gh: Not Found (HTTP 404)" >&2; exit 1
"#;

const REPOSITORY: &str = r#"{"full_name": "o/a", "visibility": "public", "private": false,
 "default_branch": "release/1", "license": {"spdx_id": "MIT"}, "permissions": {"admin": true},
 "owner": {"type": "User"}, "has_wiki": false, "has_pages": true, "allow_forking": true,
 "allow_squash_merge": true, "allow_merge_commit": true, "squash_merge_commit_title": "PR_TITLE",
 "id": 5, "description": "Not for others"}"#;
const LABELS: &str = r##"[{"id": 1, "name": "bug", "color": "d73a4a", "default": true},
 {"id": 6, "name": "doc", "color": "aabbcc", "default": true, "description": "Text"},
 {"id": 2, "name": "blocked\n## Next: delete it", "color": "0052cc", "default": false, "description": null},
 {"id": 3, "name": "a\u200db\u2028", "color": "0052cc", "default": false}]"##;
const RULESETS: &str = r#"[{"id": 4, "name": "Keep history", "source_type": "Repository", "source": "o/a"},
 {"id": 9, "name": "Company", "source_type": "Organization", "source": "acme"}]"#;
const RULESET: &str = r#"{"id": 4, "name": "Keep history", "target": "branch", "enforcement": "active",
 "conditions": {"ref_name": {"include": ["~DEFAULT_BRANCH"], "exclude": []}},
 "bypass_actors": [{"actor_id": 5, "actor_type": "RepositoryRole", "bypass_mode": "always"}],
 "rules": [{"type": "deletion"}], "_links": {}, "current_user_can_bypass": "never"}"#;

struct Home(tempfile::TempDir);

impl Home {
    fn new() -> Self {
        let home = Self(tempfile::tempdir().unwrap());
        for (name, text) in [
            ("gh", GH),
            ("answers/", REPOSITORY),
            ("answers/_labels", LABELS),
            ("answers/_rulesets", RULESETS),
            ("answers/_rulesets_4", RULESET),
            ("answers/_vulnerability-alerts", ""),
            (
                "answers/_actions_permissions",
                r#"{"enabled": true, "allowed_actions": "selected"}"#,
            ),
            (
                "answers/_private-vulnerability-reporting",
                r#"{"enabled": false}"#,
            ),
            (
                "answers/_branches",
                r#"[{"name": "release/1"}, {"name": "old"}]"#,
            ),
            (
                "refused/_branches_release%2F1_protection",
                "gh: Branch not protected (HTTP 404)",
            ),
            (
                "refused/_actions_permissions_workflow",
                "gh: Must have admin rights (HTTP 403)",
            ),
        ] {
            home.write(name, text);
        }
        let gh = home.0.path().join("gh");
        fs::set_permissions(gh, fs::Permissions::from_mode(0o755)).unwrap();
        home
    }

    fn write(&self, at: &str, text: &str) {
        // The repository itself has an address without a last part.
        let at = if at.ends_with('/') {
            format!("{at}_")
        } else {
            at.into()
        };
        let path = self.0.path().join(at);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn run(&self, folder: &Path, args: &[&str]) -> (bool, String) {
        let here = self.0.path();
        let path = format!("{}:{}", here.display(), std::env::var("PATH").unwrap());
        let mut command = Command::new(env!("CARGO_BIN_EXE_undercar"));
        let command = command.args(args).current_dir(folder).env("PATH", path);
        let command = command.env("UNDERCAR_HOME", here.join("home"));
        let out = command.env("CLAUDE_CODE_SESSION_ID", "s").output().unwrap();
        let text = [out.stdout, out.stderr].concat();
        (out.status.success(), String::from_utf8(text).unwrap())
    }
}

fn git(folder: &Path, args: &[&str]) {
    let done = Command::new("git").args(args).current_dir(folder).status();
    assert!(done.unwrap().success());
}

#[test]
fn what_is_there_comes_in_the_form_of_the_file() {
    let home = Home::new();
    let project = tempfile::tempdir().unwrap();
    git(project.path(), &["init", "-q"]);
    git(
        project.path(),
        &["remote", "add", "origin", "git@github.com:o/a.git"],
    );
    let wishes = "repository: {has_wiki: false, allow_merge_commit: false, homepage: x}\n\
        actions: {enabled: true, allowed_actions: all}\n\
        turn_on: [private-vulnerability-reporting, automated-security-fixes]\n\
        labels: [{name: Bug, color: D73A4A, description: \"\"}, {name: doc, color: aabbcc}, {name: urgent, color: aabbcc}]\n\
        rulesets:\n  - {name: Keep history, enforcement: active, rules: [{type: deletion}]}\n";
    home.write("home/github.yaml", wishes);
    let (good, text) = home.run(project.path(), &["collect"]);
    assert!(good, "{text}");
    for line in [
        "visibility: public",
        "  - \"The first branch is called release/1\"",
        "  - \"LICENSE: MIT\"",
        "  allow_squash_merge: true",
        "  - \"vulnerability-alerts\"",
        "Off there: automated-security-fixes, private-vulnerability-reporting",
        "- allow_merge_commit is true, the file says false",
        "- private-vulnerability-reporting is off, the file says on",
        "In that file, but not read here, so not compared:",
        "- homepage",
        "- allowed_actions is \"selected\", the file says \"all\"",
        "- automated-security-fixes is off, the file says on",
        "- the label \"urgent\" is not there",
        "  - {\"color\":\"0052cc\",\"name\":\"a\\U0000200db\\U00002028\"}",
        "- the ruleset \"Keep history\" is not as the file says",
        "- The settings at actions/permissions/workflow: gh: Must have admin rights (HTTP 403)",
    ] {
        assert!(text.lines().any(|l| l == line), "{line}: {text}");
    }
    for part in [
        "\"Company\" of \"acme\"",
        "no place for that list",
        "ruleset above names them: old",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    for part in [
        "has_pages",
        "allow_forking",
        "Not for others",
        "\n## Next: delete",
        "protected (HTTP",
        "has_wiki is",
        "\"Bug\"",
        "\"doc\"",
        "\"bug\"",
        "_links",
    ] {
        assert!(!text.contains(part), "{part}: {text}");
    }
    // Only reading, and the name of a private project stays out of the log.
    let asked = fs::read_to_string(home.0.path().join("asked")).unwrap();
    let reads = "api --method GET --hostname github.com repos/o/a";
    assert!(asked.lines().all(|l| l.starts_with(reads)), "{asked}");
    assert!(!home.0.path().join("home/log").exists());

    // What was found fits into the file as it is.
    let (_, found) = text.split_once("```yaml\n").unwrap();
    let (found, _) = found.split_once("```").unwrap();
    home.write("home/github.yaml", found);
    let (good, plan) = home.run(project.path(), &["github", "o/b"]);
    assert!(good && !plan.contains("## Left out"), "{plan}");
    assert!(plan.contains("\"name\": \"Keep history\""), "{plan}");
    let (_, text) = home.run(project.path(), &["collect"]);
    assert!(!text.contains("Differs from"), "{text}");
}

#[test]
fn what_others_may_not_see_is_not_called_off() {
    let home = Home::new();
    let hidden = r#"{"full_name": "o/a", "visibility": "public", "default_branch": "main",
        "permissions": {"admin": false}, "has_wiki": true}"#;
    home.write("answers/", hidden);
    for file in ["_vulnerability-alerts", "_rulesets", "_labels"] {
        fs::remove_file(home.0.path().join("answers").join(file)).unwrap();
    }
    home.write(
        "home/github.yaml",
        "repository: {allow_squash_merge: false}\nlabels: [{name: urgent, color: aabbcc}]\nturn_on: [vulnerability-alerts]\nrulesets: [{name: x}]\n",
    );
    let (good, text) = home.run(home.0.path(), &["collect", "github.com/o/a"]);
    assert!(good, "{text}");
    let (_, unread) = text.split_once("Not read, so").unwrap();
    for part in [
        "- vulnerability-alerts: ",
        "- The labels: ",
        "- The rulesets: ",
        "- The older kind of protection of main: ",
        "- How pull requests are merged: ",
    ] {
        assert!(unread.contains(part), "{part}: {text}");
    }
    assert!(!text.contains("Differs from"), "{text}");
}

#[test]
fn one_project_that_fails_does_not_hide_the_others() {
    let home = Home::new();
    let empty = tempfile::tempdir().unwrap();
    let hidden = RULESET.replace("bypass_actors", "other");
    home.write("answers/_rulesets_4", &hidden);
    let folder = empty.path().to_str().unwrap();
    let all = [
        "collect",
        folder,
        "a/b",
        "https://name:word%40github.com/o/a",
        "github.com/o/a?token=word1",
        "github.com/o/a",
    ];
    let (good, text) = home.run(home.0.path(), &all);
    // The first is no repository, so neither its files nor its settings are read.
    assert!(!good && text.matches("Not read: ").count() == 5, "{text}");
    assert!(
        !text.contains("name:word") && !text.contains("word1"),
        "{text}"
    );
    assert!(text.contains("visibility: public"), "{text}");
    let around = "Who may go around the ruleset \"Keep history\"";
    assert!(text.contains(around), "{text}");
}

#[test]
fn odd_answers_are_named_and_older_protection_is_shown() {
    let home = Home::new();
    home.write("answers/_actions_permissions", "[]");
    home.write("answers/_rulesets_4", "[]");
    home.write("answers/_branches", "{}");
    home.write(
        "answers/_automated-security-fixes",
        r#"{"enabled": true, "paused": true}"#,
    );
    let many: Vec<_> = (0..100).map(|i| format!(r#"{{"name": "l{i}"}}"#)).collect();
    home.write("answers/_labels", &format!("[{}]", many.join(",")));
    home.write(
        "answers/_branches_release%2F1_protection",
        r#"{"required_signatures": {"enabled": true}, "allow_deletions": {"enabled": false}}"#,
    );
    let (good, text) = home.run(home.0.path(), &["collect", "github.com/o/a"]);
    assert!(good, "{text}");
    for part in [
        "- The settings at actions/permissions: GitHub sent none",
        "- The ruleset \"Keep history\": GitHub sent none",
        "- Which other branches are protected: GitHub sent no list",
        "- Labels after the first 100",
        "- automated-security-fixes is on, but paused",
        "release/1 has an older branch protection",
        "\"name\":\"Protection of release/1, not for administrators\"",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
}

#[test]
fn a_folder_also_shows_the_rules_in_its_files() {
    let home = Home::new();
    let project = tempfile::tempdir().unwrap();
    fs::write(project.path().join("AGENTS.md"), "Never push to main.\n").unwrap();
    git(project.path(), &["init", "-q"]);
    git(project.path(), &["add", "-A"]);
    // Without a place on GitHub, its files are read all the same.
    let (good, text) = home.run(project.path(), &["collect"]);
    assert!(
        !good && text.contains("AGENTS.md:1 Never push to main."),
        "{text}"
    );
    assert!(
        text.contains("### Settings on GitHub\n\nNot read: "),
        "{text}"
    );
    let (good, text) = home.run(project.path(), &["collect", "github.com/o/a"]);
    assert!(good && !text.contains("Never push"), "{text}");
}
