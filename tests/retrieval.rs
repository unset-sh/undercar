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
    assert!(bytes <= 8192);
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

#[test]
fn standalone_selectors_and_prose_queries_are_distinct() {
    let commit = git(&["rev-parse", "HEAD"]);
    let path = "docs/DSG-001-minimal-rust-notes-index.md";
    let output = cli()
        .args([
            commit.trim(),
            "--path",
            path,
            "DSG-001",
            path,
            "DSG-999",
            "Which dependencies does DSG-001 compare?",
            "Which dependencies are in docs/DSG-001-minimal-rust-notes-index.md",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let rows: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0]["hits"], rows[1]["hits"]);
    assert_eq!(rows[0]["hits"][0]["start"], 1);
    assert_eq!(rows[0]["hits"][0]["id"], "DSG-001");
    assert_eq!(rows[0]["hits"][0]["status"], "proposed");
    assert_eq!(rows[2]["hits"], serde_json::json!([]));
    for row in &rows[3..] {
        assert!(
            row["hits"].as_array().unwrap().iter().any(|hit| hit["text"]
                .as_str()
                .unwrap()
                .contains("Dependencies and operations")),
            "{}",
            row["question"]
        );
    }
}

fn note_fixture() -> (tempfile::TempDir, String) {
    let fixture = tempfile::tempdir().unwrap();
    let dir = fixture.path();
    let run = |args: &[&str]| {
        let out = Command::new("git")
            .current_dir(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{:?}", out.stderr);
        String::from_utf8(out.stdout).unwrap()
    };
    run(&["init", "-q"]);
    let note = |id: &str, extra: &str| {
        format!(
            "---\nid: '{id}'\nkind: specification\ntitle: Test\nscope: unset-sh/undercar\nstatus: current\n{extra}---\n# Body\n"
        )
    };
    let a = note("SPEC-001", "related: [GRAPH-001]\n") + "Rollback rollback rollback.\n";
    let map = note(
        "GRAPH-001",
        "related: [SPEC-002, SPEC-001, SPEC-002]\nrelations:\n  SPEC-002: supports\n",
    )
    .replace("specification", "concept-map")
    .replace("current", "proposed");
    for (path, text) in [
        ("a.md", a.clone()),
        ("guide.md", "# Guide\nRollback guideonly.\n".to_owned()),
        ("rule.md", "----\n\nOrdinary divider.\n".to_owned()),
        ("bad.md", "---\nid: SPEC-004\nsecretkeyword".to_owned()),
        (
            "large-guide.md",
            "guideonly ".to_owned() + &"x".repeat(8182),
        ),
        ("sections.md", ("é".repeat(2048) + "\n\n").repeat(3)),
        ("map.md", map.clone()),
        ("b.md", note("SPEC-002", "") + "Budget rollback overflow.\n"),
        (
            "big.md",
            note("SPEC-003", "")
                + "Overflow overflow overflow.\n\n# Appendix\nNeedle "
                + &"é".repeat(4096),
        ),
    ] {
        std::fs::write(dir.join(path), text).unwrap();
    }
    std::fs::write(dir.join("duplicate.md"), &a).unwrap();
    std::fs::write(dir.join("lib.rs"), "fn rollback() {\n    restore();\n}\n").unwrap();
    std::fs::write(
        dir.join("checks.rs"),
        "#[test]\nfn rollback_test_covers_restore() {}\n// rollback tests\n",
    )
    .unwrap();
    run(&["add", "."]);
    run(&[
        "-c",
        "user.name=Fixture",
        "-c",
        "user.email=fixture@example.invalid",
        "commit",
        "--no-gpg-sign",
        "-qm",
        "Fixture",
    ]);
    let sha = run(&["rev-parse", "HEAD"]);
    std::fs::write(dir.join("a.md"), "uncommitted").unwrap();
    (fixture, sha.trim().to_owned())
}

fn note_query(dir: &std::path::Path, sha: &str, extra: &[&str], query: &[&str]) -> Value {
    let out = cli()
        .current_dir(dir)
        .args([sha, "--path", "a.md", "--path", "map.md"])
        .args(extra)
        .args(query)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice::<Value>(&out.stdout).unwrap()
}

#[test]
fn structured_lookup_uses_only_approved_committed_notes() {
    let (fixture, sha) = note_fixture();
    let dir = fixture.path();
    let a = std::fs::read_to_string(dir.join("duplicate.md")).unwrap();
    let map = std::fs::read_to_string(dir.join("map.md")).unwrap();
    let lookup = |id: &str, extra: &[&str]| note_query(dir, &sha, extra, &["--note", id]);
    let all = ["--path", "b.md", "--include-status", "proposed"];
    let row = lookup("SPEC-001", &all);
    assert_eq!(row["hits"].as_array().unwrap().len(), 2);
    assert_eq!(row["hits"][0]["text"], a);
    assert_eq!(row["hits"][1]["text"], map);
    assert_eq!(row["hits"][1]["end"], map.lines().count());
    let row = lookup("GRAPH-001", &all);
    assert_eq!(row["hits"][1]["id"], "SPEC-002");
    assert_eq!(row["hits"][1]["relation"], "supports");
    assert_eq!(row["hits"][2]["id"], "SPEC-001");
    assert_eq!(row["incomplete"], false);
    assert_eq!(
        lookup("GRAPH-001", &all[..2])["hits"],
        serde_json::json!([])
    );
    // The proposed map is selected but one of its members is outside the approved paths.
    let withheld = lookup("SPEC-001", &all[2..]);
    assert_eq!(withheld["hits"], serde_json::json!([]));
    assert_eq!(withheld["source_bytes"], 0);
    assert_eq!(withheld["incomplete"], true);
    assert!(!withheld.to_string().contains("GRAPH-001"));
    let restricted = lookup("GRAPH-001", &all[2..]);
    assert_eq!(restricted["incomplete"], true);
    assert!(!restricted.to_string().contains("SPEC-002"));
    let duplicate = cli()
        .current_dir(dir)
        .args([
            sha.trim(),
            "--path",
            "a.md",
            "--path",
            "duplicate.md",
            "--note",
            "SPEC-001",
        ])
        .output()
        .unwrap();
    assert!(!duplicate.status.success());
    assert!(duplicate.stdout.is_empty());
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("duplicate note ID"));
}

#[test]
fn structured_search_ranks_visible_notes_then_expands_only_the_winner() {
    let (fixture, sha) = note_fixture();
    let dir = fixture.path();
    let all = ["--path", "b.md", "--include-status", "proposed"];
    let search =
        |question: &str, extra: &[&str]| note_query(dir, &sha, extra, &["--structured", question]);
    for (question, id) in [
        ("How does rollback work?", "SPEC-001"),
        (" Budget? ", "SPEC-002"),
    ] {
        let mut expected = note_query(dir, &sha, &all, &["--note", id]);
        expected["question"] = question.into();
        assert_eq!(search(question, &all), expected);
    }
    // With the proposed map hidden, the weaker eligible match must win.
    assert_eq!(search("rollback", &all[..2])["hits"][0]["id"], "SPEC-002");
    for row in [search("nomatchxyz", &all), search("rollback", &all[2..])] {
        assert_eq!(row["hits"], serde_json::json!([]));
        assert_eq!(row["source_bytes"], 0);
        assert_eq!(row["incomplete"], false);
        assert!(!row.to_string().contains("GRAPH-001"));
    }
    // An oversized winner must not fall back to the smaller matching note.
    let big = search("Overflow", &["--path", "big.md", "--path", "b.md"]);
    assert_eq!(big["hits"], serde_json::json!([]));
    assert_eq!(big["incomplete"], true);
}

#[test]
fn structured_search_ranks_a_match_inside_an_oversized_block() {
    let (fixture, sha) = note_fixture();
    let query = |args: &[&str]| note_query(fixture.path(), &sha, &["--path", "big.md"], args);
    let ordinary = query(&["Needle"]);
    assert_eq!(ordinary["hits"], serde_json::json!([]));

    let result = query(&["--structured", "Needle"]);
    assert_eq!(result["incomplete"], true);
    assert_eq!(result["source_bytes"], 0);
    assert_eq!(result["hits"], serde_json::json!([]));
    assert_eq!(query(&["--structured", "absentword"])["incomplete"], false);
}

#[test]
fn ordinary_search_fits_two_complete_groups_at_the_byte_limit() {
    let (fixture, sha) = note_fixture();
    let row = note_query(
        fixture.path(),
        &sha,
        &["--path", "sections.md"],
        &["sections.md"],
    );
    assert_eq!(row["source_bytes"], 8192);
    assert_eq!(row["hits"].as_array().unwrap().len(), 2);
    assert_eq!(row["hits"][1]["start"], 3);
}

#[test]
fn unified_ranks_documents_and_visible_notes_with_one_hop() {
    let (fixture, sha) = note_fixture();
    let search = |extra: &[&str], question: &str| {
        note_query(fixture.path(), &sha, extra, &["--unified", question])
    };
    let paths = [
        "--path",
        "guide.md",
        "--path",
        "b.md",
        "--include-status",
        "proposed",
    ];
    let row = search(&paths, " rollback ");
    assert_eq!(row["question"], " rollback ");
    let hits = row["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 3);
    assert_eq!(row["incomplete"], false);
    let note = hits.iter().find(|h| h["id"] == "SPEC-001").unwrap();
    assert_eq!(note["source_type"], "note");
    assert!(note["text"].as_str().unwrap().starts_with("---"));
    assert!(hits.iter().any(|h| h["id"] == "GRAPH-001"));
    assert!(!hits.iter().any(|h| h["id"] == "SPEC-002"));
    let doc = hits
        .iter()
        .find(|h| h["source_type"] == "document")
        .unwrap();
    assert_eq!(doc["text"], "# Guide\nRollback guideonly.\n");
    assert_eq!(doc["start"], 1);
    assert_eq!(doc["end"], 2);
    let bytes: usize = hits
        .iter()
        .flat_map(|h| h["text"].as_str().unwrap().lines())
        .map(str::len)
        .sum();
    assert_eq!(row["source_bytes"], bytes);
    let hidden = search(&paths[..2], "rollback");
    assert_eq!(hidden["hits"].as_array().unwrap().len(), 1);
    assert_eq!(hidden["hits"][0]["path"], "guide.md");
    assert!(!hidden.to_string().contains("GRAPH-001"));
    let miss = search(&paths, "nohitsxyz");
    assert_eq!(miss["hits"], serde_json::json!([]));
    assert_eq!(miss["incomplete"], false);
}

#[test]
fn unified_shares_byte_limit_and_rejects_broken_headers() {
    let (fixture, sha) = note_fixture();
    let row = note_query(
        fixture.path(),
        &sha,
        &["--path", "guide.md", "--path", "large-guide.md"],
        &["--unified", "guideonly"],
    );
    assert_eq!(row["hits"].as_array().unwrap().len(), 1);
    assert_eq!(row["incomplete"], true);
    assert!(row["source_bytes"].as_u64().unwrap() <= 8192);
    let mixed = note_query(
        fixture.path(),
        &sha,
        &["--path", "large-guide.md", "--path", "b.md"],
        &["--unified", "guideonly budget"],
    );
    assert_eq!(mixed["hits"].as_array().unwrap().len(), 1);
    assert_eq!(mixed["incomplete"], true);
    assert!(mixed["source_bytes"].as_u64().unwrap() <= 8192);
    let oversized = note_query(
        fixture.path(),
        &sha,
        &["--path", "big.md"],
        &["--unified", "Needle"],
    );
    assert_eq!(oversized["hits"], serde_json::json!([]));
    assert_eq!(oversized["incomplete"], true);
    let bad = cli()
        .current_dir(fixture.path())
        .args([
            &sha,
            "--unified",
            "--path",
            "guide.md",
            "--path",
            "bad.md",
            "secretkeyword",
        ])
        .output()
        .unwrap();
    assert!(!bad.status.success());
    assert!(bad.stdout.is_empty());
}

#[test]
fn unified_accepts_a_document_starting_with_a_thematic_break() {
    let (fixture, sha) = note_fixture();
    let row = note_query(
        fixture.path(),
        &sha,
        &["--path", "rule.md"],
        &["--unified", "divider"],
    );
    assert_eq!(row["hits"][0]["source_type"], "document");
    assert_eq!(row["hits"][0]["text"], "----\n\nOrdinary divider.\n");
}

#[test]
fn task_uses_only_approved_pinned_code_for_implementation_questions() {
    let (fixture, sha) = note_fixture();
    let dir = fixture.path();
    std::fs::write(dir.join("lib.rs"), "uncommitted").unwrap();
    let docs = ["--path", "guide.md"];
    let mixed = [
        "--path",
        "guide.md",
        "--code",
        "lib.rs",
        "--code",
        "checks.rs",
    ];
    let query = |paths: &[&str], q: &str| note_query(dir, &sha, paths, &["--task", q]);
    let q = "Where is rollback defined?";
    let plain = query(&docs, q);
    assert_eq!(plain["hits"][0]["source_type"], "document");
    let row = query(&mixed, q);
    assert_eq!(row["hits"][0]["source_type"], "code");
    assert_eq!(
        row["hits"][0]["text"],
        "fn rollback() {\n    restore();\n}\n"
    );
    assert_eq!(row["hits"][0]["end"], 3);
    assert!(!row.to_string().contains("GRAPH-001"));
    let question = "What is the rollback guide?";
    assert_eq!(query(&docs, question), query(&mixed, question));
    let tests = query(&mixed, "Which tests cover rollback?");
    assert_eq!(tests["hits"][0]["path"], "checks.rs");
    assert_eq!(tests["hits"].as_array().unwrap().len(), 3);
}

#[test]
fn code_paths_require_task_mode_and_cannot_bypass_note_checks() {
    let (fixture, sha) = note_fixture();
    for args in [
        ["--unified", "--code", "lib.rs"],
        ["--task", "--code", "a.md"],
        ["--task", "--code", "../lib.rs"],
    ] {
        let out = cli()
            .current_dir(fixture.path())
            .args([&sha, "--path", "guide.md"])
            .args(args)
            .arg("Where is rollback?")
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn task_preserves_one_hop_and_shared_budget() {
    let (fixture, sha) = note_fixture();
    let paths = [
        "--path",
        "b.md",
        "--include-status",
        "proposed",
        "--code",
        "lib.rs",
    ];
    let row = note_query(
        fixture.path(),
        &sha,
        &paths,
        &["--task", "Where is rollback?"],
    );
    let hits = row["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[0]["source_type"], "code");
    assert_eq!(hits[1]["id"], "SPEC-001");
    assert_eq!(hits[2]["id"], "GRAPH-001");
    let large = note_query(
        fixture.path(),
        &sha,
        &["--path", "large-guide.md", "--code", "lib.rs"],
        &["--task", "Where is rollback guideonly?"],
    );
    assert_eq!(large["hits"].as_array().unwrap().len(), 1);
    assert_eq!(large["incomplete"], true);
    assert_eq!(
        large["source_bytes"],
        hits[0]["text"]
            .as_str()
            .unwrap()
            .lines()
            .map(str::len)
            .sum::<usize>()
    );
    let doc_only = note_query(
        fixture.path(),
        &sha,
        &["--path", "guide.md", "--code", "missing.rs"],
        &["--task", "What is guideonly?"],
    );
    assert_eq!(doc_only["hits"][0]["path"], "guide.md");
}

#[test]
fn routing_terms_alone_do_not_reserve_code_slots() {
    let (fixture, sha) = note_fixture();
    for question in [
        "Which test covers frobnication?",
        "Which tests cover frobnication?",
    ] {
        let query = |paths: &[&str]| note_query(fixture.path(), &sha, paths, &["--task", question]);
        assert_eq!(
            query(&["--path", "guide.md", "--code", "checks.rs"]),
            query(&["--path", "guide.md"])
        );
    }
}
