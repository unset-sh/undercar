//! `undercar hooks`: what it adds to the settings of prek and pre-commit, and that it comes out.
use std::{fs, path::Path, process::Command};

struct Repo(tempfile::TempDir);

const RUST: (&str, &str) = ("Cargo.toml", "[package]\nname = \"a\"\n");
const YAML: &str = "# ours\nrepos:\n# first\n  - repo: local\n    hooks:\n      - id: a\n        name: a\n        language: system\n        entry: a\nfail_fast: true\n";
const TOML: &str =
    "fail_fast = true\n\n[[repos]]\nrepo = \"builtin\"\nhooks = [{ id = \"check-yaml\" }]\n";

impl Repo {
    fn new(files: &[(&str, &str)]) -> Self {
        let repo = Self(tempfile::tempdir().unwrap());
        for (at, text) in files {
            repo.write(at, text);
        }
        repo.git(&["init", "--quiet"]);
        repo.git(&["add", "."]);
        repo.git(&["commit", "--quiet", "--allow-empty", "-m", "x"]);
        repo.good(&["init", "--product", "AB", "--yes"]);
        repo
    }

    fn path(&self) -> &Path {
        self.0.path()
    }

    fn write(&self, at: &str, text: &str) {
        let path = self.path().join(at);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, at: &str) -> Option<String> {
        fs::read_to_string(self.path().join(at)).ok()
    }

    fn git(&self, args: &[&str]) {
        let user = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        let mut git = Command::new("git");
        let git = git.args(user).args(args).current_dir(self.path());
        assert!(git.status().unwrap().success());
    }

    fn run(&self, args: &[&str]) -> (bool, String) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_undercar"));
        command.current_dir(self.path()).args(args);
        command.env("UNDERCAR_HOME", self.path().join(".git/home"));
        let out = command.output().unwrap();
        let good = out.status.success();
        let bytes = if good { out.stdout } else { out.stderr };
        (good, String::from_utf8(bytes).unwrap())
    }

    fn good(&self, args: &[&str]) -> String {
        let (good, text) = self.run(args);
        assert!(good, "{args:?}: {text}");
        text
    }
}

#[test]
fn hooks_go_in_and_out_of_every_kind_of_settings() {
    let cases: [(&str, Option<&str>); 4] = [
        ("prek.toml", None),
        ("prek.toml", Some(TOML)),
        (".pre-commit-config.yaml", Some(YAML)),
        (
            ".pre-commit-config.yaml",
            Some("repos:\n- repo: meta\n  hooks:\n  - id: identity\n"),
        ),
    ];
    for (path, before) in cases {
        let mut files = vec![RUST, ("a.sh", "echo\n"), ("Cargo.lock", "")];
        files.extend(before.map(|text| (path, text)));
        let repo = Repo::new(&files);
        let all = ["hooks", "pre_commit", "pre_push", "pull_request"];
        let shown = repo.good(&all);
        assert!(shown.contains("Nothing has changed"), "{shown}");
        assert_eq!(repo.read(path).as_deref(), before);

        let done = repo.good(&[&all[..], &["--yes"]].concat());
        assert!(done.contains("install -t pre-commit -t pre-push"), "{done}");
        let text = repo.read(path).unwrap();
        for want in [
            "betterleaks",
            "\"cargo test\"",
            "actionlint",
            "zizmor",
            "shellcheck",
            "osv-scanner",
            "# frozen: v",
        ] {
            assert!(text.contains(want), "{want}: {text}");
        }
        // Every version is an exact commit.
        let revisions = text.lines().filter_map(|l| l.trim().strip_prefix("rev"));
        for r in revisions {
            let hex = r.split(|c: char| !c.is_ascii_hexdigit());
            assert!(hex.clone().any(|w| w.len() == 40), "{r}");
        }
        assert!(repo.read(".github/workflows/undercar.yml").is_some());
        let list = repo.good(&["hooks"]);
        assert_eq!(list.matches("(on").count(), 6, "{list}");

        // A second time changes nothing.
        let again = repo.good(&[&all[..], &["--yes"]].concat());
        assert!(again.contains("already on"), "{again}");
        assert_eq!(repo.read(path).unwrap(), text);

        // One comes out alone, and `remove` takes the rest.
        repo.good(&["hooks", "pre_push", "--remove", "--yes"]);
        let less = repo.read(path).unwrap();
        assert!(!less.contains("cargo test") && less.contains("betterleaks"));
        repo.good(&["remove", "--yes"]);
        assert_eq!(repo.read(path).as_deref(), before);
        assert!(!repo.path().join(".github").exists());
    }
}

#[test]
fn settings_of_other_people_stay() {
    // What already runs is not added again.
    let has = TOML.replace("builtin", "https://github.com/betterleaks/betterleaks");
    let repo = Repo::new(&[RUST, ("prek.toml", &has)]);
    let text = repo.good(&["hooks", "pre_commit", "--yes"]);
    assert!(text.contains("already runs"), "{text}");
    assert_eq!(repo.read("prek.toml").unwrap(), has);

    // Another manager keeps its place.
    let repo = Repo::new(&[RUST, (".husky/pre-commit", "true\n")]);
    let text = repo.good(&["hooks", "pre_commit", "--yes"]);
    assert!(text.contains("Husky runs the Git hooks"), "{text}");
    assert!(text.contains("betterleaks stdin"), "{text}");
    assert_eq!(repo.read("prek.toml"), None);

    // A list that cannot be edited safely is left to a person.
    let odd = "repos: [{repo: meta, hooks: [{id: identity}]}]\n";
    let repo = Repo::new(&[RUST, (".pre-commit-config.yaml", odd)]);
    let text = repo.good(&["hooks", "pre_commit", "--yes"]);
    assert!(text.contains("by hand"), "{text}");
    assert_eq!(repo.read(".pre-commit-config.yaml").unwrap(), odd);

    // An edited workflow stays.
    let repo = Repo::new(&[RUST]);
    repo.good(&["hooks", "pull_request", "--yes"]);
    let path = ".github/workflows/undercar.yml";
    let mine = repo.read(path).unwrap() + "# mine\n";
    repo.write(path, &mine);
    let text = repo.good(&["hooks", "pull_request", "--remove", "--yes"]);
    assert!(text.contains("by hand"), "{text}");
    assert_eq!(repo.read(path).unwrap(), mine);
}

#[test]
fn a_check_that_needs_a_shell_gets_one() {
    let repo = Repo::new(&[("sub/go.mod", "module x\n")]);
    repo.good(&["hooks", "pre_push", "--yes"]);
    let text = repo.read("prek.toml").unwrap();
    assert!(
        text.contains(r#"entry = "sh -c '(cd sub && go test ./...)'""#),
        "{text}"
    );
}

#[test]
fn what_the_clients_run_can_be_turned_off() {
    let repo = Repo::new(&[RUST]);
    let before = repo.read(".claude/settings.json").unwrap();
    let config = repo.read(".undercar.toml").unwrap();
    assert!(before.contains("undercar hook"));
    for (name, event, words) in [
        ("task", "UserPromptSubmit", "start of a task is turned off"),
        ("file_open", "PreToolUse", "opening a file are turned off"),
        ("finish", "Stop", "finishes is turned off"),
    ] {
        repo.good(&["hooks", name, "--remove", "--yes"]);
        let off = repo.read(".undercar.toml").unwrap();
        assert!(
            off.ends_with(&format!("[hooks]\n{name} = false\n")),
            "{off}"
        );
        let text = repo.read(".claude/settings.json").unwrap();
        assert!(!text.contains(event) && text.contains("undercar hook"));
        assert!(repo.good(&["hooks"]).contains(&format!("{name} (off)")));
        assert!(repo.good(&["status"]).contains(words));
        assert!(repo.good(&["upgrade"]).contains("already up to date"));

        repo.good(&["hooks", name, "--yes"]);
        let on = repo.read(".claude/settings.json").unwrap();
        let json = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
        assert_eq!(json(&on), json(&before));
        assert_eq!(repo.read(".undercar.toml").unwrap(), config);
    }
    repo.good(&["hooks", "task", "file_open", "finish", "--remove", "--yes"]);
    let off = repo.read(".undercar.toml").unwrap();
    assert!(
        off.ends_with("task = false\nfile_open = false\nfinish = false\n"),
        "{off}"
    );
    assert_eq!(repo.read(".claude/settings.json"), None);

    // A person can also edit the setting and let `upgrade` do the rest.
    repo.good(&["hooks", "task", "file_open", "finish", "--yes"]);
    repo.write(".undercar.toml", &off);
    repo.good(&["upgrade", "--yes"]);
    assert_eq!(repo.read(".claude/settings.json"), None);

    let (good, text) = repo.run(&["hooks", "on_save"]);
    assert!(!good && text.contains("Use one of task"), "{text}");
}
