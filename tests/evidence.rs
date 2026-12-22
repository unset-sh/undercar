#![cfg(feature = "evidence")]
mod wire {
    include!(concat!(env!("OUT_DIR"), "/undercar.knowledge.v1.rs"));
}
use prost::Message;
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn pinned_context_survives_restart_and_rejects_stale_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    fs::create_dir(&root).unwrap();
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .current_dir(&root)
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=test@example.org",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    };
    git(&["init", "-q"]);
    let line = "fn f(){ Some(1).unwrap(); }";
    fs::write(root.join("lib.rs"), line).unwrap();
    fs::write(
        root.join("test.rs"),
        "#[test]\nfn first() {}\n#[test]\nfn second() {}\n/*\n#[test]\nfn commented() {}\n*/\nconst TEXT: &str = r#\"\n#[test]\nfn quoted() {}\n\"#;",
    )
    .unwrap();
    git(&["add", "."]);
    git(&["commit", "-qm", "Fixture"]);
    let pin = git(&["rev-parse", "HEAD"]);
    let db = dir.path().join("records.db");
    let run = |mode: &str, commit: &str, options: &[&str], stdin: &str, ok: bool| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_undercar-evidence"))
            .current_dir(&root)
            .args([
                mode,
                "--db",
                db.to_str().unwrap(),
                "--project",
                "UN",
                "--repo",
                "owner/demo",
                "--commit",
                commit,
                "--at",
                "lib.rs:1",
            ])
            .args(options)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(stdin.as_bytes()).ok();
        let out = child.wait_with_output().unwrap();
        assert_eq!(
            out.status.success(),
            ok,
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        if !ok {
            assert!(out.stdout.is_empty());
            return Value::Null;
        }
        assert!(out.stdout.len() <= 8192);
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let report=json!({"reason":"compiler-message","message":{"code":{"code":"clippy::unwrap_used"},"level":"warning","rendered":"secret-canary","spans":[{"file_name":"lib.rs","line_start":1,"line_end":1,"is_primary":true,"text":[{"text":line}]}]}}).to_string();
    let stream = format!(
        "{report}\n{}",
        json!({"reason":"build-finished","success":true})
    );
    let flags = [
        "--component",
        "01-01-01",
        "--test",
        "test.rs:2",
        "--clippy",
        "0.1.97",
    ];
    run("ingest", &pin, &flags, &report, false);
    run(
        "ingest",
        &pin,
        &flags,
        &stream.replace("Some", "None"),
        false,
    );
    run(
        "ingest",
        &pin,
        &flags,
        &stream.replace("\"success\":true", "\"success\":false"),
        false,
    );
    let mut invalid = flags;
    invalid[3] = "test.rs:3";
    run("ingest", &pin, &invalid, &stream, false);
    run(
        "ingest",
        &pin,
        &flags,
        &format!("{report}\n{stream}"),
        false,
    );
    for location in ["test.rs:7", "test.rs:11"] {
        invalid[3] = location;
        run("ingest", &pin, &invalid, &stream, false);
    }
    invalid = flags;
    invalid[1] = "99-99-99";
    run("ingest", &pin, &invalid, &stream, false);
    assert!(!db.exists());
    let first = run("ingest", &pin, &flags, &stream, true);
    assert_eq!(first, run("ingest", &pin, &flags, &stream, true));
    assert_eq!(first, run("context", &pin, &[], "", true));
    assert_eq!(first["revision"], 1);
    assert_eq!(first["ata"], "UN-01-01-01-420-001");
    assert_eq!(first["links"]["tested_by"]["symbol"], "first");
    assert_eq!(
        uuid::Uuid::parse_str(first["id"].as_str().unwrap())
            .unwrap()
            .get_version_num(),
        7
    );
    assert_eq!(first["links"]["tested_by"]["location"], "test.rs:2");
    assert_eq!(first["links"]["references"]["location"], "lib.rs:1");
    assert_eq!(first["links"]["belongs_to"]["location"], "01-01-01");
    assert!(!String::from_utf8_lossy(&fs::read(&db).unwrap()).contains("secret-canary"));
    let mut changed = flags.to_vec();
    changed[3] = "test.rs:4";
    run("ingest", &pin, &changed, &stream, false);
    changed.extend(["--supersede", "1"]);
    let second = run("ingest", &pin, &changed, &stream, true);
    assert_eq!(second["id"], first["id"]);
    assert_eq!(second["revision"], 2);
    assert_eq!(second["ata"], first["ata"]);
    assert_eq!(second["supersedes"], 1);
    assert_eq!(second["links"]["tested_by"]["symbol"], "second");
    run("ingest", &pin, &changed, &stream, false);
    let rows: i64 = rusqlite::Connection::open(&db)
        .unwrap()
        .query_row("SELECT count(*) FROM findings", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 2);
    assert_eq!(second["links"]["tested_by"]["location"], "test.rs:4");
    assert_eq!(second, run("context", &pin, &[], "", true));
    fs::write(root.join("lib.rs"), "fn f(){}").unwrap();
    git(&["commit", "-qam", "Change"]);
    let newer = git(&["rev-parse", "HEAD"]);
    let stale = run("context", &newer, &[], "", true);
    assert_eq!(stale["status"], "stale");
    assert!(stale.get("links").is_none());
    assert_eq!(second, run("context", &pin, &[], "", true));
    changed[1] = "02-02-01";
    changed[7] = "2";
    let moved = run("ingest", &pin, &changed, &stream, true);
    assert_eq!(moved["id"], first["id"]);
    assert_eq!(moved["ata"], "UN-02-02-01-420-001");
    // Losing the counter must not make the retired first address available again.
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute("DELETE FROM counters", [])
        .unwrap();
    changed[1] = "01-01-01";
    changed[7] = "3";
    let back = run("ingest", &pin, &changed, &stream, true);
    assert_eq!(back["id"], first["id"]);
    assert_eq!(back["ata"], "UN-01-01-01-420-002");
    assert_eq!(back, run("context", &pin, &[], "", true));
    let connection = rusqlite::Connection::open(&db).unwrap();
    connection.execute_batch("ANALYZE").unwrap();
    assert_eq!(back, run("context", &pin, &[], "", true));
    connection
        .execute_batch("BEGIN; UPDATE addresses SET owner=zeroblob(16) WHERE sequence=2; COMMIT;")
        .unwrap();
    run("context", &pin, &[], "", false);
    run("ingest", &pin, &flags, &stream, false);
    let owner = uuid::Uuid::parse_str(first["id"].as_str().unwrap()).unwrap();
    connection
        .execute(
            "UPDATE addresses SET owner=? WHERE sequence=2",
            [owner.as_bytes().as_slice()],
        )
        .unwrap();
    assert_eq!(back, run("context", &pin, &[], "", true));
    let bytes: Vec<u8> = connection
        .query_row("SELECT record FROM findings WHERE revision=4", [], |row| {
            row.get(0)
        })
        .unwrap();
    let record = wire::KnowledgeRecord::decode(bytes.as_slice()).unwrap();
    assert_eq!(
        record.id,
        uuid::Uuid::parse_str(first["id"].as_str().unwrap())
            .unwrap()
            .as_bytes()
    );
    assert_eq!(record.ata.as_ref().unwrap().information_code, 420);
    assert_eq!(
        record.verification.as_ref().unwrap().claim_scope,
        "diagnostic_source_location"
    );
    assert!(matches!(
        &record.payload,
        Some(wire::knowledge_record::Payload::Diagnostic(_))
    ));
    for missing in ["payload", "evidence", "scope"] {
        let mut invalid = record.clone();
        match missing {
            "payload" => invalid.payload = None,
            "scope" => invalid.scope = None,
            _ => invalid.evidence.clear(),
        }
        connection
            .execute(
                "UPDATE findings SET record=? WHERE revision=4",
                [invalid.encode_to_vec()],
            )
            .unwrap();
        run("context", &pin, &[], "", false);
    }
}
