use std::process::Command;

fn run(program: &str, args: &[&str]) -> String {
    let home = tempfile::tempdir().unwrap();
    let mut command = Command::new(program);
    let out = command.args(args).env("UNDERCAR_HOME", home.path());
    let out = out.output().unwrap();
    assert!(out.status.success(), "{:?}", out.stderr);
    String::from_utf8(out.stdout).unwrap()
}

// UN-00-04-00-220-001
#[test]
fn an_old_version_names_its_commit_and_matches_git_line_by_line() {
    const OLD: &str = "232d4f08ec2a4eeafec57627f67df5b9bf20974c";
    let path = "docs/local-installation.md";
    let source = run("git", &["show", &format!("{OLD}:{path}")]);
    let answer = run(
        env!("CARGO_BIN_EXE_undercar"),
        &["read", &format!("{path}@{OLD}")],
    );
    assert!(answer.contains(&OLD[..7]), "{answer}");
    let mut shown = 0;
    for line in answer.lines() {
        let Some((number, text)) = line.split_once("| ") else {
            continue;
        };
        let Ok(number) = number.trim().parse::<usize>() else {
            continue;
        };
        assert_eq!(source.lines().nth(number - 1), Some(text));
        shown += 1;
    }
    assert!(shown > 10, "{answer}");
}
