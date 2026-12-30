//! A single reader owns the ordered snapshot. Only the UI can authorize a write.
use super::super::{
    diagnostics::Diagnostic,
    discover,
    interpreter::trace::Inputs,
    interpreter::{Dates, Effects, Interpreter, SystemEffects},
    name::Kind,
    order, parse_program,
    program::Program,
    root, validate,
};
use super::{MassRenameArgs, Plan};
use crate::ocd::ordering::SortOptions;
use crate::ocd::{execution, options::Verbosity, output::Output, preflight};
use anyhow::{Context, Result, bail};
use std::{
    collections::HashMap,
    ops::RangeInclusive,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    time::SystemTime,
};

#[derive(Clone, PartialEq, Eq)]
struct Stamp {
    kind: Kind,
    modified: SystemTime,
    size: u64,
    link_target: Option<(SystemTime, u64)>,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
}

fn stamp(path: &Path) -> Result<Stamp> {
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    let m = path
        .symlink_metadata()
        .with_context(|| format!("cannot inspect {}", path.display()))?;
    let target = m.is_symlink().then(|| path.metadata()).transpose()?;
    Ok(Stamp {
        kind: Kind::from_directory(target.as_ref().unwrap_or(&m).is_dir()),
        modified: m.modified()?,
        size: m.len(),
        link_target: if let Some(target) = target {
            Some((target.modified()?, target.len()))
        } else {
            None
        },
        #[cfg(unix)]
        identity: (m.dev(), m.ino(), m.ctime(), m.ctime_nsec()),
    })
}

pub(super) struct Snapshot {
    pub files: Vec<PathBuf>,
    stamps: Vec<Stamp>,
}

impl Snapshot {
    pub(super) fn kind(&self, index: usize) -> Option<Kind> {
        self.stamps.get(index).map(|s| s.kind)
    }

    pub fn check(&self) -> Result<()> {
        for (file, previous) in self.files.iter().zip(&self.stamps) {
            if stamp(file)? != *previous {
                bail!("{} changed; Ctrl-R to refresh", file.display());
            }
        }
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Conflicts(HashMap<PathBuf, String>);

impl Conflicts {
    pub fn get(&self, path: &Path) -> Option<&str> {
        self.0.get(super::source_key(path)).map(String::as_str)
    }

    fn record(&mut self, path: &Path, message: &str) {
        self.0
            .entry(super::source_key(path).to_owned())
            .or_insert_with(|| message.to_owned());
    }

    // Moving an included directory must not silently relocate excluded children.
    fn protect(&mut self, plan: &Plan, excluded: &super::Exclusions) -> Result<()> {
        if excluded.is_empty() {
            return Ok(());
        }
        let mut protected = std::collections::BTreeMap::new();
        for child in excluded.iter() {
            for parent in child.ancestors().skip(1) {
                protected
                    .entry(parent)
                    .and_modify(|prior: &mut &PathBuf| *prior = child.min(*prior))
                    .or_insert(child);
            }
        }
        let mut first = None;
        for path in plan.changes.keys() {
            let source = super::source_key(path);
            if let Some(child) = protected.get(source) {
                let message = format!("{} would move excluded {}", path.display(), child.display());
                self.record(path, &message);
                first.get_or_insert(message);
            }
        }
        if let Some(message) = first {
            bail!("unsafe plan, nothing was changed: {message}");
        }
        Ok(())
    }
}

pub(super) fn check(
    plan: &Plan,
    c: &MassRenameArgs,
    excluded: &super::Exclusions,
    conflicts: &mut Conflicts,
) -> Result<()> {
    conflicts.0.clear();
    let checked = preflight::inspect(plan, |path, message| conflicts.record(path, message));
    conflicts.protect(plan, excluded)?;
    checked?;
    if c.execution.undo && !c.execution.dry_run && !plan.changes.is_empty() {
        execution::undo_is_possible(plan)?;
    }
    Ok(())
}

pub(super) enum Problem {
    Rules(Diagnostic),
    Message(String),
}

pub(super) struct Preview {
    pub conflicts: Conflicts,
    pub evidence: Option<(Program, Inputs)>,
    pub snapshot: Option<Arc<Snapshot>>,
    pub plan: Option<Plan>,
    pub error: Option<Problem>,
}

pub(super) struct Request {
    pub excluded: super::Exclusions,
    pub names: super::filename::Names,
    pub config: MassRenameArgs,
    pub text: String,
    pub revision: u64,
    pub scope: u64,
}

pub(super) struct Worker {
    pub requests: mpsc::Sender<Request>,
    pub results: mpsc::Receiver<(u64, Preview)>,
}

impl Worker {
    pub fn start() -> Self {
        let (requests, rx) = mpsc::channel::<Request>();
        let (tx, results) = mpsc::channel();
        std::thread::spawn(move || work(&rx, &tx));
        Self { requests, results }
    }
}
fn work(rx: &mpsc::Receiver<Request>, tx: &mpsc::Sender<(u64, Preview)>) {
    let mut session = Session::default();
    while let Ok(mut job) = rx.recv() {
        for newer in rx.try_iter() {
            job = newer;
        }
        let mut preview = Preview {
            conflicts: Conflicts::default(),
            evidence: None,
            snapshot: None,
            plan: None,
            error: None,
        };
        if let Err(e) = session.evaluate(&job, &mut preview) {
            preview.error = Some(Problem::Message(format!("{e:#}")));
        }
        if tx.send((job.revision, preview)).is_err() {
            break;
        }
    }
}

#[derive(Default)]
struct Session {
    snapshot: Option<(u64, Arc<Snapshot>)>,
    ordering: SortOptions,
    effects: PreviewEffects,
}

impl Session {
    fn collection(
        &mut self,
        job: &Request,
        output: &Output,
        dates: &mut Dates,
    ) -> Result<Arc<Snapshot>> {
        let c = &job.config;
        if self
            .snapshot
            .as_ref()
            .is_none_or(|(scope, _)| *scope != job.scope)
        {
            self.effects = PreviewEffects::default();
            let files = discover(
                c,
                &mut Interpreter {
                    output,
                    effects: &mut self.effects,
                },
                dates,
            )?;
            let stamps = files.iter().map(|p| stamp(p)).collect::<Result<_>>()?;
            self.snapshot = Some((job.scope, Arc::new(Snapshot { files, stamps })));
            self.ordering = c.ordering.clone();
        }
        let (_, snapshot) = self.snapshot.as_ref().context("missing file list")?;
        if self.ordering == c.ordering {
            return Ok(snapshot.clone());
        }
        // Reorder only the original selection. Carry freshness data and random
        // draw identities along with each source, not its new row number.
        let files = order(
            c,
            &snapshot.files,
            &mut Interpreter {
                output,
                effects: &mut self.effects,
            },
            dates,
        )?;
        let positions: HashMap<_, _> = snapshot
            .files
            .iter()
            .enumerate()
            .map(|(i, p)| (p, i))
            .collect();
        let indices = files
            .iter()
            .map(|p| {
                positions
                    .get(p)
                    .copied()
                    .context("unknown source after sort")
            })
            .collect::<Result<Vec<_>>>()?;
        let stamps = indices
            .iter()
            .map(|&i| {
                snapshot
                    .stamps
                    .get(i)
                    .cloned()
                    .context("missing source stamp")
            })
            .collect::<Result<_>>()?;
        self.effects.ids = indices.iter().map(|&i| self.effects.id(i)).collect();
        let reordered = Arc::new(Snapshot { files, stamps });
        self.snapshot = Some((job.scope, reordered.clone()));
        self.ordering = c.ordering.clone();
        Ok(reordered)
    }

    fn evaluate(&mut self, job: &Request, result: &mut Preview) -> Result<()> {
        let c = &job.config;
        let output = Output::new(Verbosity::Silent);
        let mut dates = Dates::default();
        let snapshot = self.collection(job, &output, &mut dates)?;
        result.snapshot = Some(snapshot.clone());

        let program = match parse_program(&job.text) {
            Ok(program) => program,
            Err(diagnostic) => {
                result.error = Some(Problem::Rules(diagnostic));
                return Ok(());
            }
        };
        validate(c, &program)?;
        if program.instructions().is_empty() && job.names.is_empty() {
            result.evidence = Some((program, Inputs::default()));
            return Ok(());
        }
        let mut interpreter = Interpreter {
            output: &output,
            effects: &mut self.effects,
        };
        let plan = interpreter.evaluate_with_names(
            root(c),
            &program,
            snapshot
                .files
                .iter()
                .enumerate()
                .filter(|(_, p)| !job.excluded.contains(super::source_key(p)))
                .map(|(i, p)| (i, p.clone())),
            dates,
            &job.names,
            |i, path| snapshot.kind(i).context("missing source type")?.name(path),
        );
        let inputs = std::mem::take(&mut self.effects.inputs);
        if plan.is_ok()
            || inputs.failure.is_some()
            || self.effects.started
            || program.instructions().is_empty()
        {
            result.evidence = Some((program, inputs));
        }
        self.effects.started = false;
        let plan = plan?.with_git(c.execution.git);
        let checked = check(&plan, c, &job.excluded, &mut result.conflicts);
        result.plan = Some(plan);
        checked
    }
}

// Key each draw by instruction, original collection index, occurrence and range.
type DrawKey = ((usize, usize, usize), RangeInclusive<usize>);
#[derive(Default)]
struct PreviewEffects {
    system: SystemEffects,
    inputs: Inputs,
    row: usize,
    started: bool,
    ids: Vec<usize>,
    position: (usize, usize, usize),
    draws: HashMap<DrawKey, usize>,
}

impl PreviewEffects {
    fn id(&self, index: usize) -> usize {
        self.ids.get(index).copied().unwrap_or(index)
    }
}
impl Effects for PreviewEffects {
    fn begin_file(&mut self, step: usize, file: usize) {
        self.started = true;
        self.row = file;
        self.position = (step, self.id(file), 0);
    }
    fn failed(&mut self, step: usize, file: usize) {
        self.inputs.failure = Some((step, file));
    }
    fn sequence(&mut self, index: usize) -> usize {
        self.inputs.rank(self.position.0, self.row, index);
        index
    }
    fn date_result(&mut self, date: Option<(crate::ocd::date::DateSource, chrono::NaiveDate)>) {
        self.inputs.date(self.position.0, self.row, date);
    }
    fn random(&mut self, range: RangeInclusive<usize>) -> usize {
        self.position.2 = self.position.2.saturating_add(1);
        let value = *self
            .draws
            .entry((self.position, range.clone()))
            .or_insert_with(|| self.system.random(range));
        self.inputs.draw(self.position.0, self.row, value);
        value
    }
    fn sha256(&mut self, p: &Path) -> Result<String> {
        let digest = self.system.sha256(p)?;
        self.inputs.hash(self.row, digest.clone());
        Ok(digest)
    }
    fn exif_date(&mut self, p: &Path) -> Option<chrono::NaiveDate> {
        self.system.exif_date(p)
    }
    fn filesystem_date(&mut self, p: &Path) -> Option<chrono::NaiveDate> {
        self.system.filesystem_date(p)
    }
}
