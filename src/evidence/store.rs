use crate::record::{Entry, Key};
use rusqlite::{
    Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior, params,
};
use std::path::Path;
use undercar::Result;
use uuid::Uuid;

const FORMAT: &str = "undercar.knowledge.v1";
const SCHEMA: [&str; 4] = [
    "CREATE TABLE addresses(prefix TEXT, sequence INTEGER, owner BLOB NOT NULL, PRIMARY KEY(prefix,sequence)) WITHOUT ROWID",
    "CREATE TABLE counters(prefix TEXT PRIMARY KEY, last INTEGER NOT NULL CHECK(last BETWEEN 1 AND 4294967295)) WITHOUT ROWID",
    "CREATE TABLE findings(project TEXT, repo TEXT, location TEXT, pin TEXT, revision INTEGER, record BLOB NOT NULL, PRIMARY KEY(project,repo,location,pin,revision)) WITHOUT ROWID",
    "CREATE TABLE metadata(format TEXT PRIMARY KEY) WITHOUT ROWID",
];

fn check(db: &Connection) -> Result<()> {
    let mut query = db.prepare("SELECT sql FROM sqlite_schema
        WHERE NOT (type='table' AND name IN ('sqlite_stat1','sqlite_stat2','sqlite_stat3','sqlite_stat4'))
        ORDER BY name")?;
    let definitions = query
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if definitions != SCHEMA
        || !db.query_row(
            "SELECT count(*)=1 AND min(format)=? FROM metadata",
            [FORMAT],
            |r| r.get::<_, bool>(0),
        )?
    {
        return Err("unsupported evidence store, use a fresh v1 database".into());
    }
    Ok(())
}

pub fn reader(path: &Path) -> Result<Connection> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    check(&db)?;
    Ok(db)
}

// Publish a new database only after the schema, marker and first write commit.
// A competing creator may win publication. Recheck against that store.
pub fn write(path: &Path, save: impl Fn(&Transaction) -> Result<String>) -> Result<String> {
    if !path.try_exists()? {
        let file = tempfile::NamedTempFile::new_in(path.parent().ok_or("missing directory")?)?;
        {
            let mut db = Connection::open(file.path())?;
            let tx = db.transaction()?;
            for sql in SCHEMA {
                tx.execute_batch(sql)?;
            }
            tx.execute("INSERT INTO metadata VALUES (?)", [FORMAT])?;
            let result = save(&tx)?;
            tx.commit()?;
            drop(db);
            match file.persist_noclobber(path) {
                Ok(_) => return Ok(result),
                Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(e) => return Err(e.into()),
            }
        }
    }
    let mut db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    check(&tx)?;
    let result = save(&tx)?;
    tx.commit()?;
    Ok(result)
}

// Keep committed reservations even after reclassification. The counter may
// be missing or behind, but the indexed maximum still protects old addresses.
pub fn allocate(tx: &Transaction, prefix: &str, owner: Uuid) -> Result<u32> {
    let sequence: u32 = tx.query_row(
        "INSERT INTO counters VALUES (?1,
            (SELECT coalesce(max(sequence),0)+1 FROM addresses WHERE prefix=?1))
         ON CONFLICT(prefix) DO UPDATE SET last=max(last+1,excluded.last) RETURNING last",
        [prefix],
        |row| row.get(0),
    )?;
    tx.execute(
        "INSERT INTO addresses VALUES (?,?,?)",
        params![prefix, sequence, owner.as_bytes().as_slice()],
    )?;
    Ok(sequence)
}

fn check_owner(db: &Connection, entry: &Entry) -> Result<()> {
    let owned: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM addresses WHERE prefix=? AND sequence=? AND owner=?)",
        params![
            entry.ata.prefix(),
            entry.ata.sequence,
            entry.id.as_bytes().as_slice()
        ],
        |row| row.get(0),
    )?;
    if !owned {
        return Err("missing or mismatched ATA owner".into());
    }
    Ok(())
}

pub fn latest(db: &Connection, key: &Key) -> Result<Option<Entry>> {
    let row: Option<(i64, Vec<u8>)> = db.query_row(
        "SELECT revision,record FROM findings WHERE project=? AND repo=? AND location=? AND pin=?
         ORDER BY revision DESC LIMIT 1",
        params![key.project, key.repo, key.at, key.commit],
        |r| Ok((r.get(0)?, r.get(1)?)),
    ).optional()?;
    row.map(|(rev, bytes)| {
        let entry = Entry::decode(key, rev.try_into()?, &bytes)?;
        check_owner(db, &entry)?;
        Ok(entry)
    })
    .transpose()
}

pub fn append(tx: &Transaction, key: &Key, entry: &Entry) -> Result<String> {
    check_owner(tx, entry)?;
    let result = entry.package(key)?;
    tx.execute(
        "INSERT INTO findings VALUES (?,?,?,?,?,?)",
        params![
            key.project,
            key.repo,
            key.at,
            key.commit,
            i64::try_from(entry.revision)?,
            entry.encode(key)?
        ],
    )?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn next(tx: &Transaction) -> Result<String> {
        Ok(allocate(tx, "UN-02-02-01-420", Uuid::now_v7())?.to_string())
    }

    #[test]
    fn incompatible_files_survive_refused_reads_and_writes() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("db");
        for sql in [
            "CREATE TABLE findings(record BLOB)",
            "UPDATE metadata SET format='future'",
            "DROP TABLE counters",
        ] {
            if sql.starts_with("CREATE") {
                Connection::open(&path)?.execute_batch(sql)?;
            } else {
                write(&path, next)?;
                Connection::open(&path)?.execute_batch(sql)?;
            }
            let bytes = std::fs::read(&path)?;
            assert!(reader(&path).is_err());
            assert!(write(&path, next).is_err());
            assert_eq!(std::fs::read(&path)?, bytes);
            std::fs::remove_file(&path)?;
        }
        Ok(())
    }

    #[test]
    fn missing_or_rewound_counter_cannot_reissue_addresses() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("db");
        assert_eq!(write(&path, next)?, "1");
        let db = Connection::open(&path)?;
        db.execute("DELETE FROM counters", [])?;
        assert_eq!(write(&path, next)?, "2");
        db.execute("UPDATE counters SET last=1", [])?;
        assert_eq!(write(&path, next)?, "3");
        Ok(())
    }

    #[test]
    fn analyze_keeps_the_store_readable_and_writable() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("db");
        write(&path, next)?;
        Connection::open(&path)?.execute_batch("ANALYZE")?;
        reader(&path)?;
        assert_eq!(write(&path, next)?, "2");
        Connection::open(&path)?.execute_batch("CREATE TABLE extra(x)")?;
        assert!(reader(&path).is_err());
        assert!(write(&path, next).is_err());
        Ok(())
    }

    #[test]
    fn concurrent_writers_share_a_counter() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("db");
        let start = std::sync::Barrier::new(2);
        let mut values = std::thread::scope(|s| {
            let run = || {
                start.wait();
                write(&path, next).unwrap()
            };
            let a = s.spawn(run);
            let b = s.spawn(run);
            [a.join().unwrap(), b.join().unwrap()]
        });
        values.sort();
        assert_eq!(values, ["1", "2"]);
        Ok(())
    }

    #[test]
    fn allocation_rolls_back_and_never_wraps() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("db");
        let fail = |tx: &Transaction| -> Result<String> {
            next(tx)?;
            Err("stop".into())
        };
        assert!(write(&path, fail).is_err());
        assert!(!path.exists());
        assert_eq!(write(&path, next)?, "1");
        assert!(write(&path, fail).is_err());
        assert_eq!(write(&path, next)?, "2");
        let db = Connection::open(&path)?;
        db.execute("UPDATE counters SET last=999", [])?;
        assert_eq!(write(&path, next)?, "1000");
        db.execute("UPDATE counters SET last=4294967295", [])?;
        assert!(write(&path, next).is_err());
        Ok(())
    }
}
