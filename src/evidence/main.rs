mod clippy;
mod record;
mod store;

use clap::{ArgMatches, Command, arg};
use record::{Entry, Key};
use serde_json::json;
use std::{path::Path, time::SystemTime};
use undercar::{Result, git, valid_commit};
use uuid::Uuid;

fn field<'a>(args: &'a ArgMatches, key: &str) -> &'a str {
    args.get_one::<String>(key).expect("required option")
}

fn context(path: &Path, key: &Key) -> Result<String> {
    let db = store::reader(path)?;
    if let Some(f) = store::latest(&db, key)? {
        return f.package(key);
    }
    let stale: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM findings WHERE project=? AND repo=? AND location=?)",
        [key.project, key.repo, key.at],
        |r| r.get(0),
    )?;
    Ok(json!({"status":if stale {"stale"}else{"insufficient_evidence"},"uncertainty":"No verified diagnostic at this pin."}).to_string())
}

fn ingest(a: &ArgMatches, path: &Path, key: &Key) -> Result<String> {
    let component = field(a, "component");
    let classification = record::classification(key.project, component)?;
    let version = field(a, "clippy");
    if !record::valid_version(version) {
        return Err("expected numeric Clippy version".into());
    }
    let expected = a
        .get_one::<String>("supersede")
        .map(|s| s.parse::<u64>())
        .transpose()?;
    let test = field(a, "test");
    let symbol = clippy::test_anchor(key.commit, test)?;
    clippy::verify(key.commit, key.at, std::io::stdin().lock())?;
    store::write(path, |tx| {
        let previous = store::latest(tx, key)?;
        if expected.is_some() && expected != previous.as_ref().map(|p| p.revision) {
            return Err("revision conflict".into());
        }
        let now = SystemTime::now().into();
        let mut ata = classification.clone();
        let entry = if let Some(mut p) = previous {
            let moved = p.ata.component_code() != component;
            if !moved && p.test == test && p.version == version {
                return p.package(key);
            }
            if expected.is_none() {
                return Err("review changes and supply --supersede REV".into());
            }
            if moved {
                ata.sequence = store::allocate(tx, &ata.prefix(), p.id)?;
                p.ata = ata;
                p.anchors[1] = Uuid::now_v7();
            }
            if p.test != test {
                p.anchors[2] = Uuid::now_v7();
                p.test = test.into();
                p.symbol = symbol.clone();
            }
            p.version = version.into();
            p.checked = now;
            p.revision += 1;
            p
        } else {
            let id = Uuid::now_v7();
            ata.sequence = store::allocate(tx, &ata.prefix(), id)?;
            Entry {
                id,
                ata,
                revision: 1,
                anchors: std::array::from_fn(|_| Uuid::now_v7()),
                test: test.into(),
                symbol: symbol.clone(),
                version: version.into(),
                created: now,
                checked: now,
            }
        };
        store::append(tx, key, &entry)
    })
}

fn main() -> Result<()> {
    let shared = |cmd: Command| {
        cmd.args(
            [
                arg!(--db <FILE> "External SQLite file"),
                arg!(--project <CODE> "Two uppercase letters"),
                arg!(--repo <NAME> "Repository label"),
                arg!(--commit <SHA> "Full Git pin"),
                arg!(--at <LOCATION> "Rust file:line"),
            ]
            .map(|arg| arg.required(true)),
        )
    };
    let cmd = Command::new("undercar-evidence")
        .subcommand_required(true)
        .subcommand(
            shared(
                Command::new("ingest")
                    .about("Read Cargo JSON with one selected clippy::unwrap_used warning"),
            )
            .arg(
                arg!(--component <CODE> "Registered component (01-01-01 or 02-02-01)")
                    .required(true),
            )
            .arg(arg!(--test <LOCATION> "Related #[test] function file:line").required(true))
            .arg(arg!(--clippy <VERSION> "Clippy version").required(true))
            .arg(arg!(--supersede <REV> "Correct this exact revision")),
        )
        .subcommand(shared(
            Command::new("context").about("Read the current finding at a pinned location"),
        ))
        .get_matches();
    let (mode, a) = cmd.subcommand().unwrap();
    clippy::location(field(a, "at"))?;
    let db = Path::new(field(a, "db"));
    let root = git(&["rev-parse", "--show-toplevel"])?;
    if !db.is_absolute()
        || db.file_name().is_none()
        || db.is_symlink()
        || db
            .parent()
            .ok_or("missing directory")?
            .canonicalize()?
            .starts_with(root.trim_end_matches('\n'))
    {
        return Err("use an absolute database path outside the repository".into());
    }
    if field(a, "project").len() != 2
        || !field(a, "project").bytes().all(|c| c.is_ascii_uppercase())
        || field(a, "repo").is_empty()
        || field(a, "repo").len() > 128
        || !field(a, "repo")
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_./".contains(&c))
        || !valid_commit(field(a, "commit"))
        || field(a, "commit").bytes().any(|c| c.is_ascii_uppercase())
    {
        return Err("invalid project, repository or lowercase commit".into());
    }
    let key = Key {
        project: field(a, "project"),
        repo: field(a, "repo"),
        commit: field(a, "commit"),
        at: field(a, "at"),
    };
    let result = if mode == "ingest" {
        ingest(a, db, &key)?
    } else {
        context(db, &key)?
    };
    println!("{result}");
    Ok(())
}
