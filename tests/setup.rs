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

    fn git(&self, args: &[&str]) {
        let user = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        let sign = ["-c", "commit.gpgsign=false"];
        let mut git = Command::new("git");
        git.current_dir(self.0.path());
        assert!(
            git.args(user)
                .args(sign)
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    }

    fn commit(&self) {
        self.git(&["add", "."]);
        self.git(&["commit", "--quiet", "--allow-empty", "-m", "x"]);
    }

    fn run(&self, args: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_undercar"));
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

const SETTINGS: [(&str, &str); 5] = [
    ("AGENTS.md", "# Rules\n\nBe kind.\n"),
    ("CLAUDE.md", "Read AGENTS.md.\n"),
    (
        ".mcp.json",
        "{\n  \"mcpServers\": {\n    \"other\": { \"command\": \"x\" }\n  }\n}\n",
    ),
    (".codex/config.toml", "# mine\nmodel = \"m\"\n"),
    (
        ".claude/settings.json",
        "{\n  \"hooks\": {\n    \"Stop\": [\n      { \"hooks\": [] }\n    ]\n  }\n}\n",
    ),
];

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

        repo.good(&["init", "--yes"]);
        assert!(
            repo.read(".undercar.toml")
                .contains("name = \"org/water-works\"\nproduct = \"WW\"")
        );
        assert!(repo.read("AGENTS.md").contains("call `links`"));
        assert!(repo.read("CLAUDE.md").contains("\n@AGENTS.md\n"));
        let json: serde_json::Value = serde_json::from_str(&repo.read(".mcp.json")).unwrap();
        assert_eq!(json["mcpServers"]["undercar"]["args"][0], "mcp");
        assert!(
            repo.read(".codex/config.toml")
                .ends_with("args = [\"mcp\"]\n")
        );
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
    repo.good(&["init", "--yes"]);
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
    assert!(!repo.tree().contains_key(".mcp.json"));

    assert!(!repo.tree().contains_key(".claude/settings.json"));
    assert!(repo.read(".codex/hooks.json").contains("undercar hook"));

    let edited = Repo::new(&[]);
    edited.good(&["init", "--yes"]);
    let hooks = edited.read(".codex/hooks.json").replace("20", "60");
    edited.write(".codex/hooks.json", &hooks);
    let out = edited.good(&["remove", "--yes"]);
    assert!(out.contains("from .codex/hooks.json by hand"), "{out}");
    assert_eq!(edited.read(".codex/hooks.json"), hooks);

    let odd = "{\"mcpServers\": {\"undercar\": {\"command\": \"mine\"}}}";
    let repo = Repo::new(&[(".mcp.json", odd)]);
    let out = repo.good(&["init", "--yes", "--product", "QQ"]);
    assert!(out.contains("Add this to .mcp.json by hand"), "{out}");
    assert_eq!(repo.read(".mcp.json"), odd);
    assert!(
        repo.good(&["remove", "--yes"])
            .contains("from .mcp.json by hand")
    );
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
    repo.write("AGENTS.md", &whole.replace("call `links`", "old text"));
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
    let before = repo.read(&path);
    let out = repo.good(&["archive", &code, "--reason", "We \"sold\" it: gone"]);
    assert!(out.contains("is now historical"), "{out}");
    let out = repo.good(&["search", "impeller"]);
    assert!(
        out.contains("no match") && out.contains("from historical"),
        "{out}"
    );
    assert!(repo.good(&["read", &code]).contains("[historical]"));
    assert!(
        repo.error(&["archive", &code])
            .contains("already historical")
    );
    repo.good(&["restore", &code]);
    assert_eq!(repo.read(&path), before);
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
    let old = agents.replace("call `search`", "call `nothing`");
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
        out.contains("  - - **For a question about why or how,** call `nothing`."),
        "{out}"
    );
    assert_eq!(repo.read("AGENTS.md"), old);
    repo.good(&["upgrade", "--yes"]);
    assert!(new == repo.tree());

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
    let new = repo.read(path);
    // As an earlier version wrote it.
    let start = new.find(",\n    \"PostToolUse\"").unwrap();
    let end = start + new[start..].find("\n    ]").unwrap() + "\n    ]".len();
    let old = format!("{}{}", &new[..start], &new[end..]);
    repo.write(path, &old);
    assert!(
        repo.good(&["status"])
            .contains("missing current hooks for Claude Code")
    );
    repo.good(&["upgrade", "--yes"]);
    assert_eq!(repo.read(path), new);

    repo.write(path, &old.replace("20", "60"));
    let out = repo.good(&["upgrade", "--yes"]);
    assert!(
        out.contains("PostToolUse to .claude/settings.json by hand"),
        "{out}"
    );
    // Who took the hooks out keeps them out.
    repo.write(path, "{}\n");
    repo.good(&["upgrade", "--yes"]);
    assert_eq!(repo.read(path), "{}\n");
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
        "entry for Claude",
        "entry for Codex",
        "hooks for Claude Code",
        "hooks for Codex",
    ] {
        assert!(out.contains(&format!("ok      {part}")), "{part}: {out}");
    }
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
fn an_old_git_is_named_as_the_reason() {
    use std::os::unix::fs::PermissionsExt;
    let repo = Repo::new(&[]);
    let bin = tempfile::tempdir().unwrap();
    let git = bin.path().join("git");
    let old = "#!/bin/sh\necho \"unknown option: $1\" >&2\nexit 129\n";
    fs::write(&git, old).unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    let ask = |commit: &str| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_undercar"));
        command.current_dir(repo.0.path()).env("PATH", bin.path());
        command.args([
            "--repo",
            "r",
            "--commit",
            commit,
            "--path",
            "README.md",
            "q",
        ]);
        String::from_utf8(command.output().unwrap().stderr).unwrap()
    };
    let error = ask(&"a".repeat(40));
    assert!(error.contains("Git is too old"), "{error}");
    let error = ask("main");
    assert!(error.contains("a full 40-digit commit ID"), "{error}");
}

const RUST: &str = "[package]\nname = \"a\"\n";

#[test]
fn tools_fit_what_the_repository_holds() {
    const CLIPPY: &str = "run: cargo clippy\n";
    const NODE: &str = r#"{"devDependencies": {"typescript": "5", "vitest": "5"}}"#;
    let cases: [(Files, &[&str]); 10] = [
        (
            &[("Cargo.toml", RUST)],
            &["cargo check --tests", "cargo test", "rust", "rust"],
        ),
        (
            &[
                ("Cargo.toml", "[workspace]\nmembers = [\"a\"]\n"),
                (".github/workflows/ci.yml", CLIPPY),
            ],
            &[
                "cargo clippy --workspace --all-targets",
                "cargo test -p PACKAGE",
                "rust",
                "rust",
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
            &["mypy", "pytest -q", "python", "python"],
        ),
        (
            &[("go.mod", "module x\n")],
            &["go vet ./...", "go test ./...", "go"],
        ),
        (
            &[("package.json", r#"{"scripts": {"test": "node --test"}}"#)],
            &["npm test"],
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
            &["python", "python", "python"],
        ),
        (&[], &[]),
    ];
    for (files, want) in cases {
        let repo = Repo::new(files);
        repo.good(&["init", "--yes"]);
        let text = repo.good(&["tools"]);
        let found = text.lines().filter_map(|l| l.strip_prefix("  "));
        let found: Vec<_> = found.filter(|l| !l.contains("is not installed")).collect();
        assert_eq!(found, want, "{text}");
        if want.is_empty() {
            let error = repo.error(&["tools", "checks", "--yes"]);
            assert!(error.contains("does not fit"), "{error}");
        }
    }
}

#[test]
fn tools_go_in_and_out_without_a_trace() {
    let repo = Repo::new(&[("Cargo.toml", RUST)]);
    repo.good(&["init", "--yes"]);
    let before = repo.tree();
    let shown = repo.good(&["tools", "checks", "debugger"]);
    assert!(shown.contains("Nothing has changed"), "{shown}");
    assert!(before == repo.tree());

    repo.good(&["tools", "checks", "trace", "debugger", "--yes"]);
    let agents = repo.read("AGENTS.md");
    assert!(
        agents.contains("run `cargo check --tests`, `cargo test` once"),
        "{agents}"
    );
    assert!(agents.contains("ask the `debugger` agent"), "{agents}");
    let trace = "such as `undercar trace -- cargo test NAME`";
    assert!(agents.contains(trace), "{agents}");
    let claude = repo.read(".claude/agents/debugger.md");
    assert!(claude.starts_with("---\nname: debugger\n"), "{claude}");
    assert!(claude.contains("rust-gdb --batch"), "{claude}");
    assert!(!claude.contains("## Python"), "{claude}");
    let codex = repo.read(".codex/agents/debugger.toml");
    let codex = codex.parse::<toml_edit::DocumentMut>().unwrap();
    let body = codex["developer_instructions"].as_str().unwrap();
    assert!(claude.ends_with(body), "both clients get the same text");
    assert!(repo.good(&["upgrade"]).contains("already up to date"));

    repo.good(&["tools", "debugger", "checks", "trace", "--remove", "--yes"]);
    assert!(before == repo.tree());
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
fn tools_leave_the_files_of_others_alone() {
    let own = "---\nname: debugger\n---\nmine\n";
    let repo = Repo::new(&[("Cargo.toml", RUST), (".claude/agents/debugger.md", own)]);
    repo.good(&["init", "--client", "claude", "--yes"]);
    let text = repo.good(&["tools", "debugger", "--yes"]);
    assert!(text.contains("stays as it is"), "{text}");
    assert_eq!(repo.read(".claude/agents/debugger.md"), own);
    assert!(!repo.0.path().join(".codex").exists());
    repo.good(&["tools", "debugger", "--remove", "--yes"]);
    assert_eq!(repo.read(".claude/agents/debugger.md"), own);
}

#[test]
fn removing_undercar_takes_the_tools_along() {
    let repo = Repo::new(&[("Cargo.toml", RUST)]);
    let before = repo.tree();
    repo.good(&["init", "--yes"]);
    repo.good(&["tools", "checks", "debugger", "--yes"]);
    repo.good(&["remove", "--yes"]);
    assert!(before == repo.tree());
}
