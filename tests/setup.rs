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

        repo.good(&["init", "--write"]);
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
            for event in ["PreToolUse", "Stop"] {
                let command = json["hooks"][event][0]["hooks"][0]["command"].as_str();
                assert!(command.unwrap().contains("undercar hook"), "{path}");
            }
        }
        for (path, text) in files.iter().filter(|(p, _)| !p.ends_with("json")) {
            assert!(repo.read(path).contains(text.trim()), "{path}");
        }
        assert!(repo.good(&["check"]).contains("omitted: none"));

        assert!(repo.error(&["init", "--write"]).contains("already set up"));
        let after = repo.tree();
        repo.good(&["remove"]);
        assert!(after == repo.tree(), "a preview must not write");
        repo.good(&["remove", "--write"]);
        assert!(before == repo.tree());
        assert!(repo.error(&["remove", "--write"]).contains("not set up"));
    }
}

#[test]
fn notes_stay_and_a_later_init_continues_with_them() {
    let repo = Repo::new(&[]);
    repo.good(&["init", "--write"]);
    let config = repo.read(".undercar.toml")
        + "[systems]\n01 = \"pumps\"\n[components]\n01-01-01 = { name = \"Pump\", holds = \"moving water\" }\n";
    repo.write(".undercar.toml", &config);
    repo.good(&["codes", "--write"]);
    let (code, path) = repo.note("Why is the pump slow?");
    let full = repo.tree();
    let out = repo.good(&["remove", "--write"]);
    assert!(out.contains("1 note file stays"), "{out}");
    assert!(repo.tree().contains_key(&path) && !repo.tree().contains_key(".undercar.toml"));
    assert!(
        repo.error(&["init", "--product", "ZZ"])
            .contains("already holds")
    );
    repo.good(&["init", "--write"]);
    assert!(full == repo.tree());
    assert_eq!(code, "WW-00-00-00-040-001");
    assert_eq!(repo.note("And the valve?").0, "WW-00-00-00-040-002");
}

#[test]
fn notes_are_deleted_only_when_git_has_them() {
    let repo = Repo::new(&[]);
    let before = repo.tree();
    repo.good(&["init", "--write"]);
    let (_, path) = repo.note("Why is the pump slow?");
    let error = repo.error(&["remove", "--notes", "--write"]);
    assert!(
        error.contains("not committed, such as undercar/00-common/WW"),
        "{error}"
    );
    repo.commit();
    repo.write(&path, &(repo.read(&path) + "more\n"));
    assert!(
        repo.error(&["remove", "--notes", "--write"])
            .contains("not committed")
    );
    repo.commit();
    // A file that is no note is not Undercar's to delete.
    repo.write("undercar/mine.txt", "x\n");
    repo.write("README.md", &format!("# Water\n\n[why]({path})\n"));
    let out = repo.good(&["remove", "--notes", "--write"]);
    assert!(out.contains("link to 1 of these notes"), "{out}");
    assert_eq!(repo.read("undercar/mine.txt"), "x\n");
    fs::remove_dir_all(repo.0.path().join("undercar")).unwrap();
    repo.write("README.md", "# Water\n");
    assert!(before == repo.tree());
}

#[test]
fn init_does_not_guess_or_overwrite() {
    let repo = Repo::new(&[("undercar/main.py", "x = 1\n")]);
    assert!(repo.error(&["init", "--write"]).contains("--folder"));
    repo.good(&[
        "init",
        "--write",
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
    edited.good(&["init", "--write"]);
    let hooks = edited.read(".codex/hooks.json").replace("20", "60");
    edited.write(".codex/hooks.json", &hooks);
    let out = edited.good(&["remove", "--write"]);
    assert!(out.contains("from .codex/hooks.json by hand"), "{out}");
    assert_eq!(edited.read(".codex/hooks.json"), hooks);

    let odd = "{\"mcpServers\": {\"undercar\": {\"command\": \"mine\"}}}";
    let repo = Repo::new(&[(".mcp.json", odd)]);
    let out = repo.good(&["init", "--write", "--product", "QQ"]);
    assert!(out.contains("Add this to .mcp.json by hand"), "{out}");
    assert_eq!(repo.read(".mcp.json"), odd);
    assert!(
        repo.good(&["remove", "--write"])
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
    repo.good(&["init", "--write"]);
    assert_eq!(repo.read("CLAUDE.md").matches("undercar:start").count(), 1);
    repo.good(&["remove", "--write"]);
    assert_eq!(repo.read("CLAUDE.md"), "# Rules\n");

    let outside = tempfile::NamedTempFile::new().unwrap();
    let repo = Repo::new(&[]);
    symlink(outside.path(), repo.0.path().join("AGENTS.md")).unwrap();
    assert!(
        repo.error(&["init", "--write"])
            .contains("outside this repository")
    );
}

#[test]
fn an_archived_note_leaves_search_and_comes_back_the_same() {
    let repo = Repo::new(&[]);
    repo.good(&["init", "--write"]);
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
    assert!(
        repo.error(&["upgrade", "--write"])
            .contains("undercar init")
    );
    repo.good(&["init", "--write"]);
    let new = repo.tree();
    let same = repo.good(&["upgrade", "--write"]);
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
    repo.good(&["upgrade", "--write"]);
    assert!(new == repo.tree());

    // A person took the section out, so it stays out.
    repo.write("AGENTS.md", SETTINGS[0].1);
    repo.good(&["upgrade", "--write"]);
    assert_eq!(repo.read("AGENTS.md"), SETTINGS[0].1);
}

#[test]
fn status_answers_in_every_state() {
    let repo = Repo::new(&[]);
    let before = repo.tree();
    let out = repo.good(&["status"]);
    assert!(out.contains("missing settings. Run undercar init"), "{out}");
    assert!(out.contains("no other repository is connected"), "{out}");
    assert!(before == repo.tree());
    repo.good(&["init", "--write"]);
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
