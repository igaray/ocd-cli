use super::{Context, Path, Result, ensure};
use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use std::{fs, time::Duration};

fn prepare(path: &Path) -> Result<()> {
    let parent = path.parent().context("missing database directory")?;
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(parent)?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    if let Err(e) = options.open(path) {
        if e.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(e.into());
        }
        let meta = path.symlink_metadata()?;
        ensure!(meta.is_file(), "history is not a regular file");
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            ensure!(
                meta.mode() & 0o777 == 0o600 && meta.nlink() == 1,
                "history needs a private file (0600, no hard links)"
            );
        }
    }
    Ok(())
}

pub(super) fn open(path: &Path) -> Result<Connection> {
    prepare(path)?;
    let mut db = Connection::open_with_flags(
        path.canonicalize()?,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    db.busy_timeout(Duration::from_millis(300))?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF;")?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let id: i64 = tx.query_row("PRAGMA application_id", [], |r| r.get(0))?;
    match (id, version) {
        (0, 0) => {
            let empty: bool =
                tx.query_row("SELECT NOT EXISTS (SELECT 1 FROM sqlite_schema)", [], |r| {
                    r.get(0)
                })?;
            ensure!(empty, "not an OCD database");
            tx.execute_batch(include_str!("schema.sql"))?;
        }
        (1_329_812_557, 1) => {}
        _ => anyhow::bail!("unrecognized history database or schema version"),
    }
    tx.commit()?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    Ok(db)
}

pub(super) fn programs(path: &Path) -> Result<Vec<String>> {
    if !path.try_exists()? {
        return Ok(Vec::new());
    }
    ensure!(path.symlink_metadata()?.is_file(), "invalid history file");
    let db = Connection::open_with_flags(
        path.canonicalize()?,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    db.busy_timeout(Duration::from_millis(300))?;
    db.execute_batch("PRAGMA trusted_schema=OFF;")?;
    let valid:bool=db.query_row("SELECT application_id=1329812557 AND user_version=1 FROM pragma_application_id,pragma_user_version",[],|row|row.get(0))?;
    ensure!(valid, "unrecognized history database or schema version");
    let mut stmt = db.prepare("SELECT program FROM runs WHERE program<>'' ORDER BY id")?;
    let mut entries = Vec::new();
    for entry in stmt.query_map([], |r| r.get::<_, String>(0))? {
        let text = entry?;
        if !text.chars().any(char::is_control) {
            entries.push(text);
        }
    }
    Ok(entries)
}
