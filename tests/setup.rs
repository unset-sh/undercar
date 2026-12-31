//! `init`, `remove`, `archive` and `restore`: what they add, take out and refuse.
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    process::{Command, Output},
};

struct Repo(tempfile::TempDir);

/// Every file and empty folder, except Git's own.
fn tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut all = BTreeMap::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_str()
                .unwrap()
                .to_owned();
            if name == ".git" {
                continue;
            }
            match path.is_dir() {
                true => {
                    all.insert(name + "/", Vec::new());
                    folders.push(path);
                }
                false => {
                    all.insert(name, fs::read(path).unwrap());
                }
            }
        }
    }
    all
}

impl Repo {
    fn new(files: &[(&str, &str)]) -> Self {
        let repo = Self(tempfile::tempdir().unwrap());
        repo.git(&["init", "--quiet"]);
        repo.git(&[
            "remote",
            "add",
            "origin",
            "https://github.com/org/water-works.git",
        ]);
        repo.write("README.md", "# Water\n");
        for (path, text) in files {
            repo.write(path, text);
        }
        repo.commit();
        repo
    }

    fn write(&self, at: &str, text: &str) {
        let path = self.0.path().join(at);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, at: &str) -> String {
        fs::read_to_string(self.0.path().join(at)).unwrap()
    }

    fn git(&self, args: &[&str]) -> String {
        let user = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        let sign = ["-c", "commit.gpgsign=false"];
        let mut git = Command::new("git");
        git.current_dir(self.0.path());
        let out = git.args(user).args(sign).args(args).output().unwrap();
        assert!(out.status.success(), "{args:?}");
        String::from_utf8(out.stdout).unwrap()
    }

    fn commit(&self) {
        self.git(&["add", "."]);
        self.git(&["commit", "--quiet", "--allow-empty", "-m", "x"]);
    }

    fn run(&self, args: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_undercar"));
        command.env("GIT_AUTHOR_NAME", "t");
        command.current_dir(self.0.path());
        command.env("UNDERCAR_HOME", self.0.path().join(".git/home"));
        command.args(args).output().unwrap()
    }

    fn good(&self, args: &[&str]) -> String {
        let out = self.run(args);
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{args:?}: {error}");
        String::from_utf8(out.stdout).unwrap()
    }

    fn error(&self, args: &[&str]) -> String {
        let before = self.tree();
        let out = self.run(args);
        assert!(!out.status.success(), "{args:?}");
        assert!(
            before == self.tree(),
            "{args:?} failed and still changed something"
        );
        String::from_utf8(out.stderr).unwrap()
    }

    fn tree(&self) -> BTreeMap<String, Vec<u8>> {
        tree(self.0.path())
    }

    /// Creates a note and returns its code and path.
    fn note(&self, title: &str) -> (String, String) {
        let out = self.good(&["new", "00-00-00", "design", title]);
        let (code, path) = out.trim().split_once(' ').unwrap();
        (code.to_owned(), path.to_owned())
    }
}

const SETTINGS: [(&str, &str); 3] = [
    ("AGENTS.md", "# Rules\n\nBe kind.\n"),
    ("CLAUDE.md", "Read AGENTS.md.\n"),
    (
        ".claude/settings.json",
        "{\n  \"hooks\": {\n    \"Stop\": [\n      { \"hooks\": [] }\n    ]\n  }\n}\n",
    ),
];

/// What a person is offered after the first setup.
const EXPLORE: &str = "undercar skill explore-repository";

#[test]
fn init_and_remove_leave_no_trace() {
    for files in [&[][..], &SETTINGS[..]] {
        let repo = Repo::new(files);
        let before = repo.tree();
        let preview = repo.good(&["init"]);
        assert!(
            preview.contains("create .undercar.toml") && preview.contains("Nothing has changed")
        );
        assert!(before == repo.tree(), "a preview must not write");

        let out = repo.good(&["init", "--yes"]);
        assert_eq!(out.matches(EXPLORE).count(), 1, "{out}");
        assert!(
            repo.read(".undercar.toml")
                .contains("name = \"org/water-works\"\nproduct = \"WW\"")
        );
        assert!(repo.read("AGENTS.md").contains("`undercar links PATH`"));
        assert!(repo.read("CLAUDE.md").contains("\n@AGENTS.md\n"));
        for path in [".claude/settings.json", ".codex/hooks.json"] {
            let json: serde_json::Value = serde_json::from_str(&repo.read(path)).unwrap();
            let command = json["hooks"]["PreToolUse"][0]["hooks"][0]["command"].as_str();
            assert!(command.unwrap().contains("undercar hook"), "{path}");
        }
        for (path, text) in files.iter().filter(|(p, _)| !p.ends_with("json")) {
            assert!(repo.read(path).contains(text.trim()), "{path}");
        }
        assert!(repo.good(&["check"]).contains("omitted: none"));

        assert!(repo.error(&["init", "--yes"]).contains("already set up"));
        let after = repo.tree();
        repo.good(&["remove"]);
        assert!(after == repo.tree(), "a preview must not write");
        repo.good(&["remove", "--yes"]);
        assert!(before == repo.tree());
        assert!(repo.error(&["remove", "--yes"]).contains("not set up"));
    }
}

/// The commands that Undercar adds to the general text must work right after the first setup.
#[test]
fn what_an_exploration_saves_can_be_written() {
    let repo = Repo::new(&[]);
    repo.good(&["init", "--yes", "--folder", "docs/notes"]);
    let skill = repo.good(&["skill", "explore-repository"]);
    for (words, component, kind) in [
        ("undercar new 00-03-00 runbook", "00-03-00", "runbook"),
        ("undercar new COMPONENT question", "00-00-00", "question"),
    ] {
        assert!(skill.contains(words), "{skill}");
        let title = "Why does the pump test fail?";
        let out = repo.good(&["new", component, kind, title, "--name", "pump-test"]);
        assert!(out.contains("docs/notes/00-common/WW-"), "{out}");
    }
}

#[test]
fn notes_stay_and_a_later_init_continues_with_them() {
    let repo = Repo::new(&[]);
    repo.good(&["init", "--yes"]);
    let config = repo.read(".undercar.toml")
        + "[systems]\n01 = \"pumps\"\n[components]\n01-01-01 = { name = \"Pump\", holds = \"moving water\" }\n";
    repo.write(".undercar.toml", &config);
    repo.good(&["codes", "--write"]);
    let (code, path) = repo.note("Why is the pump slow?");
    let full = repo.tree();
    let out = repo.good(&["remove", "--yes"]);
    assert!(out.contains("1 note file stays"), "{out}");
    assert!(repo.tree().contains_key(&path) && !repo.tree().contains_key(".undercar.toml"));
    assert!(
        repo.error(&["init", "--product", "ZZ"])
            .contains("already holds")
    );
    let out = repo.good(&["init", "--yes"]);
    // Whoever keeps notes here already knows the repository.
    assert!(!out.contains(EXPLORE), "{out}");
    assert!(full == repo.tree());
    assert_eq!(code, "WW-00-00-00-040-001");
    assert_eq!(repo.note("And the valve?").0, "WW-00-00-00-040-002");
}

#[test]
fn notes_are_deleted_only_when_git_has_them() {
    let repo = Repo::new(&[]);
    let before = repo.tree();
    repo.good(&["init", "--yes"]);
    let (_, path) = repo.note("Why is the pump slow?");
    let error = repo.error(&["remove", "--notes", "--yes"]);
    assert!(
        error.contains("not committed, such as undercar/00-common/WW"),
        "{error}"
    );
    repo.commit();
    repo.write(&path, &(repo.read(&path) + "more\n"));
    assert!(
        repo.error(&["remove", "--notes", "--yes"])
            .contains("not committed")
    );
    repo.commit();
    // A file that is no note is not Undercar's to delete.
    repo.write("undercar/mine.txt", "x\n");
    repo.write("README.md", &format!("# Water\n\n[why]({path})\n"));
    let out = repo.good(&["remove", "--notes", "--yes"]);
    assert!(out.contains("link to 1 of these notes"), "{out}");
    assert_eq!(repo.read("undercar/mine.txt"), "x\n");
    fs::remove_dir_all(repo.0.path().join("undercar")).unwrap();
    repo.write("README.md", "# Water\n");
    assert!(before == repo.tree());
}

#[test]
fn init_does_not_guess_or_overwrite() {
    let repo = Repo::new(&[("undercar/main.py", "x = 1\n")]);
    assert!(repo.error(&["init", "--yes"]).contains("--folder"));
    repo.good(&[
        "init",
        "--yes",
        "--folder",
        "docs/notes",
        "--client",
        "codex",
    ]);
    assert!(repo.read("docs/notes/CODES.md").contains("# Codes"));
    assert!(!repo.tree().contains_key(".claude/settings.json"));
    assert!(repo.read(".codex/hooks.json").contains("undercar hook"));

    let edited = Repo::new(&[]);
    edited.good(&["init", "--yes"]);
    let hooks = edited.read(".codex/hooks.json").replace("20", "60");
    edited.write(".codex/hooks.json", &hooks);
    let out = edited.good(&["remove", "--yes"]);
    assert!(out.contains("from .codex/hooks.json by hand"), "{out}");
    assert_eq!(edited.read(".codex/hooks.json"), hooks);

    let repo = Repo::new(&[]);
    assert!(
        repo.error(&["init", "--product", "q"])
            .contains("two capital letters")
    );
}

#[cfg(unix)]
#[test]
fn links_between_the_instruction_files_are_respected() {
    use std::os::unix::fs::symlink;
    let repo = Repo::new(&[("AGENTS.md", "# Rules\n")]);
    symlink("AGENTS.md", repo.0.path().join("CLAUDE.md")).unwrap();
    repo.good(&["init", "--yes"]);
    assert_eq!(repo.read("CLAUDE.md").matches("undercar:start").count(), 1);
    let whole = repo.read("AGENTS.md");
    assert!(repo.good(&["upgrade"]).contains("already up to date"));
    repo.write("AGENTS.md", &whole.replace("undercar links", "old text"));
    repo.good(&["upgrade", "--yes"]);
    assert_eq!(repo.read("AGENTS.md"), whole);
    repo.good(&["remove", "--yes"]);
    assert_eq!(repo.read("CLAUDE.md"), "# Rules\n");

    let outside = tempfile::NamedTempFile::new().unwrap();
    let repo = Repo::new(&[]);
    symlink(outside.path(), repo.0.path().join("AGENTS.md")).unwrap();
    assert!(
        repo.error(&["init", "--yes"])
            .contains("outside this repository")
    );
}

#[test]
fn an_archived_note_leaves_search_and_comes_back_the_same() {
    let repo = Repo::new(&[]);
    repo.good(&["init", "--yes"]);
    let (code, path) = repo.note("Why is the impeller slow?");
    let (_, near) = repo.note("Which pump is it?");
    let file = |path: &str| path.rsplit('/').next().unwrap().to_owned();
    let data = path.replace(".md", ".csv");
    repo.write(&data, "1\n");
    let links = format!("[n]({}) [d]({})\n", file(&near), file(&data));
    repo.write(&path, &(repo.read(&path) + &links));
    let other = format!("[t]({}) [d]({})\n", file(&path), file(&data));
    let text = repo
        .read(&near)
        .replacen("---\n\n#", &format!("files: [{path}]\n---\n\n#"), 1);
    repo.write(&near, &(text + &other));
    let before = repo.tree();
    let out = repo.good(&["archive", &code, "--reason", "We \"sold\" it: gone"]);
    assert!(out.contains("is now archived"), "{out}");
    let away = format!("undercar/archive/{}", file(&path));
    let folder = near.rsplit('/').nth(1).unwrap();
    let links = format!("[n](../{folder}/{}) [d]({})\n", file(&near), file(&data));
    assert!(repo.read(&away).ends_with(&links), "{}", repo.read(&away));
    // Links with the old place still lead to it.
    repo.good(&["check"]);
    let out = repo.good(&["links", &code]);
    assert!(out.contains(&near), "{out}");
    let out = repo.good(&["search", "impeller"]);
    assert!(
        !out.contains("Why is the impeller") && out.contains("from archived"),
        "{out}"
    );
    assert!(repo.good(&["read", &code]).contains("[archived]"));
    assert!(repo.error(&["archive", &code]).contains("already archived"));
    let (gone, _) = repo.note("Which pipe is it?");
    repo.good(&["archive", &gone]);
    let out = repo.good(&["move", &gone, "00-02-00"]);
    assert!(out.contains("to undercar/archive/"), "{out}");
    let moved = out.split(" to ").last().unwrap().trim();
    fs::remove_file(repo.0.path().join(moved)).unwrap();
    repo.good(&["restore", &code]);
    assert_eq!(repo.tree(), before);
    assert!(repo.error(&["restore", &code]).contains("not put away"));
}

#[test]
fn upgrade_replaces_only_the_old_section() {
    let repo = Repo::new(&SETTINGS);
    assert!(repo.error(&["upgrade", "--yes"]).contains("undercar init"));
    repo.good(&["init", "--yes"]);
    let new = repo.tree();
    let same = repo.good(&["upgrade", "--yes"]);
    assert_eq!(same, "This setup is already up to date.\n");
    let agents = repo.read("AGENTS.md");
    let old = agents.replace("undercar links", "undercar nothing");
    assert_ne!(old, agents);
    repo.write("AGENTS.md", &old);
    repo.write("undercar/CODES.md", "old\n");
    let status = repo.good(&["status"]);
    assert!(
        status.contains("missing current instructions in AGENTS.md"),
        "{status}"
    );
    assert!(
        status.contains("missing current list of topics"),
        "{status}"
    );
    let out = repo.good(&["upgrade"]);
    assert!(
        out.contains("  - - **If nothing from") && out.contains("run `undercar nothing"),
        "{out}"
    );
    assert_eq!(repo.read("AGENTS.md"), old);
    repo.good(&["upgrade", "--yes"]);
    assert!(new == repo.tree());

    // A template that someone changed stays, and one that is missing comes back.
    let (mine, gone) = (
        "undercar/templates/520-decision.md",
        "undercar/templates/110-runbook.md",
    );
    let template = repo.read(gone);
    repo.write(mine, "mine");
    fs::remove_file(repo.0.path().join(gone)).unwrap();
    repo.good(&["upgrade", "--yes"]);
    assert_eq!(
        (repo.read(mine), repo.read(gone)),
        ("mine".into(), template)
    );

    // A person took the section out, so it stays out.
    repo.write("AGENTS.md", SETTINGS[0].1);
    repo.good(&["upgrade", "--yes"]);
    assert_eq!(repo.read("AGENTS.md"), SETTINGS[0].1);
}

#[test]
fn upgrade_adds_a_hook_that_is_new() {
    let repo = Repo::new(&[]);
    repo.good(&["init", "--yes"]);
    let path = ".claude/settings.json";
    let new: serde_json::Value = serde_json::from_str(&repo.read(path)).unwrap();
    // As an earlier version wrote it.
    let mut old = new.clone();
    let events = old["hooks"].as_object_mut().unwrap();
    events.retain(|name, _| name == "PreToolUse");
    repo.write(path, &serde_json::to_string_pretty(&old).unwrap());
    repo.good(&["upgrade", "--yes"]);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&repo.read(path)).unwrap(),
        new
    );
    assert_eq!(new["hooks"].as_object().unwrap().len(), 5);
    // Who took the hooks out keeps them out.
    repo.write(path, "{}\n");
    repo.good(&["upgrade", "--yes"]);
    assert_eq!(repo.read(path), "{}\n");
}

/// What the hook for a session start prints where no program named undercar is on the PATH.
#[cfg(unix)]
fn start(repo: &Repo, source: &str) -> String {
    use std::{io::Write, process::Stdio};
    let hooks: serde_json::Value =
        serde_json::from_str(&repo.read(".claude/settings.json")).unwrap();
    let line = hooks["hooks"]["SessionStart"][0]["hooks"][0]["command"].as_str();
    let bin = tempfile::tempdir().unwrap();
    for name in ["git", "grep"] {
        let path = std::env::var_os("PATH").unwrap();
        let mut all = std::env::split_paths(&path).map(|p| p.join(name));
        let real = all.find(|p| p.is_file()).unwrap();
        std::os::unix::fs::symlink(real, bin.path().join(name)).unwrap();
    }
    let mut command = Command::new("/bin/sh");
    command.args(["-c", line.unwrap()]).env("PATH", bin.path());
    command.current_dir(repo.0.path()).stdin(Stdio::piped());
    let mut child = command.stdout(Stdio::piped()).spawn().unwrap();
    let input = format!("{{\"hook_event_name\":\"SessionStart\",\"source\":\"{source}\"}}");
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input.as_bytes()).unwrap();
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap()
}

#[cfg(unix)]
#[test]
fn a_session_without_undercar_says_so_once() {
    let repo = Repo::new(&[]);
    repo.good(&["init", "--yes"]);
    let text = start(&repo, "startup");
    let said: serde_json::Value = serde_json::from_str(&text).expect(&text);
    let person = said["systemMessage"].as_str().unwrap();
    assert!(person.contains("cargo install"), "{person}");
    let agent = &said["hookSpecificOutput"]["additionalContext"];
    assert!(agent.as_str().unwrap().contains("AGENTS.md"), "{agent}");
    // Not again after the history was shortened.
    assert_eq!(start(&repo, "compact"), "");
    // Who does not want Undercar is left alone.
    repo.git(&["config", "undercar.notice", "false"]);
    assert_eq!(start(&repo, "startup"), "");
}

/// The hook for a session start as earlier versions wrote it.
const OLD: &str = "{ \"matcher\": \"^compact$\", \"hooks\": [{ \"type\": \"command\", \"command\": \"if command -v undercar >/dev/null; then undercar hook; fi\", \"timeout\": 20 }] }";

#[test]
fn upgrade_and_remove_know_the_start_hook_of_earlier_versions() {
    let repo = Repo::new(&[]);
    repo.good(&["init", "--yes"]);
    for path in [".claude/settings.json", ".codex/hooks.json"] {
        let new = repo.read(path);
        let at = new.find("{ \"matcher\": \"^(startup").expect(&new);
        let end = at + new[at..].find('\n').unwrap();
        repo.write(path, &format!("{}{OLD}{}", &new[..at], &new[end..]));
        assert!(
            repo.good(&["status"])
                .contains(&format!("in {path}, run undercar upgrade"))
        );
        repo.good(&["upgrade", "--yes"]);
        assert_eq!(repo.read(path), new);
        repo.write(path, &format!("{}{OLD}{}", &new[..at], &new[end..]));
    }
    repo.good(&["remove", "--yes"]);
    assert!(
        !repo
            .tree()
            .iter()
            .any(|f| format!("{f:?}").contains("undercar hook"))
    );
}

#[test]
fn an_upgrade_puts_the_choices_of_older_settings_first() {
    let repo = Repo::new(&[]);
    repo.good(&["init", "--yes"]);
    assert!(repo.good(&["upgrade"]).contains("already up to date"));
    let old = "name = \"org/water-works\"\nproduct = \"WW\"\nnotes = \"undercar\"\n\n[tags]\nsafety = \"what can hurt someone\"\n\n# Too loud.\n[hooks]\ntask = false\n";
    repo.write(".undercar.toml", old);
    repo.good(&["codes", "--write"]);
    let preview = repo.good(&["upgrade"]);
    assert!(preview.contains("only the order"), "{preview}");
    assert_eq!(repo.read(".undercar.toml"), old);
    repo.good(&["upgrade", "--yes"]);
    let new = repo.read(".undercar.toml");
    assert!(new.find("# Too loud.\n[hooks]\ntask = false\n") < new.find("[tags]\nsafety"));
    assert!(repo.good(&["upgrade"]).contains("already up to date"));
}

#[test]
fn an_upgrade_can_renew_one_hook_and_take_out_another() {
    let repo = Repo::new(&[]);
    repo.good(&["init", "--yes"]);
    let path = ".claude/settings.json";
    let config = repo.read(".undercar.toml");
    repo.write(
        ".undercar.toml",
        &format!("{config}\n[hooks]\nfinish = false\nfile_open = false\n"),
    );
    let text = repo.read(path);
    let at = text.find("{ \"matcher\": \"^(startup").unwrap();
    let end = at + text[at..].find('\n').unwrap();
    repo.write(path, &format!("{}{OLD}{}", &text[..at], &text[end..]));
    repo.good(&["upgrade", "--yes"]);
    let now = repo.read(path);
    assert!(now.contains("^(startup|compact)$"), "{now}");
    assert!(
        !now.contains("\"Stop\"") && !now.contains("PreToolUse"),
        "{now}"
    );
    assert!(repo.good(&["upgrade", "--yes"]).contains("up to date"));
}

#[test]
fn status_answers_in_every_state() {
    let repo = Repo::new(&[]);
    let before = repo.tree();
    let out = repo.good(&["status"]);
    assert!(out.contains("missing settings. Run undercar init"), "{out}");
    assert!(out.contains("no other repository is connected"), "{out}");
    assert!(before == repo.tree());
    repo.good(&["init", "--yes"]);
    let out = repo.good(&["status"]);
    for part in [
        "settings in",
        "list of topics",
        "instructions in",
        "CLAUDE.md loads",
        "hooks for Claude Code",
        "hooks for Codex",
    ] {
        assert!(out.contains(&format!("ok      {part}")), "{part}: {out}");
    }
    let settings = fs::read_to_string(repo.0.path().join(".undercar.toml")).unwrap();
    repo.write(".undercar.toml", &format!("aprove = []\n{settings}"));
    let out = repo.good(&["status"]);
    assert!(out.contains("missing a setting called aprove"), "{out}");
    repo.good(&["status"]);
    let git = fs::read_to_string(repo.0.path().join(".git/config")).unwrap();
    repo.write(
        ".git/config",
        &format!("{git}[undercar \"sync\"]\n\tgithub = of\n"),
    );
    let out = repo.good(&["status"]);
    assert!(out.contains("undercar.sync.github must be"), "{out}");
    repo.write(".git/config", &git);
    repo.write(".undercar.toml", "product = 1\n");
    let out = repo.good(&["status"]);
    assert!(
        out.contains("missing readable settings: .undercar.toml needs product"),
        "{out}"
    );
    assert!(out.contains("cannot be listed"), "{out}");
}

type Files = &'static [(&'static str, &'static str)];
#[cfg(unix)]
#[test]
fn an_old_git_works_where_it_has_nothing_to_fetch() {
    use std::os::unix::fs::PermissionsExt;
    let repo = Repo::new(&[]);
    repo.good(&["init", "--yes"]);
    let path = std::env::var_os("PATH").unwrap();
    let real = std::env::split_paths(&path).map(|p| p.join("git"));
    let real = real.into_iter().find(|p| p.is_file()).unwrap();
    let bin = tempfile::tempdir().unwrap();
    let git = bin.path().join("git");
    let old = format!(
        "#!/bin/sh\nif [ \"$1\" = --no-lazy-fetch ]; then echo \"unknown option: $1\" >&2; exit 129; fi\nexec '{}' \"$@\"\n",
        real.display()
    );
    fs::write(&git, old).unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    let ask = |title: &str| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_undercar"));
        command.current_dir(repo.0.path()).env("PATH", bin.path());
        let out = command.args(["new", "00-00-00", "design", title, "--by", "t"]);
        let out = out.output().unwrap();
        String::from_utf8([out.stdout, out.stderr].concat()).unwrap()
    };
    let text = ask("Why is the pump slow?");
    assert!(text.contains("pump-slow.md"), "{text}");
    // In a partial clone, reading a missing object would use the network.
    repo.git(&["config", "remote.origin.promisor", "true"]);
    let error = ask("Why is the pump loud?");
    assert!(error.contains("needs Git 2.45"), "{error}");
}

const RUST: &str = "[package]\nname = \"a\"\n";

#[test]
fn tools_fit_what_the_repository_holds() {
    const CLIPPY: &str = "run: cargo clippy\n";
    const NODE: &str = r#"{"devDependencies": {"typescript": "5", "vitest": "5"}}"#;
    let cases: [(Files, &[&str]); 21] = [
        (
            &[("Cargo.toml", RUST)],
            &["cargo check --tests", "cargo test"],
        ),
        (
            &[
                ("Cargo.toml", "[workspace]\nmembers = [\"a\"]\n"),
                (".github/workflows/ci.yml", CLIPPY),
            ],
            &[
                "cargo clippy --workspace --all-targets",
                "cargo test -p PACKAGE",
            ],
        ),
        (
            &[("package.json", NODE), ("tsconfig.json", "{}")],
            &[
                "npx --no-install tsc --noEmit",
                "npx --no-install vitest related --run FILES",
            ],
        ),
        (
            &[("web/package.json", NODE), ("web/pnpm-lock.yaml", "a: 1\n")],
            &["(cd web && pnpm exec vitest related --run FILES)"],
        ),
        (
            &[(
                "pyproject.toml",
                "[tool.mypy]\nfiles = [\"src\"]\n[tool.pytest]\n",
            )],
            &["mypy", "pytest -q"],
        ),
        (
            &[("go.mod", "module x\n")],
            &["go vet ./...", "go test ./..."],
        ),
        (
            &[("package.json", r#"{"scripts": {"test": "node --test"}}"#)],
            &["npm test"],
        ),
        // Bun has tests of its own, which are not the script.
        (
            &[
                ("package.json", r#"{"scripts": {"test": "bun all.ts"}}"#),
                ("bun.lock", "{}"),
            ],
            &["bun run test"],
        ),
        // One command for everything replaces the guesses about the same language.
        (
            &[
                (
                    "package.json",
                    r#"{"scripts": {"test": "x", "check": "tsc && bun run test"}}"#,
                ),
                ("bun.lock", "{}"),
                ("deploy/go.mod", "module x\n"),
            ],
            &[
                "bun run check",
                "(cd deploy && go vet ./...)",
                "(cd deploy && go test ./...)",
            ],
        ),
        // A folder of tests is no run of them.
        (
            &[(
                "package.json",
                r#"{"scripts": {"test": "x", "check": "eslint src tests"}}"#,
            )],
            &["npm test"],
        ),
        // Not this script either, although its name starts with `test`.
        (
            &[(
                "package.json",
                r#"{"scripts": {"test": "x", "test:types": "tsc", "check": "npm run test:types"}}"#,
            )],
            &["npm test"],
        ),
        (
            &[(
                "package.json",
                r#"{"scripts": {"test:all": "jest", "check": "turbo run lint test"}}"#,
            )],
            &["npm run check"],
        ),
        (
            &[(
                "package.json",
                r#"{"scripts": {"test:all": "jest", "check": "CI=1 vitest run"}}"#,
            )],
            &["npm run check"],
        ),
        (
            &[(
                "package.json",
                r#"{"scripts": {"test:all": "jest", "check": "pnpm -r test"}}"#,
            )],
            &["npm run check"],
        ),
        (
            &[(
                "package.json",
                r#"{"scripts": {"test:all": "jest", "check": "npm run test:all"}}"#,
            )],
            &["npm run check"],
        ),
        // This one runs no tests.
        (
            &[(
                "package.json",
                r#"{"scripts": {"test": "x", "check": "svelte-check"}}"#,
            )],
            &["npm test"],
        ),
        (
            &[
                (
                    "package.json",
                    r#"{"scripts": {"test": "echo 'not from the root' && exit 1"}}"#,
                ),
                ("bun.lock", "{}"),
            ],
            &[],
        ),
        (
            &[(
                "package.json",
                r#"{"scripts": {"test": "echo \"no test specified\" && exit 0"}}"#,
            )],
            &[],
        ),
        // What `npm init` writes always fails.
        (
            &[(
                "package.json",
                r#"{"scripts": {"test": "echo \"Error: no test specified\" && exit 1"}}"#,
            )],
            &[],
        ),
        // In a Python repository, npm would test only a side part.
        (
            &[
                ("package.json", r#"{"scripts": {"test": "grunt test"}}"#),
                ("pyproject.toml", "[project]\n"),
                ("app.py", "x = 1\n"),
            ],
            &["python"],
        ),
        (&[], &[]),
    ];
    for (files, want) in cases {
        let repo = Repo::new(files);
        repo.good(&["init", "--yes"]);
        let text = repo.good(&["tools"]);
        let found = text.lines().filter_map(|l| l.strip_prefix("  "));
        let found = found.filter(|l| !l.contains("is not installed"));
        let found: Vec<_> = found.map(|l| l.split("   [").next().unwrap()).collect();
        assert_eq!(found, want, "{text}");
        if want.is_empty() {
            let error = repo.error(&["tools", "checks", "--yes"]);
            assert!(error.contains("does not fit"), "{error}");
        }
    }
}

/// A guess leaves out what only the repository's own commands say.
#[test]
fn checks_come_from_what_the_repository_runs_itself() {
    const MANY: &str = "[workspace]\nmembers = [\"a\"]\n";
    const CI: &str = ".github/workflows/ci.yml";
    let steps = |lines: &[&str]| {
        let steps: String = lines.iter().map(|l| format!("      - {l}\n")).collect();
        format!("on: [push, pull_request]\njobs:\n  a:\n    steps:\n{steps}")
    };
    let all = "cargo clippy --locked --workspace --all-features --all-targets -- -D warnings";
    let strict = steps(&[
        "uses: actions/checkout@v5",
        "run: cargo fmt --all --check",
        "run: cargo clippy -p a -- -D warnings",
        "run: cargo clippy --workspace",
        &format!("run: {all}"),
        "run: cargo nextest run --workspace --exclude b --all-features",
        "run: cargo test --workspace --doc",
        "run: cargo test --workspace one_name",
    ]);
    // None of these runs for each change, anywhere and as it is written.
    let odd = steps(&[
        "run: cargo clippy ${{ matrix.args }} -- -D warnings",
        "run: cargo +nightly clippy --all-features",
        "{run: cargo clippy --all-features, if: runner.os == 'x'}",
        "run: cargo clippy --fix",
        "{run: cargo clippy --all-features, working-directory: other}",
        "run: |\n          for d in a b; do\n            cargo clippy --all-features\n          done",
        "run: cargo test --no-run",
    ]);
    let release = strict.replace("[push, pull_request]", "{push: {tags: ['v*']}}");
    let python = steps(&[
        "run: uv run pytest tests/one",
        "run: uv run pytest -n auto tests",
        "run: uv run pytest --cov-report=xml",
        "run: uv run ruff format --check .",
        "run: uv run mypy --version",
        "run: uv run mypy --strict src",
    ]);
    let go = steps(&[
        "run: go test -race ./...",
        "run: go test ./... -coverprofile=c.out",
    ]);
    let node = r#"{"scripts": {"lint": "eslint .", "types": "tsc -p . --noEmit", "fix": "eslint --fix"}, "devDependencies": {"typescript": "5"}}"#;
    let guide = "Before a change:\n\n- `cargo clippy --all-targets -- -D warnings` finds mistakes.\n\n```sh\n$ cargo test --all-features  # all\n```\n";
    let own = "<!-- undercar:start -->\n\n`cargo test --release`\n\n<!-- undercar:end -->\n";
    let gitlab = "test:\n  script:\n    - cargo test --all-features\n";
    #[rustfmt::skip]
    #[allow(clippy::type_complexity)]
    let cases: [(&[(&str, &str)], &[&str]); 9] = [
        (&[("Cargo.toml", MANY), (CI, &strict)], &[
            "cargo fmt --all --check   [as in .github/workflows/ci.yml]",
            &format!("{all}   [as in .github/workflows/ci.yml]"),
            "cargo nextest run --all-features -p PACKAGE   [as in .github/workflows/ci.yml]",
            "cargo test --workspace --doc   [as in .github/workflows/ci.yml]",
        ]),
        (&[("Cargo.toml", RUST), (CI, &odd)], &["cargo clippy --all-targets", "cargo test"]),
        (&[("Cargo.toml", RUST), (CI, &release)], &["cargo clippy --all-targets", "cargo test"]),
        (&[("Cargo.toml", RUST), ("CONTRIBUTING.md", guide), ("AGENTS.md", own)], &[
            "cargo clippy --all-targets -- -D warnings   [as in CONTRIBUTING.md]",
            "cargo test --all-features   [as in CONTRIBUTING.md]",
        ]),
        (&[("Cargo.toml", RUST), (".gitlab-ci.yml", gitlab)], &[
            "cargo check --tests", "cargo test --all-features   [as in .gitlab-ci.yml]",
        ]),
        (&[("pyproject.toml", "[tool.pytest]\n"), ("src/a.py", ""), ("tests/test_a.py", ""), (CI, &python)], &[
            "uv run ruff format --check .   [as in .github/workflows/ci.yml]",
            "uv run mypy --strict src   [as in .github/workflows/ci.yml]",
            "uv run pytest -n auto tests   [as in .github/workflows/ci.yml]",
        ]),
        (&[("go.mod", "module x\n"), (CI, &go), ("Makefile", "lint:\n\t@golangci-lint run\n")], &[
            "golangci-lint run   [as in Makefile]",
            "go test -race ./...   [as in .github/workflows/ci.yml]",
        ]),
        (&[("package.json", node), ("tsconfig.json", "{}"), (CI, &steps(&["run: npm run lint", "run: npm run fix", "run: npm run types"]))], &[
            "npm run lint   [as in .github/workflows/ci.yml]",
            "npm run types   [as in .github/workflows/ci.yml]",
        ]),
        (&[("rs/Cargo.toml", RUST), (CI, &steps(&["run: cd rs && cargo test --all-features"]))], &[
            "(cd rs && cargo check --tests)",
            "(cd rs && cargo test --all-features)   [as in .github/workflows/ci.yml]",
        ]),
    ];
    for (files, want) in cases {
        let repo = Repo::new(files);
        // Text of an earlier setup is no source, and `init` would refuse it.
        let mark = repo.0.path().join("AGENTS.md");
        let old = fs::read_to_string(&mark).ok();
        let _ = fs::remove_file(&mark);
        repo.good(&["init", "--yes"]);
        if let Some(old) = old {
            repo.write("AGENTS.md", &old);
        }
        let text = repo.good(&["tools"]);
        let found = text.lines().filter_map(|l| l.strip_prefix("  "));
        let found = found.filter(|l| !l.contains("is not installed") && l.contains(' '));
        assert_eq!(found.collect::<Vec<_>>(), want, "{text}");
    }
    let repo = Repo::new(&[("Cargo.toml", RUST), (CI, &strict)]);
    repo.good(&["init", "--yes"]);
    assert!(!repo.good(&["tools", "checks"]).contains("guesses"));
    let repo = Repo::new(&[("Cargo.toml", RUST)]);
    repo.good(&["init", "--yes"]);
    let said = repo.good(&["tools", "checks"]);
    assert!(
        said.contains("so they are guesses: cargo check --tests, cargo test."),
        "{said}"
    );
}

#[test]
fn a_check_is_only_taken_over_whole_and_harmless() {
    const CI: &str = ".github/workflows/ci.yml";
    let node = r#"{"scripts": {"full": "npm run clean && tsc --noEmit", "clean": "rm -rf out", "types": "tsc -p .", "lint": "rm -rf dist && eslint . && npm publish", "ok": "eslint . && tsc --noEmit"}}"#;
    let files = |more: &[(&str, &str)]| {
        let mut all = vec![
            ("Cargo.toml", RUST),
            ("go.mod", "module x\n"),
            ("package.json", node),
            ("tsconfig.json", "{}"),
            ("pyproject.toml", "[tool.pytest]\n"),
            ("app/a.py", ""),
            ("app/b.py", ""),
            ("tests/test_a.py", ""),
            ("web/a.ts", ""),
        ];
        all.extend(more);
        Repo::new(&all)
    };
    let taken = |repo: &Repo| {
        repo.good(&["init", "--yes"]);
        let text = repo.good(&["tools"]);
        let found = text.lines().filter(|l| l.contains("[as in"));
        found.map(|l| l.trim().to_owned()).collect::<Vec<_>>()
    };
    let mut wrong = Vec::new();
    // It changes files, covers a part, needs more than the code, or is only a piece of a command.
    for run in [
        "npm run full",
        "npm run types",
        "npm run lint",
        "npx tsc",
        "npx eslint --fix .",
        "npx eslint app",
        "npx prettier --write .",
        "go test ./... -update",
        "go test -tags=e2e ./...",
        "go test ./cmd/...",
        "GOARCH=386 go test ./...",
        "golangci-lint run --new-from-rev main",
        "golangci-lint run ./cmd/...",
        "pytest --snapshot-update",
        "pytest --collect-only",
        "pytest -m slow",
        "pytest --cov app",
        "pytest ...",
        "RUN_SLOW=1 pytest",
        "ruff check --add-noqa",
        "ruff check --select E9 .",
        "ruff check tests",
        "ruff format .",
        "mypy --install-types app",
        "mypy app/a.py",
        "black .",
        "cargo test --no-default-features",
        "cargo test --lib",
        "cargo test || true",
        "cargo test | tee log",
        "bash -c 'cd app && pyright -p x'",
        "(cd app && pyright)",
        "export KEY=1 && pyright",
    ] {
        let step = format!("on: push\njobs:\n  a:\n    steps:\n      - run: |\n          {run}\n");
        let found = taken(&files(&[(CI, &step)]));
        wrong.extend(found.into_iter().map(|f| format!("{run}: {f}")));
    }
    let job = |more: &str| {
        format!(
            "on: push\njobs:\n  a:\n    {more}\n    steps:\n      - run: cargo test --all-features\n"
        )
    };
    for more in [
        "if: github.ref == 'x'",
        "services: {db: {image: postgres}}",
        "env: {DATABASE_URL: x}",
        "runs-on: windows-latest",
        "container: img",
    ] {
        let found = taken(&files(&[(CI, &job(more))]));
        wrong.extend(found.into_iter().map(|f| format!("{more}: {f}")));
    }
    let heredoc = "on: push\njobs:\n  a:\n    steps:\n      - run: |\n          cat <<E > x\n          pyright\n          E\n";
    for (path, text) in [
        (CI, heredoc),
        (
            CI,
            "on: push\nenv: {DATABASE_URL: x}\njobs:\n  a:\n    steps:\n      - run: pytest\n",
        ),
        (
            CI,
            "on: push\njobs:\n  a:\n    steps:\n      - run: |\n          cd \"web\"\n          pyright\n",
        ),
        (
            "Makefile",
            "a:\n\tcd web && \\\n\t  pyright\nb:\n\tdocker run x \\\n\t  pyright\n",
        ),
        (
            ".gitlab-ci.yml",
            "a:\n  before_script: [cd web]\n  script: [pyright]\n",
        ),
        (
            ".gitlab-ci.yml",
            "variables: {A: x}\na:\n  script: [pyright]\n",
        ),
        (
            ".gitlab-ci.yml",
            "a:\n  only: [tags]\n  script: [pyright]\n",
        ),
        (
            ".gitlab-ci.yml",
            "a:\n  when: manual\n  script: [pyright]\n",
        ),
        (
            "CONTRIBUTING.md",
            "Do not use `pyright app tests`. Use `x` instead of `cargo test --all`.\n",
        ),
        (
            "CONTRIBUTING.md",
            "- `mypy` finds types.\n- `cargo test --all` is not for you.\n",
        ),
        (
            "CONTRIBUTING.md",
            "Never run these:\n\n- `cargo test --all`\n",
        ),
        (
            "CONTRIBUTING.md",
            "```sh\ncd web\n```\n\nThen:\n\n```sh\npyright\n```\n",
        ),
        (
            "CONTRIBUTING.md",
            "Please don't do this:\n\n```sh\npyright\n```\n",
        ),
    ] {
        let found = taken(&files(&[(path, text)]));
        wrong.extend(found.into_iter().map(|f| format!("{text}: {f}")));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // The same job is good without them, also when another workflow starts it.
    let good = "cargo test --all-features   [as in .github/workflows/ci.yml]";
    let plain = job("env: {CARGO_TERM_COLOR: always}");
    assert_eq!(taken(&files(&[(CI, &plain)])), [good]);
    // Another variable can decide what a test does, but no linter reads it.
    let step = |value: &str| {
        let lint = "cargo clippy --all-targets -- -D warnings";
        format!(
            "on: push\nenv: {{A: '{value}'}}\njobs:\n  a:\n    steps:\n      - run: {lint}\n      - run: cargo test --all-features\n"
        )
    };
    assert_eq!(
        taken(&files(&[(CI, &step("x"))])),
        ["cargo clippy --all-targets -- -D warnings   [as in .github/workflows/ci.yml]"]
    );
    assert!(taken(&files(&[(CI, &step("db://x"))])).is_empty());
    let called = plain.replace("on: push", "on: workflow_call");
    assert!(taken(&files(&[(CI, &called)])).is_empty());
    let caller = "on: push\njobs:\n  a:\n    uses: ./.github/workflows/ci.yml\n";
    let both = [
        (CI, called.as_str()),
        (".github/workflows/main.yml", caller),
    ];
    assert_eq!(taken(&files(&both)), [good]);
    let ok = "on: push\njobs:\n  a:\n    steps:\n      - run: npm run ok\n";
    assert_eq!(
        taken(&files(&[(CI, ok)])),
        ["npm run ok   [as in .github/workflows/ci.yml]"]
    );
    // Not every package has the feature, so it stays for all of them or is left out.
    let many = |run: &str| {
        let step = format!("on: push\njobs:\n  a:\n    steps:\n      - run: {run}\n");
        let manifest = "[workspace]\nmembers = [\"a\"]\n";
        taken(&Repo::new(&[("Cargo.toml", manifest), (CI, &step)]))
    };
    assert_eq!(
        many("cargo test --workspace --features x"),
        ["cargo test --workspace --features x   [as in .github/workflows/ci.yml]"]
    );
    assert!(many("cargo test --features x").is_empty());
}

#[test]
fn init_shows_only_what_changes_and_where_decisions_are_already() {
    let hooks = "{\n  \"hooks\": {\n    \"PreToolUse\": [\n      { \"hooks\": [{ \"type\": \"command\", \"command\": \"a\" }] }\n    ],\n    \"SessionStart\": [\n      { \"hooks\": [{ \"type\": \"command\", \"command\": \"b\" }] }\n    ]\n  }\n}\n";
    let repo = Repo::new(&[
        (".codex/hooks.json", hooks),
        ("docs/ADR/0001-water.md", "# Water\n"),
        ("docs/ADR/0002-pumps.md", "# Pumps\n"),
        (".beads/issues/a.json", "{}"),
        ("src/decisions/mod.rs", ""),
        ("tests/adr/a.md", ""),
        ("docs/plans/a.md", ""),
        ("docs/adr-001-tanks.md", ""),
        ("content/decisions/a.md", ""),
        ("testdata/adr/a.md", ""),
        (
            "CLAUDE.md",
            "```sh\n# Decisions\n```\n\n# Decision making\n\nThe last line",
        ),
        (
            "AGENTS.md",
            "# Water\n\n## Settled decisions\n\nNo end of line",
        ),
    ]);
    let text = repo.good(&["init"]);
    assert!(!text.lines().any(|l| l.starts_with("  - ")), "{text}");
    assert!(
        text.contains("The other hooks in .codex/hooks.json stay as they are."),
        "{text}"
    );
    assert!(!text.contains("hooks in .claude"), "{text}");
    assert!(
        text.contains("create undercar/templates/ with 14 files: 010-concept.md, "),
        "{text}"
    );
    assert!(text.lines().count() < 100, "{text}");
    assert!(
        text.contains("already keep decisions or plans: .beads/ (Beads), AGENTS.md:3 (\"Settled decisions\"), docs/, docs/ADR/, docs/plans/. "),
        "{text}"
    );
    repo.good(&["init", "--yes"]);
    // The start hook sends an agent without Undercar to this line.
    assert!(
        repo.read("AGENTS.md")
            .contains("- **Without Undercar,** search `undercar/`")
    );
    let plain = Repo::new(&[("src/decisions/mod.rs", "")]).good(&["init"]);
    assert!(!plain.contains("already keep"), "{plain}");
}

#[test]
fn tools_go_in_and_out_without_a_trace() {
    let repo = Repo::new(&[("Cargo.toml", RUST), ("a.rs", "")]);
    repo.good(&["init", "--yes"]);
    let before = repo.tree();
    let shown = repo.good(&["tools", "checks", "ast-grep"]);
    assert!(shown.contains("Nothing has changed"), "{shown}");
    assert!(before == repo.tree());

    repo.good(&["tools", "checks", "ast-grep", "--yes"]);
    let agents = repo.read("AGENTS.md");
    assert!(
        agents.contains("run `cargo check --tests`, `cargo test` once"),
        "{agents}"
    );
    assert!(agents.contains("run `ast-grep run"), "{agents}");
    assert!(repo.good(&["upgrade"]).contains("already up to date"));

    repo.good(&["tools", "ast-grep", "checks", "--remove", "--yes"]);
    assert!(before == repo.tree());
}

#[test]
fn other_tools_come_from_the_servers_of_a_project_or_a_person() {
    let servers = r#"{"mcpServers": {"serena": {"command": "serena"}}}"#;
    let repo = Repo::new(&[("a.rs", ""), (".mcp.json", servers)]);
    repo.good(&["init", "--yes"]);
    let before = repo.tree();
    let text = repo.good(&["tools"]);
    assert!(text.contains("serena (fits)"), "{text}");
    for name in ["jscpd", "context7", "graphify", "codegraph"] {
        let want = format!("{name} (only if you name it)");
        assert!(text.contains(&want), "{want:?} in {text}");
    }
    let said = repo.good(&["tools", "serena", "context7", "--yes"]);
    assert!(said.contains("No file here names context7"), "{said}");
    assert!(!said.contains("No file here names serena"), "{said}");
    let agents = repo.read("AGENTS.md");
    assert!(agents.contains("ask Serena who uses it"), "{agents}");
    assert!(agents.contains("ask Context7"), "{agents}");
    assert!(!agents.contains("Graphify"), "{agents}");
    assert!(repo.good(&["upgrade"]).contains("already up to date"));
    repo.good(&["tools", "serena", "context7", "--remove", "--yes"]);
    assert!(before == repo.tree());

    // A word somewhere is no server, and neither is one that is turned off.
    for (path, text) in [
        (
            ".mcp.json",
            r#"{"mcpServers": {"x": {"args": ["/home/me/serena"]}}}"#,
        ),
        (
            ".mcp.json",
            r#"{"mcpServers": {"serena": {"disabled": true}}}"#,
        ),
        (
            ".mcp.json",
            r#"{"mcpServers": {"serena": {"env": {"A": "1"}, "disabled": true}}}"#,
        ),
        (
            ".vscode/mcp.json",
            "{\"servers\": {/* \"serena\": {\"command\": \"serena\"}, */}}",
        ),
        (
            ".codex/config.toml",
            "# serena was here\n[mcp_servers.serena]\nenabled = false\n",
        ),
    ] {
        let repo = Repo::new(&[("a.rs", ""), (path, text)]);
        repo.good(&["init", "--yes"]);
        let text = repo.good(&["tools"]);
        assert!(text.contains("serena (only if you name it)"), "{text}");
    }
    // The name can be another one, and editors allow comments and a last comma.
    let docs = r#"{ // ours, see https://example.org
        "servers": {"docs": {"command": "npx", "args": ["-y", "@upstash/context7-mcp"],},}
    }"#;
    let repo = Repo::new(&[("a.rs", ""), (".vscode/mcp.json", docs)]);
    repo.good(&["init", "--yes"]);
    assert!(repo.good(&["tools"]).contains("context7 (fits)"));
    let codex = "[mcp_servers.serena]\ncommand = \"serena\"\n";
    let own = ("web/.jscpd.json", "{}");
    let repo = Repo::new(&[("a.rs", ""), (".codex/config.toml", codex), own]);
    repo.good(&["init", "--yes"]);
    assert!(repo.good(&["tools"]).contains("serena (fits)"));
    repo.good(&["tools", "jscpd", "--yes"]);
    assert!(!repo.read("AGENTS.md").contains("--ignore"));
}

#[test]
fn agents_see_a_pattern_that_works_in_the_main_language() {
    let cases = [
        ("a.py", "run `ast-grep run -p '$X.save($$$)'`", false),
        ("a.rs", "run `ast-grep run -p '$X.save($$$)'`", true),
        ("a.go", "--selector call_expression", false),
        ("a.php", "-p '$X->save($$$)'", false),
    ];
    for (path, want, macros) in cases {
        let repo = Repo::new(&[(path, "x")]);
        repo.good(&["init", "--yes"]);
        repo.good(&["tools", "ast-grep", "--yes"]);
        let agents = repo.read("AGENTS.md");
        assert!(agents.contains(want), "{agents}");
        assert_eq!(agents.contains("into macros"), macros, "{agents}");
        assert!(repo.good(&["upgrade"]).contains("already up to date"));
    }
}

#[test]
fn a_person_decides_what_agents_are_told_to_run() {
    let repo = Repo::new(&[("Cargo.toml", RUST)]);
    repo.good(&["init", "--yes"]);
    repo.good(&["tools", "checks", "--yes"]);
    let config = repo.read(".undercar.toml");
    let edited = config.replace("cargo test\"", "just test\"");
    assert_ne!(config, edited);
    repo.write(".undercar.toml", &edited);
    repo.good(&["upgrade", "--yes"]);
    assert!(repo.read("AGENTS.md").contains("`just test`"));
    // Naming it again does not bring the guess back.
    repo.good(&["tools", "checks", "--yes"]);
    assert_eq!(repo.read(".undercar.toml"), edited);

    repo.write(
        ".undercar.toml",
        &edited.replace("just test", "just `test`"),
    );
    repo.error(&["upgrade", "--yes"]);
}

#[test]
fn removing_undercar_takes_the_tools_along() {
    let repo = Repo::new(&[("Cargo.toml", RUST), ("a.rs", "")]);
    let before = repo.tree();
    repo.good(&["init", "--yes"]);
    repo.good(&["tools", "checks", "ast-grep", "--yes"]);
    repo.good(&["remove", "--yes"]);
    assert!(before == repo.tree());
}

#[test]
fn files_that_a_formatter_changed_are_not_out_of_date() {
    let manifest = r#"{"scripts": {"format": "prettier -w ."}}"#;
    let repo = Repo::new(&[("package.json", manifest)]);
    let said = repo.good(&["init", "--yes"]);
    assert!(said.contains("Run npm run format once"), "{said}");
    // What formatters of Markdown insist on: empty lines around HTML, and never two in a row.
    for path in ["AGENTS.md", "CLAUDE.md", "undercar/CODES.md"] {
        let text = repo.read(path);
        assert!(!text.contains("\n\n\n"), "{path}: {text}");
        assert!(!text.contains("start -->\n#") && !text.contains("start -->\n@"));
        let end = text.find("<!-- undercar:end").unwrap_or(0);
        assert!(end == 0 || text[..end].ends_with("\n\n"), "{path}: {text}");
    }
    assert!(repo.good(&["upgrade"]).contains("already up to date"));
    // Undercar still knows its hooks, and takes them out again.
    for path in [".claude/settings.json", ".codex/hooks.json"] {
        let text = repo.read(path).replace("[{ ", "[\n  {\n");
        repo.write(path, &text.replace(", \"", ",\n    \""));
    }
    let said = repo.good(&["remove", "--yes"]);
    assert!(!said.contains("by hand"), "{said}");
    assert!(
        !repo
            .tree()
            .iter()
            .any(|(path, _)| path.to_string().contains("hooks.json"))
    );
}

#[test]
fn a_reader_who_stops_early_breaks_nothing() {
    let repo = Repo::new(&[]);
    for args in [["status"], ["read"], ["watch"], ["--version"]] {
        let want = repo.run(&args).status.code();
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let mut command = Command::new(env!("CARGO_BIN_EXE_undercar"));
        command.args(args).current_dir(repo.0.path());
        command.env("UNDERCAR_HOME", repo.0.path().join(".git/home"));
        let out = command
            .stdout(writer)
            .stderr(std::process::Stdio::piped())
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(!error.contains("panicked"), "{args:?}: {error}");
        assert_eq!(out.status.code(), want, "{args:?}: {error}");
    }
}

#[test]
fn it_says_its_version() {
    let text = Repo::new(&[]).good(&["--version"]);
    assert_eq!(text, format!("undercar {}\n", env!("CARGO_PKG_VERSION")));
}
