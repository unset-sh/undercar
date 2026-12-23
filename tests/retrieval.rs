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

// UN-00-04-00-220-001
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
    // The last commit of the code that still held the notes.
    let commit = "2c09e918fe7fca3053f2f0f412a3fdf87ce529ba";
    let path = "undercar/00-common/UN-00-06-00-040-001-minimal-rust-notes-index.md";
    let output = cli()
        .args([
            commit,
            "--path",
            path,
            "UN-00-06-00-040-001",
            path,
            "UN-00-06-00-040-999",
            "Which dependencies does UN-00-06-00-040-001 compare?",
            "Which dependencies are in undercar/00-common/UN-00-06-00-040-001-minimal-rust-notes-index.md",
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
    assert_eq!(rows[0]["hits"][0]["id"], "UN-00-06-00-040-001");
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

fn fixture_git(dir: &std::path::Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{:?}", out.stderr);
    String::from_utf8(out.stdout).unwrap()
}

fn note_fixture() -> (tempfile::TempDir, String) {
    let fixture = tempfile::tempdir().unwrap();
    let dir = fixture.path();
    let run = |args: &[&str]| fixture_git(dir, args);
    run(&["init", "-q"]);
    let note = |id: &str, extra: &str| {
        format!(
            "---\nid: 01a28b06-1b78-7707-8f3c-74f5967f2faa\nata: {id}\ntitle: Test\nscope: unset-sh/undercar\nstatus: current\n{extra}---\n# Body\n"
        )
    };
    let a = note("UN-01-02-03-210-001", "related: [UN-01-02-03-020-001]\n")
        + "Rollback rollback rollback.\n";
    let map = note(
        "UN-01-02-03-020-001",
        "related: [UN-01-02-03-210-002, UN-01-02-03-210-001, UN-01-02-03-210-002]\nrelations:\n  UN-01-02-03-210-002: supports\n",
    )
    .replace("current", "proposed");
    for (path, text) in [
        ("a.md", a.clone()),
        ("guide.md", "# Guide\nRollback guideonly.\n".to_owned()),
        ("rule.md", "----\n\nOrdinary divider.\n".to_owned()),
        (
            "bad.md",
            "---\nata: UN-01-02-03-210-004\nsecretkeyword".to_owned(),
        ),
        (
            "large-guide.md",
            "guideonly ".to_owned() + &"x".repeat(8182),
        ),
        ("sections.md", ("é".repeat(2048) + "\n\n").repeat(3)),
        ("map.md", map.clone()),
        (
            "b.md",
            note("UN-01-02-03-210-002", "") + "Budget rollback overflow.\n",
        ),
        (
            "big.md",
            note("UN-01-02-03-210-003", "")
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
    let row = lookup("UN-01-02-03-210-001", &all);
    assert_eq!(row["hits"].as_array().unwrap().len(), 2);
    assert_eq!(row["hits"][0]["text"], a);
    assert_eq!(row["hits"][1]["text"], map);
    assert_eq!(row["hits"][1]["end"], map.lines().count());
    let row = lookup("UN-01-02-03-020-001", &all);
    assert_eq!(row["hits"][1]["id"], "UN-01-02-03-210-002");
    assert_eq!(row["hits"][1]["relation"], "supports");
    assert_eq!(row["hits"][2]["id"], "UN-01-02-03-210-001");
    assert_eq!(row["incomplete"], false);
    assert_eq!(
        lookup("UN-01-02-03-020-001", &all[..2])["hits"],
        serde_json::json!([])
    );
    // The proposed map is selected but one of its members is outside the approved paths.
    let withheld = lookup("UN-01-02-03-210-001", &all[2..]);
    assert_eq!(withheld["hits"], serde_json::json!([]));
    assert_eq!(withheld["source_bytes"], 0);
    assert_eq!(withheld["incomplete"], true);
    assert!(!withheld.to_string().contains("UN-01-02-03-020-001"));
    let restricted = lookup("UN-01-02-03-020-001", &all[2..]);
    assert_eq!(restricted["incomplete"], true);
    assert!(!restricted.to_string().contains("UN-01-02-03-210-002"));
    let duplicate = cli()
        .current_dir(dir)
        .args([
            sha.trim(),
            "--path",
            "a.md",
            "--path",
            "duplicate.md",
            "--note",
            "UN-01-02-03-210-001",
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
        ("How does rollback work?", "UN-01-02-03-210-001"),
        (" Budget? ", "UN-01-02-03-210-002"),
    ] {
        let mut expected = note_query(dir, &sha, &all, &["--note", id]);
        expected["question"] = question.into();
        assert_eq!(search(question, &all), expected);
    }
    // With the proposed map hidden, the weaker eligible match must win.
    assert_eq!(
        search("rollback", &all[..2])["hits"][0]["id"],
        "UN-01-02-03-210-002"
    );
    for row in [search("nomatchxyz", &all), search("rollback", &all[2..])] {
        assert_eq!(row["hits"], serde_json::json!([]));
        assert_eq!(row["source_bytes"], 0);
        assert_eq!(row["incomplete"], false);
        assert!(!row.to_string().contains("UN-01-02-03-020-001"));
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
    let note = hits
        .iter()
        .find(|h| h["id"] == "UN-01-02-03-210-001")
        .unwrap();
    assert_eq!(note["source_type"], "note");
    assert!(note["text"].as_str().unwrap().starts_with("---"));
    assert!(hits.iter().any(|h| h["id"] == "UN-01-02-03-020-001"));
    assert!(!hits.iter().any(|h| h["id"] == "UN-01-02-03-210-002"));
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
    assert!(!hidden.to_string().contains("UN-01-02-03-020-001"));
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
    assert!(!row.to_string().contains("UN-01-02-03-020-001"));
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
    assert_eq!(hits[1]["id"], "UN-01-02-03-210-001");
    assert_eq!(hits[2]["id"], "UN-01-02-03-020-001");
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

fn refs_fixture() -> (tempfile::TempDir, String, String) {
    let (dir, code) = note_fixture();
    let put = |name: &str, text: &str| std::fs::write(dir.path().join(name), text).unwrap();
    let note = |id: &str, lines: &str, body: &str| {
        let refs = lines.split(';').map(|pair| format!(
            "  - {{repository: unset-sh/undercar, revision: '{code}', path: lib.rs, lines: [{pair}]}}\n"
        )).collect::<String>();
        format!(
            "---\nid: 01a28b06-1b78-7707-8f3c-74f5967f2faa\nata: UN-01-02-03-030-{id}\ntitle: Test\nscope: unset-sh/undercar\nstatus: current\ncode_refs:\n{refs}---\n{body}"
        )
    };
    put("one.md", &note("001", "2,3;1,2;2,3", "First\n"));
    put("two.md", &note("002", "1,1", "Second\n"));
    put(
        "hidden.md",
        &note("003", "1,1", "secret").replace("current", "proposed"),
    );
    put(
        "blocked.md",
        &note("004", "1,1", "secret").replace("status:", "related: [UN-01-02-03-030-999]\nstatus:"),
    );
    put(
        "wrong.md",
        &note("005", "1,1", "secret")
            .replace("repository: unset-sh/undercar", "repository: other/repo"),
    );
    put(
        "outside.md",
        &note("013", "1,1", "Other project")
            .replace("scope: unset-sh/undercar", "scope: other/repo"),
    );
    put("invalid.md", &note("006", "1,4", "secret"));
    put("limit.md", &note("007", "1,1", &"é".repeat(4096)));
    put("overflow.md", &note("008", "1,1", &"é".repeat(4097)));
    put("empty.md", &note("011", "1,1", ""));
    put("blank.md", &note("012", "1,1", " \t\n  \n"));
    put("many.md", &note("009", "1,1;1,2;1,3;2,2", "Four spans"));
    put(
        "linked.md",
        &note("010", "1,1", "Linked").replace("status:", "related: [UN-01-02-03-030-002]\nstatus:"),
    );
    put("lib.rs", "different revision\nline two\nline three\n");
    let git = |args: &[&str]| fixture_git(dir.path(), args);
    git(&["add", "."]);
    git(&[
        "-c",
        "user.name=Fixture",
        "-c",
        "user.email=fixture@example.invalid",
        "commit",
        "--no-gpg-sign",
        "-qm",
        "References",
    ]);
    let notes = git(&["rev-parse", "HEAD"]).trim().to_owned();
    put("lib.rs", "uncommitted");
    put("one.md", "uncommitted");
    (dir, notes, code)
}

fn refs(dir: &tempfile::TempDir, notes: &str, code: &str, args: &[&str]) -> Value {
    let out = cli()
        .current_dir(dir.path())
        .args([notes, "--code-commit", code])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn refs_use_two_pins_and_retain_all_distinct_overlaps() {
    let (dir, notes, code) = refs_fixture();
    let run = |mode, query| {
        refs(
            &dir,
            &notes,
            &code,
            &[
                "--path", "two.md", "--path", "one.md", "--code", "lib.rs", mode, query,
            ],
        )
    };
    let row = run("--refs-at", "2-2");
    assert_eq!(row["commit"], notes);
    assert_eq!(row["code_commit"], code);
    assert_eq!(row["code_path"], "lib.rs");
    assert_eq!(row["source_bytes"], 5);
    assert_eq!(row["hits"].as_array().unwrap().len(), 1);
    let hit = &row["hits"][0];
    assert_eq!(hit["text"], "First\n");
    assert_eq!(
        hit["note"],
        serde_json::json!({"path":"one.md","start":12,"end":12})
    );
    assert_eq!(hit["code_ranges"], serde_json::json!([[1, 2], [2, 3]]));
    let all = run("--refs-at", "1-1");
    assert_eq!(all["hits"][0]["id"], "UN-01-02-03-030-001");
    assert_eq!(all["hits"][1]["id"], "UN-01-02-03-030-002");
    let row = run("--refs-from", "UN-01-02-03-030-001");
    assert_eq!(row["hits"].as_array().unwrap().len(), 2);
    assert_eq!(row["hits"][0]["text"], "fn rollback() {\n    restore();\n");
    assert_eq!(row["hits"][1]["text"], "    restore();\n}\n");
    assert_eq!(row["hits"][1]["code_ranges"], serde_json::json!([[2, 3]]));
    assert_eq!(row["hits"][0]["note"]["end"], 11);
}

#[test]
fn refs_withhold_stale_unapproved_and_invisible_targets() {
    let (dir, notes, code) = refs_fixture();
    let run = |pin, file, path| {
        refs(
            &dir,
            &notes,
            pin,
            &["--path", file, "--code", path, "--refs-at", "1-1"],
        )
    };
    for row in [
        run(&notes, "one.md", "lib.rs"),
        run(&code, "one.md", "checks.rs"),
        run(&code, "hidden.md", "lib.rs"),
        run(&code, "blocked.md", "lib.rs"),
        run(&code, "wrong.md", "lib.rs"),
        refs(
            &dir,
            &notes,
            &code,
            &[
                "--path",
                "hidden.md",
                "--code",
                "lib.rs",
                "--refs-from",
                "UN-01-02-03-030-003",
            ],
        ),
    ] {
        assert_eq!(row["hits"], serde_json::json!([]));
        assert_eq!(row["source_bytes"], 0);
        assert!(!row.to_string().contains("secret"));
    }
}

#[test]
fn refs_reject_matching_notes_without_body_text() {
    let (dir, notes, code) = refs_fixture();
    for (file, id) in [
        ("empty.md", "UN-01-02-03-030-011"),
        ("blank.md", "UN-01-02-03-030-012"),
    ] {
        for (mode, query) in [("--refs-from", id), ("--refs-at", "1-1")] {
            let out = cli()
                .current_dir(dir.path())
                .args([&notes, "--code-commit", &code, "--code", "lib.rs"])
                .args(["--path", file, mode, query])
                .output()
                .unwrap();
            assert!(!out.status.success(), "{mode} accepted {file}");
            assert!(out.stdout.is_empty());
            assert!(String::from_utf8_lossy(&out.stderr).contains("invalid code reference input"));
        }
        let disjoint = refs(
            &dir,
            &notes,
            &code,
            &["--path", file, "--code", "lib.rs", "--refs-at", "2-2"],
        );
        assert_eq!(disjoint["hits"], serde_json::json!([]));
    }
}

#[test]
fn refs_reject_bad_inputs_before_output() {
    let (dir, notes, code) = refs_fixture();
    for scope in [
        &["--code", "lib.rs"][..],
        &["--code-commit", &code],
        &["--code", "lib.rs", "--code-commit", "HEAD"],
    ] {
        let out = cli()
            .current_dir(dir.path())
            .args([&notes, "--path", "one.md", "--refs-at", "1-1"])
            .args(scope)
            .output()
            .unwrap();
        assert!(!out.status.success() && out.stdout.is_empty());
        assert!(!String::from_utf8_lossy(&out.stderr).contains("panicked"));
    }
    for extra in [
        &["--refs-at", "0-1"][..],
        &["--refs-at", "3-2"],
        &["--refs-at", "1-4"],
        &["--refs-at", "1-1", "--refs-from", "UN-01-02-03-030-001"],
        &["--refs-at", "1-1", "--task"],
        &["--refs-at", "1-1", "--include-status", "proposed"],
        &["--refs-at", "1-1", "--code", "checks.rs"],
        &["--refs-at", "1-1", "--path", "invalid.md"],
        &["--refs-from", "bad"],
        &["--refs-at", "1-1", "question"],
    ] {
        let out = cli()
            .current_dir(dir.path())
            .args([
                &notes,
                "--path",
                "one.md",
                "--code",
                "lib.rs",
                "--code-commit",
                &code,
            ])
            .args(extra)
            .output()
            .unwrap();
        assert!(!out.status.success(), "{extra:?}");
        assert!(out.stdout.is_empty());
        assert!(!String::from_utf8_lossy(&out.stderr).contains("secret"));
    }
}

#[test]
fn refs_budget_counts_whole_utf8_hits_without_three_hit_cap() {
    let (dir, notes, code) = refs_fixture();
    let run = |file, mode, q| {
        refs(
            &dir,
            &notes,
            &code,
            &["--path", file, "--code", "lib.rs", mode, q],
        )
    };
    let reverse = refs(
        &dir,
        &notes,
        &code,
        &[
            "--code",
            "lib.rs",
            "--refs-at",
            "1-1",
            "--path",
            "one.md",
            "--path",
            "two.md",
            "--path",
            "many.md",
            "--path",
            "linked.md",
        ],
    );
    assert_eq!(reverse["hits"].as_array().unwrap().len(), 4);
    let forward = refs(
        &dir,
        &notes,
        &code,
        &[
            "--code",
            "lib.rs",
            "--refs-from",
            "UN-01-02-03-030-010",
            "--path",
            "two.md",
            "--path",
            "linked.md",
        ],
    );
    assert_eq!(forward["hits"].as_array().unwrap().len(), 1);
    assert_eq!(forward["hits"][0]["id"], "UN-01-02-03-030-010");
    let exact = run("limit.md", "--refs-at", "1-1");
    assert_eq!(exact["source_bytes"], 8192);
    assert_eq!(exact["incomplete"], false);
    let large = run("overflow.md", "--refs-at", "1-1");
    assert_eq!(large["hits"], serde_json::json!([]));
    assert_eq!(large["incomplete"], true);
    let many = run("many.md", "--refs-from", "UN-01-02-03-030-009");
    assert_eq!(many["hits"].as_array().unwrap().len(), 4);
    assert_eq!(many["incomplete"], false);
}
