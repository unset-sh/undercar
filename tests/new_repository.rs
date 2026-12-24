//! What a person wrote down for new repositories: what an agent gets, and what the commands send.
use std::{fs, path::Path, process::Command};

fn run(home: &Path, args: &[&str]) -> (bool, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_undercar"));
    let command = command.arg("github").args(args).current_dir(home);
    let out = command.env("UNDERCAR_HOME", home).output().unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.success(), String::from_utf8(text).unwrap())
}

const WISHES: &str = r#"
visibility: private
starts_with:
  - LICENSE: MIT
repository:
  has_wiki: false
  squash_merge_commit_title: PR_TITLE
  private: false
  $(touch hacked): true
labels:
  - {name: "it's $(touch hacked)", color: "0052cc"}
  - {color: "d93f0b"}
turn_on: [vulnerability-alerts, everything]
rulesets:
  - name: Keep history
    target: branch
    enforcement: active
    conditions: {ref_name: {include: ["~DEFAULT_BRANCH"], exclude: []}}
    rules: [{type: deletion}]
agents: Only a person merges
colour: blue
"#;

#[test]
fn a_new_file_is_a_template_and_is_never_replaced() {
    let home = tempfile::tempdir().unwrap();
    let (good, text) = run(home.path(), &[]);
    assert!(good && text.contains("undercar github --new"), "{text}");
    assert!(run(home.path(), &["--new"]).0);
    assert!(run(home.path(), &["acme/shop"]).0);
    let file = home.path().join("github.yaml");
    fs::write(&file, WISHES).unwrap();
    assert!(!run(home.path(), &["--new"]).0);
    assert_eq!(fs::read_to_string(&file).unwrap(), WISHES);
    // The name of a private repository stays out of the log, which can be public.
    assert!(!home.path().join("log").exists());
}

#[test]
fn what_is_left_out_is_named() {
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join("github.yaml"), WISHES).unwrap();
    let (good, text) = run(home.path(), &["acme/shop"]);
    assert!(good, "{text}");
    let (plan, left) = text.split_once("## Left out").unwrap();
    for word in [
        "private under",
        "$(touch",
        "1 under labels",
        "everything",
        "colour",
    ] {
        assert!(left.contains(word), "{word}: {text}");
    }
    assert!(
        !plan.contains("\"private\"") && !plan.contains("everything"),
        "{plan}"
    );
    assert!(plan.contains("- LICENSE: MIT") && plan.contains("- Only a person merges"));
    for bad in ["shop", "acme/shop;ls", "-x/shop", "a/b/c", "acme/$(ls)"] {
        assert!(!run(home.path(), &[&format!("./{bad}")]).0);
        assert!(!run(home.path(), &["--", bad]).0, "{bad}");
    }
    fs::write(home.path().join("github.yaml"), "repository: [secret-word").unwrap();
    let (good, text) = run(home.path(), &[]);
    assert!(!good && !text.contains("secret-word"), "{text}");
}

/// Runs the commands in a shell with a stand-in for `gh`, which writes down what it was sent.
#[cfg(unix)]
#[test]
fn the_commands_send_what_the_file_says() {
    use serde_json::{Value, json};
    use std::os::unix::fs::PermissionsExt;
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join("github.yaml"), WISHES).unwrap();
    let (_, text) = run(home.path(), &["acme/shop"]);
    // The commands with what belongs to them, without the text around.
    let mut script = String::new();
    let mut inside = false;
    for line in text.lines() {
        if inside || line.starts_with("gh ") {
            script += &format!("{line}\n");
            inside = line.ends_with("<<'JSON'") || (inside && line != "JSON");
        }
    }
    let gh = home.path().join("gh");
    let stand_in =
        "#!/bin/sh\necho \"> $*\" >> sent\ncase \"$*\" in *--input*) cat >> sent;; esac\n";
    fs::write(&gh, stand_in).unwrap();
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!(
        "{}:{}",
        home.path().display(),
        std::env::var("PATH").unwrap()
    );
    let mut shell = Command::new("sh");
    let shell = shell.args(["-ec", &script]).current_dir(home.path());
    assert!(shell.env("PATH", path).status().unwrap().success());
    assert!(!home.path().join("hacked").exists());
    let sent = fs::read_to_string(home.path().join("sent")).unwrap();
    let calls: Vec<_> = sent[2..].split("\n> ").collect();
    let body = |start: &str| -> Value {
        let call = calls.iter().find(|c| c.starts_with(start));
        let call = call.unwrap_or_else(|| panic!("{start}: {sent}"));
        serde_json::from_str(call.split_once('\n').unwrap().1).unwrap()
    };
    assert_eq!(calls[0], "repo create acme/shop --private");
    assert_eq!(
        body("api --method PATCH repos/acme/shop "),
        json!({"has_wiki": false, "squash_merge_commit_title": "PR_TITLE"})
    );
    assert_eq!(
        body("api --method POST repos/acme/shop/labels ")["name"],
        "it's $(touch hacked)"
    );
    let ruleset = body("api --method POST repos/acme/shop/rulesets ");
    assert_eq!(
        ruleset["conditions"]["ref_name"]["include"][0],
        "~DEFAULT_BRANCH"
    );
    let plain = "api --method PUT repos/acme/shop/vulnerability-alerts";
    assert!(calls.contains(&plain), "{sent}");
    let check = "api repos/acme/shop --jq {has_wiki, squash_merge_commit_title}";
    assert!(calls.contains(&check), "{sent}");
}
