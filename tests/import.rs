//! `undercar import`: other people's commands come in only one by one, with a person's yes.
use std::{fs, path::PathBuf, process::Command};

struct World(tempfile::TempDir);

const HOOKS: &str = r#"
exclude: ^vendor/
repos:
  - repo: https://example.com/org/lints
    rev: v1.0
    hooks:
      - id: spaces
        args: [--all]
        env: {TOKEN: x}
      - id: unknown
  - repo: https://example.com/org/gone
    rev: v1.0
    hooks: [{id: lost}]
  - repo: local
    hooks:
      - {id: script, name: script, entry: ./run.sh, language: script}
      - id: fmt
        name: "fmt \e[2K"
        entry: "cargo fmt\u202e"
        language: system
        stages: [push]
"#;

impl World {
    /// `app` can take over what `other` uses. The servers are folders, so no network is used.
    fn new() -> Self {
        let world = Self(tempfile::tempdir().unwrap());
        let config = format!(
            "[user]\nname = t\nemail = t@example.com\n[protocol \"file\"]\nallow = always\n[url \"file://{}/\"]\ninsteadOf = https://example.com/\n",
            world.path("server").display()
        );
        fs::write(world.path("gitconfig"), config).unwrap();
        let offered = "- id: spaces\n  name: spaces\n  entry: trim\n  language: python\n  stages: [pre-commit]\n";
        world.repository("server/org/lints", &[(".pre-commit-hooks.yaml", offered)]);
        world.git("server/org/lints", &["tag", "v1.0"]);
        world.repository(
            "other",
            &[(".pre-commit-config.yaml", HOOKS), ("run.sh", "true\n")],
        );
        world.repository("app", &[]);
        world.undercar(&["init", "--product", "AB", "--yes"]);
        world
    }

    fn path(&self, at: &str) -> PathBuf {
        self.0.path().join(at)
    }

    fn repository(&self, at: &str, files: &[(&str, &str)]) {
        fs::create_dir_all(self.path(at)).unwrap();
        for (name, text) in files {
            fs::write(self.path(at).join(name), text).unwrap();
        }
        self.git(at, &["init", "--quiet"]);
        self.git(at, &["add", "."]);
        self.git(at, &["commit", "--quiet", "--allow-empty", "-m", "x"]);
    }

    fn git(&self, at: &str, args: &[&str]) -> String {
        let mut git = Command::new("git");
        git.args(args).current_dir(self.path(at));
        git.env("GIT_CONFIG_GLOBAL", self.path("gitconfig"));
        let out = git.output().unwrap();
        assert!(out.status.success(), "{args:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    fn set_up(&self, command: &mut Command) -> String {
        command.current_dir(self.path("app"));
        command.env("GIT_CONFIG_GLOBAL", self.path("gitconfig"));
        command.env("UNDERCAR_HOME", self.path("home"));
        let out = command.output().unwrap();
        let text = [&out.stdout[..], &out.stderr[..]].concat();
        String::from_utf8(text).unwrap()
    }

    /// As an agent runs it.
    fn undercar(&self, args: &[&str]) -> String {
        let mut command = Command::new(env!("CARGO_BIN_EXE_undercar"));
        self.set_up(command.args(args).env("CLAUDECODE", "1"))
    }

    /// As a person at a terminal runs it, who types these answers.
    #[cfg(target_os = "linux")]
    fn typed(&self, args: &str, answers: &str) -> String {
        let agents = [
            "CLAUDECODE",
            "CODEX_THREAD_ID",
            "CODEX_SANDBOX_NETWORK_DISABLED",
        ];
        let mut command = Command::new("script");
        for key in agents.iter().chain(&["CURSOR_AGENT", "GEMINI_CLI"]) {
            command.env_remove(key);
        }
        let line = format!("{} {args}", env!("CARGO_BIN_EXE_undercar"));
        command.args(["-qec", &line, "/dev/null"]);
        // Only Git and the system's programs, so that some that agents need are missing.
        let path = std::env::var_os("PATH").unwrap();
        let mut all = std::env::split_paths(&path);
        let git = all.find(|folder| folder.join("git").is_file()).unwrap();
        let few = [git, "/usr/bin".into(), "/bin".into()];
        command.env("PATH", std::env::join_paths(few).unwrap());
        use std::io::Write;
        // The input stays open until the end, because `script` waits longer once it closes.
        let (input, mut keyboard) = std::io::pipe().unwrap();
        keyboard.write_all(answers.as_bytes()).unwrap();
        self.set_up(command.stdin(input))
    }

    fn settings(&self) -> Option<String> {
        fs::read_to_string(self.path("app/prek.toml")).ok()
    }
}

#[test]
fn an_agent_sees_what_is_here_and_adds_nothing() {
    let world = World::new();
    let said = world.undercar(&["import", "hooks", "../other"]);
    for part in [
        "offers 1",
        "runs: cargo fmt\\u{202e}\n",
        "spaces, unknown from https://example.com/org/lints at v1.0, because it is fetched only when a person runs this",
        "Nothing was added. An agent runs this",
        "undercar import hooks ../other",
    ] {
        assert!(said.contains(part), "{part}\n---\n{said}");
    }
    assert!(!said.contains('\u{1b}') && !said.contains('\u{202e}'));
    let said = world.undercar(&["import", "hooks", "https://example.com/org/lints"]);
    assert!(said.contains("only a person at a terminal can do that"));
    assert_eq!(world.settings(), None);
}

#[test]
#[cfg(target_os = "linux")]
fn a_person_sees_what_each_hook_runs() {
    let world = World::new();
    let said = world.typed("import hooks ../other", "\n\n");
    let said = said.replace('\r', "");
    let commit = world.git("server/org/lints", &["rev-parse", "HEAD"]);
    for part in [
        "offers 2",
        "hook spaces\n  runs: trim --all\n  as: python\n  when: pre-commit\n",
        &format!("https://example.com/org/lints at {commit}, which is v1.0 now"),
        "left out: env",
        "exclude at the top of .pre-commit-config.yaml",
        "unknown, which https://example.com/org/lints does not offer",
        "lost from https://example.com/org/gone: ",
        "script, which needs run.sh from other",
        "Nothing was added.",
    ] {
        assert!(said.contains(part), "{part}\n---\n{said}");
    }
}

#[test]
#[cfg(target_os = "linux")]
fn a_person_chooses_each_hook() {
    let world = World::new();
    let said = world.typed("import hooks ../other", "\n\n");
    assert!(said.contains("Nothing was added."), "{said}");
    assert_eq!(world.settings(), None);

    let said = world.typed("import hooks ../other", "y\nn\n");
    assert!(said.contains("prek install -t pre-commit."), "{said}");
    let settings = world.settings().unwrap();
    let commit = world.git("server/org/lints", &["rev-parse", "HEAD"]);
    assert!(settings.contains(&format!("rev = \"{commit}\"  # frozen: v1.0")));
    assert!(settings.contains("stages = [\"pre-commit\"]"), "{settings}");
    for absent in ["TOKEN", "cargo fmt", "undercar:"] {
        assert!(!settings.contains(absent), "{absent}\n{settings}");
    }

    let said = world.typed("import hooks ../other", "y\n");
    assert!(
        said.contains("hook spaces, which is here already"),
        "{said}"
    );
    assert!(said.contains("prek install -t pre-push."), "{said}");
    let settings = world.settings().unwrap();
    assert!(settings.contains("cargo fmt"));
    settings.parse::<toml_edit::DocumentMut>().unwrap();
    // They belong to the person now, so Undercar leaves them when it goes.
    world.undercar(&["remove", "--yes"]);
    assert_eq!(world.settings(), Some(settings));
}

#[test]
#[cfg(target_os = "linux")]
fn a_person_takes_over_what_agents_are_told_about_tools() {
    let world = World::new();
    let config = world.path("app/.undercar.toml");
    let bare = fs::read_to_string(&config).unwrap();
    let tools = "\n[tools]\nchecks = [\"make check\"]\nmystery = [\"x\"]\n";
    let theirs = format!("{bare}{tools}");
    world.repository("third", &[(".undercar.toml", theirs.as_str())]);
    let said = world.typed("import all ../third", "y\n");
    assert!(said.contains("tells agents: make check"), "{said}");
    assert!(said.contains("tool mystery, which this Undercar does not know"));
    assert!(said.contains("has no settings of prek or pre-commit"));
    let agents = fs::read_to_string(world.path("app/AGENTS.md")).unwrap();
    assert!(agents.contains("make check") && !agents.contains("mystery"));
    let said = world.undercar(&["import", "tools", "../third"]);
    assert!(said.contains("tool checks, which is set up here already"));
}

#[test]
fn a_source_has_to_be_one_that_can_be_named() {
    let world = World::new();
    let said = world.undercar(&["import", "hooks", "./nowhere"]);
    assert!(said.contains("is not a folder, a connected repository or an address"));
}

#[test]
#[cfg(target_os = "linux")]
fn a_person_is_asked_and_a_script_says_yes() {
    let world = World::new();
    let config = world.path("app/.undercar.toml");
    let said = world.undercar(&["remove"]);
    assert!(said.contains("delete .undercar.toml") && said.contains("add --yes"));
    let said = world.typed("remove", "\n\n");
    assert!(said.contains("Make these changes? [y/N]"), "{said}");
    assert!(said.contains("Nothing has changed") && config.exists());
    let said = world.typed("remove", "y\n\n");
    assert!(said.contains("Done. Review it"), "{said}");
    assert!(!config.exists());
    // The answer about the repository is not one about this machine.
    let said = world.typed("init --product AB", "y\nn\n\n");
    assert!(config.exists() && !world.path("home/tools").exists());
    assert_eq!(said.matches("[y/N]").count(), 2, "{said}");
}
