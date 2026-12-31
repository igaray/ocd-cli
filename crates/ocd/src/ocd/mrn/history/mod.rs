//! Local MRN history. No database access unless the invocation opts in.
mod database;
mod record;
use anyhow::{Context, Result, ensure};
pub(super) use record::{Pending, Run};

#[derive(Default, Clone)]
pub(super) struct Edit {
    pub name: String,
    pub text: bool,
    pub reordered: bool,
    pub order: Option<String>,
}
impl Edit {
    const fn method(&self) -> &'static str {
        match (self.text, self.reordered) {
            (true, true) => "mixed",
            (_, true) => "reorder",
            _ => "text",
        }
    }
}
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, clap::Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent history CLI switches"
)]
pub(super) struct Settings {
    /// Record approved runs (including dry runs) and filenames in local SQLite.
    #[arg(long = "history", group = "record")]
    enabled_history: bool,
    /// Record history in this database instead of the platform default.
    #[arg(long, group = "record", value_name = "PATH")]
    history_db: Option<PathBuf>,
    /// Disable history for this invocation.
    #[arg(long, conflicts_with = "record")]
    no_history: bool,
    /// Also retain absolute selection roots.
    #[arg(long, requires = "record")]
    history_root: bool,
    /// Also retain SHA-256 values used by the program.
    #[arg(long, requires = "record")]
    history_digests: bool,
}

impl Settings {
    pub(super) const fn enabled(&self) -> bool {
        self.enabled_history || self.history_db.is_some()
    }

    pub(super) fn programs(&self) -> Result<Vec<String>> {
        self.path()?
            .map_or_else(|| Ok(Vec::new()), |p| database::programs(&p))
    }

    fn path(&self) -> Result<Option<PathBuf>> {
        if self.no_history {
            return Ok(None);
        }
        if let Some(path) = &self.history_db {
            return Ok(Some(std::path::absolute(path)?));
        }
        if !self.enabled_history {
            return Ok(None);
        }
        let base = match std::env::consts::OS {
            "macos" => std::env::var_os("HOME")
                .map(|p| PathBuf::from(p).join("Library/Application Support")),
            "windows" => std::env::var_os("LOCALAPPDATA").map(PathBuf::from),
            _ => std::env::var_os("XDG_STATE_HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .or_else(|| {
                    std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state"))
                }),
        }
        .context("no history state directory")?;
        ensure!(
            base.is_absolute(),
            "history state directory is not absolute"
        );
        Ok(Some(base.join("ocd/history.sqlite3")))
    }

    pub(super) fn protect_sources(&self, files: &mut Vec<PathBuf>) {
        if let Ok(Some(path)) = self.path() {
            let reserved = reserved_paths(&path);
            files.retain(|file| {
                let source = location(file);
                !reserved.iter().any(|p| p.starts_with(&source))
            });
        }
    }
}

fn location(path: &Path) -> PathBuf {
    for prefix in path.ancestors() {
        if let Ok(base) = prefix.canonicalize()
            && let Ok(tail) = path.strip_prefix(prefix)
        {
            return if tail.as_os_str().is_empty() {
                base
            } else {
                base.join(tail)
            };
        }
    }
    std::path::absolute(path).unwrap_or_else(|_| path.to_owned())
}

fn reserved_paths(path: &Path) -> Vec<PathBuf> {
    let path = location(path);
    ["", "-wal", "-shm", "-journal"]
        .map(|suffix| {
            let mut name = path.as_os_str().to_owned();
            name.push(suffix);
            PathBuf::from(name)
        })
        .into()
}

pub(super) fn finish(
    pending: Result<Option<record::Pending>>,
    result: Option<&crate::ocd::execution::Outcome>,
) {
    let saved = pending.and_then(|p| p.map_or(Ok(()), |p| p.finish(result)));
    if let Err(error) = saved {
        super::Output::warning(&error.context("could not save MRN history"));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn schema_has_identity_and_foreign_keys() {
        let db = rusqlite::Connection::open_in_memory().unwrap();
        db.execute_batch(include_str!("schema.sql")).unwrap();
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert!(
            db.prepare("PRAGMA foreign_key_check")
                .unwrap()
                .query([])
                .unwrap()
                .next()
                .unwrap()
                .is_none()
        );
    }
}
