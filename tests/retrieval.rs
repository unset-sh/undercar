use serde_json::Value;
use std::process::Command;

fn cli() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_undercar"));
    cmd.args(["--repo", "unset-sh/undercar", "--commit"]);
    cmd
}

fn git(args: &[&str]) -> String {
    let out = Command::new("git").args(args).output().unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn returns_only_cited_git_lines_and_handles_empty_results() {
    let commit = git(&["rev-parse", "HEAD"]);
    let path = "docs/local-installation.md";
    let source = git(&["show", &format!("{}:{path}", commit.trim())]);
    let output = cli()
        .args([
            commit.trim(),
            "--path",
            path,
            "--path",
            path,
            "rollback",
            "nomatchxyz123",
            "does-not-exist.md",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    let rows: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["commit"], commit.trim());
    let hits = rows[0]["hits"].as_array().unwrap();
    assert!((1..=3).contains(&hits.len()));
    let mut bytes = 0;
    for hit in hits {
        assert_eq!(hit["path"], path);
        let first = hit["start"].as_u64().unwrap() as usize;
        let end = hit["end"].as_u64().unwrap() as usize;
        let text: String = source
            .split_inclusive('\n')
            .skip(first - 1)
            .take(end - first + 1)
            .collect();
        assert_eq!(hit["text"], text);
        bytes += text.lines().map(str::len).sum::<usize>();
    }
    assert!(bytes <= 4096);
    assert_eq!(rows[0]["source_bytes"], bytes);
    for row in &rows[1..] {
        assert!(row["hits"].as_array().unwrap().is_empty());
    }
}

#[test]
fn rejects_symbolic_revisions_and_incomplete_corpora_before_output() {
    let commit = git(&["rev-parse", "HEAD"]);
    for (rev, path) in [
        ("HEAD", "README.md"),
        (commit.trim(), "missing-file.md"),
        (commit.trim(), "../README.md"),
    ] {
        let output = cli()
            .args([rev, "--path", "README.md", "--path", path, "Undercar"])
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }
}
