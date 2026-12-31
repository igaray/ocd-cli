use super::super::{
    MassRenameArgs,
    interpreter::trace::Inputs,
    program::{Instruction, Program},
    root,
};
use super::{Context, Path, PathBuf, Result, database, ensure, location, reserved_paths};
use crate::ocd::{execution::Outcome, plan::Plan};
use chrono::Utc;
use rusqlite::{Connection, params};

// References into the actual reviewed snapshot. Never evaluate a second time.
pub(in crate::ocd::mrn) struct Run<'a> {
    pub config: &'a MassRenameArgs,
    pub text: &'a str,
    pub program: &'a Program,
    pub plan: &'a Plan,
    pub files: &'a [PathBuf],
    pub inputs: &'a Inputs,
    pub edits: Option<&'a std::collections::HashMap<PathBuf, super::Edit>>,
    pub excluded: &'a dyn Fn(&Path) -> bool,
}

pub(in crate::ocd::mrn) struct Pending {
    db: Connection,
    id: i64,
}

impl Pending {
    pub fn finish(mut self, outcome: Option<&Outcome>) -> Result<()> {
        let (status, count, failed, undo) = outcome.map_or(("dry_run", 0, false, None), |o| {
            let state = if o.executed.is_ok() {
                "success"
            } else if o.completed == 0 {
                "failed"
            } else {
                "partial"
            };
            let undo = o
                .written
                .as_ref()
                .map(|v| if v.is_ok() { "written" } else { "failed" });
            (
                state,
                o.completed,
                o.executed.is_err() && !o.outside_move,
                undo,
            )
        });
        let count = i64::try_from(count)?;
        let tx = self.db.transaction()?;
        tx.execute(
            "UPDATE runs SET finished_at=?,outcome=?,completed_count=?,undo_outcome=? WHERE id=?",
            params![Utc::now().to_rfc3339(), status, count, undo, self.id],
        )?;
        tx.execute(
            "UPDATE files SET outcome=CASE
            WHEN ?1='dry_run' THEN 'planned' WHEN move_position<=?2 THEN 'applied'
            WHEN ?3 AND move_position=?2+1 THEN 'failed' ELSE 'not_attempted' END
            WHERE run_id=?4 AND changed",
            params![status, count, failed, self.id],
        )?;
        tx.commit()?;
        Ok(())
    }
}

impl Run<'_> {
    pub fn begin(&self) -> Result<Option<Pending>> {
        let c = self.config;
        let Some(path) = c.history.path()? else {
            return Ok(None);
        };
        let reserved = reserved_paths(&path);
        ensure!(
            !reserved
                .iter()
                .any(|p| p.starts_with(location(Path::new("undo.sh")))),
            "history conflicts with undo.sh"
        );
        for (_, dst) in self.plan.final_destinations() {
            let target = location(dst);
            ensure!(
                !reserved.iter().any(|p| p.starts_with(&target)),
                "history overlaps a destination"
            );
        }
        let mut db = database::open(&path)?;
        let tx = db.transaction()?;
        tx.execute(
            "INSERT INTO runs(started_at,ocd_version,language_version,invocation,program,
                dry_run,outcome,selected_count,excluded_count,changed_count)
             VALUES(?,?,1,?,?,?,'incomplete',?,0,?)",
            params![
                Utc::now().to_rfc3339(),
                env!("VERSION_STR"),
                if c.batch || c.noui { "batch" } else { "tui" },
                self.text,
                c.execution.dry_run,
                i64::try_from(self.files.len())?,
                i64::try_from(self.plan.changes.len())?
            ],
        )?;
        let id = tx.last_insert_rowid();
        self.options(&tx, id)?;
        self.instructions(&tx, id)?;
        self.sources(&tx, id)?;
        tx.execute("UPDATE runs SET excluded_count=(SELECT count(*) FROM files WHERE run_id=?1 AND excluded) WHERE id=?1",[id])?;
        {
            let mut insert = tx.prepare("INSERT INTO observations VALUES(?,?,?,?,?,?)")?;
            self.inputs.observations(
                c.history.history_digests,
                |file, step, occurrence, kind, value| {
                    insert.execute(params![
                        id,
                        i64::try_from(file.saturating_add(1))?,
                        i64::try_from(step.saturating_add(1))?,
                        i64::try_from(occurrence)?,
                        kind,
                        value
                    ])?;
                    Ok(())
                },
            )?;
        }
        tx.commit()?;
        Ok(Some(Pending { db, id }))
    }

    fn options(&self, db: &Connection, id: i64) -> Result<()> {
        let c = self.config;
        let sort = &c.ordering;
        let t = &c.traversal;
        let directory = c.history.history_root.then(|| location(&t.dir));
        db.execute(
            "INSERT INTO run_options VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            params![
                id,
                directory.as_deref().map(text).transpose()?,
                format!("{:?}", c.mode).to_lowercase(),
                c.glob,
                serde_json::to_string(&c.extensions)?,
                t.recurse,
                t.max_depth.map(|d| i64::try_from(d.get())).transpose()?,
                format!("{:?}", sort.sort).to_lowercase(),
                sort.reverse,
                sort.mix_dirs,
                sort.lexical,
                sort.case_sensitive,
                c.execution.git,
                c.execution.undo,
                c.execution.options().yes,
                c.output.verbosity().to_string()
            ],
        )?;
        Ok(())
    }

    fn instructions(&self, db: &Connection, id: i64) -> Result<()> {
        let mut insert = db.prepare("INSERT INTO instructions VALUES(?,?,?,?,?)")?;
        for (index, (op, span)) in self
            .program
            .instructions()
            .iter()
            .zip(&self.program.spans)
            .enumerate()
        {
            let source = self
                .text
                .get(span.clone())
                .context("invalid instruction span")?;
            let kind = match op {
                Instruction::Style(_) => "s",
                Instruction::Insert { .. } => "i",
                Instruction::Delete { .. } => "d",
                Instruction::Replace { .. } => "r",
                Instruction::PatternMatch { .. } => "p",
                Instruction::ExtensionModify(_) => "em",
                Instruction::ExtensionRemove => "er",
                Instruction::DateSort(_) => "tss",
            };
            let canonical = if let Instruction::Replace { pattern, replace } = op {
                format!(
                    "r {} {}",
                    operand(pattern.as_str()),
                    operand(replace.as_str())
                )
            } else {
                source.to_owned()
            };
            insert.execute(params![
                id,
                i64::try_from(index.saturating_add(1))?,
                kind,
                source,
                canonical
            ])?;
        }
        Ok(())
    }

    fn sources(&self, db: &Connection, id: i64) -> Result<()> {
        let mut insert =
            db.prepare("INSERT INTO files VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)")?;
        for (index, path) in self.files.iter().enumerate() {
            let edit = self.edits.and_then(|edits| edits.get(path));
            let excluded = (self.excluded)(path);
            let change = self.plan.changes.get(path);
            let target = change.map_or(path, |v| &v.destination);
            let dir = path.is_dir();
            let src = relative(self.config, path)?;
            let dst = relative(self.config, target)?;
            let position = self
                .plan
                .changes
                .get_index_of(path)
                .map(|i| i64::try_from(i.saturating_add(1)))
                .transpose()?;
            let date = change
                .and_then(|v| v.date_source)
                .map(|d| format!("{d:?}").to_lowercase());
            insert.execute(params![
                id,
                i64::try_from(index.saturating_add(1))?,
                if dir { "directory" } else { "file" },
                text(src)?,
                basename(src)?,
                extension(src, dir),
                edit.map(|e| e.name.as_str()),
                edit.map(super::Edit::method),
                edit.and_then(|e| e.order.as_deref()),
                text(dst)?,
                basename(dst)?,
                extension(dst, dir),
                excluded,
                change.is_some(),
                if excluded {
                    "excluded"
                } else if change.is_some() {
                    "unknown"
                } else {
                    "unchanged"
                },
                date,
                position
            ])?;
        }
        Ok(())
    }
}

fn operand(value: &str) -> String {
    match value {
        " " => "s".into(),
        "-" => "d".into(),
        "." => "p".into(),
        "_" => "u".into(),
        _ => format!("'{value}'"),
    }
}
fn text(path: &Path) -> Result<&str> {
    path.to_str().context("history requires UTF-8 paths")
}
fn basename(path: &Path) -> Result<&str> {
    path.file_name()
        .and_then(|s| s.to_str())
        .context("missing history basename")
}
fn extension(path: &Path, dir: bool) -> Option<&str> {
    if dir {
        None
    } else {
        path.extension()?.to_str()
    }
}
fn relative<'a>(config: &MassRenameArgs, path: &'a Path) -> Result<&'a Path> {
    path.strip_prefix(root(config))
        .context("history path outside selection root")
}
