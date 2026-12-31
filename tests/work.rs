//! How a person wants agents to work: what an agent sees of it, and what it is told of the rest.
use std::{fs, path::Path, process::Command};

fn run(home: &Path, origin: &str, args: &[&str]) -> (bool, String) {
    let folder = home.join("project");
    fs::create_dir_all(&folder).unwrap();
    let git = |args: &[&str]| {
        let done = Command::new("git").args(args).current_dir(&folder).output();
        assert!(done.unwrap().status.success());
    };
    git(&["init", "-q"]);
    git(&["config", "remote.origin.url", origin]);
    let mut command = Command::new(env!("CARGO_BIN_EXE_undercar"));
    let command = command.arg("work").args(args).current_dir(folder);
    let out = command.env("UNDERCAR_HOME", home).output().unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.success(), String::from_utf8(text).unwrap())
}

const SHOP: &str = "git@example.com:Acme/shop.git";

#[test]
fn a_project_of_its_own_comes_first_and_only_there() {
    let home = tempfile::tempdir().unwrap();
    let (good, text) = run(home.path(), SHOP, &[]);
    assert!(good && text.contains("undercar work --new"), "{text}");
    assert!(run(home.path(), SHOP, &["--new"]).0);
    assert!(!run(home.path(), SHOP, &["--new"]).0, "never replaced");
    let (_, text) = run(home.path(), SHOP, &[]);
    assert!(text.contains("Nothing is filled in"), "{text}");
    fs::write(
        home.path().join("work.yaml"),
        "ask: Before a merge\nhelpers: 3\nheavy_runs: 1\nprojects:\n  acme/shop:\n    may: [Merge]\n    helpers: 5\n",
    )
    .unwrap();
    let (_, text) = run(home.path(), SHOP, &[]);
    let begin = "In acme/shop, before what holds everywhere:\n- Without asking: Merge\nEverywhere:\n- Ask first: Before a merge\nAt the same time, start at most 5 helpers and run at most 1 full test run or large build, counting";
    assert!(text.starts_with(begin), "{text}");
    assert!(text.contains("It gives no permission"), "{text}");
    // Who signs in at the server is nobody's business.
    let (_, text) = run(home.path(), "https://me:hunter2@example.com/acme/shop", &[]);
    assert!(text.contains("- Without asking: Merge"), "{text}");
    let (_, text) = run(home.path(), "https://me:hunter2@example.com/a/b", &[]);
    assert!(
        text.contains("This is a/b.") && !text.contains("hunter2"),
        "{text}"
    );
    // Another repository can't get at what one project allows.
    let (_, text) = run(home.path(), "https://example.com/more/acme/shop", &[]);
    assert!(
        text.starts_with("- Ask first") && !text.contains("Without asking"),
        "{text}"
    );
    assert!(text.contains("lines of their own: acme/shop"), "{text}");
    assert!(!home.path().join("log").exists());
}

#[test]
fn a_line_that_is_lost_is_said_and_a_password_is_not() {
    let home = tempfile::tempdir().unwrap();
    for (bad, says) in [
        (
            "never: ['log in with password: hunter2']",
            "line 1 of never: looks as if",
        ),
        ("never: [fine, Never: this]", "line 2 of never: is left out"),
        ("nevr: [hunter2]", "nevr: is no known field"),
        ("helpers: many", "helpers: is left out"),
        ("helpers: 0", "helpers: is left out"),
        ("projects: [acme/shop]", "projects: is left out"),
        ("projects: {acme/shop: hunter2}", "acme/shop is left out"),
        (
            "projects: {acme/shop: {projects: {}}}",
            "projects: of acme/shop is no known",
        ),
        (
            "projects: {shop: {never: x}}",
            "a project is called OWNER/NAME",
        ),
        ("never: [hunter2", "no valid YAML"),
        ("hunter2", "has to hold fields"),
    ] {
        fs::write(home.path().join("work.yaml"), bad).unwrap();
        let (_, text) = run(home.path(), SHOP, &[]);
        assert!(
            text.contains(says) && !text.contains("hunter2"),
            "{bad}: {text}"
        );
    }
}

#[test]
fn a_file_among_the_old_data_moves_beside_the_guides_and_stays_in_use() {
    let home = tempfile::tempdir().unwrap();
    let old = home.path().join(".local/share/undercar/work.yaml");
    let new = home.path().join(".config/undercar/work.yaml");
    fs::create_dir_all(old.parent().unwrap()).unwrap();
    fs::write(&old, "ask: Before a merge\n").unwrap();
    let look = |args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_undercar"));
        let command = command.arg("work").args(args).current_dir(home.path());
        let command = command.env("HOME", home.path()).env_remove("UNDERCAR_HOME");
        let command = command
            .env_remove("XDG_DATA_HOME")
            .env_remove("XDG_CONFIG_HOME");
        let out = command.output().unwrap();
        let text = [out.stdout, out.stderr].concat();
        (out.status.success(), String::from_utf8(text).unwrap())
    };
    // Also when the first command would make a new one.
    let (good, text) = look(&["--new"]);
    assert!(!good && text.contains("already there"), "{text}");
    for _ in 0..2 {
        let (good, text) = look(&[]);
        assert!(good && text.contains("Ask first: Before a merge"), "{text}");
        assert!(text.contains(new.to_str().unwrap()), "{text}");
        assert!(new.exists() && !old.exists());
    }
}

#[test]
fn an_agent_hears_that_two_files_differ() {
    let home = tempfile::tempdir().unwrap();
    let at = |place: &str, text: &str| {
        let file = home.path().join(place).join("undercar/work.yaml");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    };
    at(".local/share", "never: [Zebra]\n");
    at(".config", "never: [Yak]\n");
    let folder = home.path().join("project");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join(".undercar.toml"),
        "name = \"acme/shop\"\nproduct = \"AS\"\nnotes = \"notes\"\n",
    )
    .unwrap();
    let who = ["-c", "user.name=a", "-c", "user.email=a@b.c"];
    for args in [&["init", "-q"][..], &["add", "."], &["commit", "-qm", "x"]] {
        let mut git = Command::new("git");
        let done = git.args(who).args(args).current_dir(&folder).status();
        assert!(done.unwrap().success());
    }
    let input = home.path().join("input.json");
    let event = serde_json::json!({
        "hook_event_name": "UserPromptSubmit", "session_id": "s", "cwd": folder, "prompt": "Go",
    });
    fs::write(&input, event.to_string()).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_undercar"));
    let command = command.arg("hook").current_dir(&folder);
    let command = command.env("HOME", home.path()).env_remove("UNDERCAR_HOME");
    let command = command
        .env_remove("XDG_DATA_HOME")
        .env_remove("XDG_CONFIG_HOME")
        .stdin(fs::File::open(&input).unwrap());
    let out = command.output().unwrap();
    let text = String::from_utf8([out.stdout, out.stderr].concat()).unwrap();
    assert!(text.contains("cannot tell which file counts"), "{text}");
    assert!(!text.contains("Zebra") && !text.contains("Yak"), "{text}");
}
