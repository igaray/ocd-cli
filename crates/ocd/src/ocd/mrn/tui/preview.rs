//! A single reader owns the ordered snapshot. Only the UI can authorize a write.
use super::super::{
    diagnostics::Diagnostic,
    discover,
    interpreter::{Dates, Effects, Interpreter, SystemEffects},
    parse_program,
    program::Instruction,
    root, validate,
};
use super::{MassRenameArgs, Plan};
use crate::ocd::{execution, options::Verbosity, output::Output, preflight};
use anyhow::{Context, Result, bail};
use std::{
    collections::HashMap,
    ops::RangeInclusive,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    time::SystemTime,
};

#[derive(PartialEq, Eq)]
struct Stamp {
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
    Ok(Stamp {
        modified: m.modified()?,
        size: m.len(),
        link_target: if m.is_symlink() {
            let target = path.metadata()?;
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
    pub fn check(&self) -> Result<()> {
        for (file, previous) in self.files.iter().zip(&self.stamps) {
            if stamp(file)? != *previous {
                bail!("{} changed; Ctrl-R to refresh", file.display());
            }
        }
        Ok(())
    }
}

pub(super) fn check(plan: &Plan, c: &MassRenameArgs) -> Result<()> {
    preflight::check(plan)?;
    if c.undo && !c.dry_run && !plan.changes.is_empty() {
        execution::undo_is_possible(plan)?;
    }
    Ok(())
}

pub(super) enum Problem {
    Rules(Diagnostic),
    Message(String),
}

pub(super) struct Preview {
    pub snapshot: Option<Arc<Snapshot>>,
    pub plan: Option<Plan>,
    pub error: Option<Problem>,
}

pub(super) struct Request {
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
    effects: PreviewEffects,
}

impl Session {
    fn evaluate(&mut self, job: &Request, result: &mut Preview) -> Result<()> {
        let c = &job.config;
        let output = Output::new(Verbosity::Silent);
        let mut dates = Dates::default();
        if self
            .snapshot
            .as_ref()
            .is_none_or(|(scope, _)| *scope != job.scope)
        {
            self.effects = PreviewEffects::default();
            let files = discover(
                c,
                &mut Interpreter {
                    output: &output,
                    effects: &mut self.effects,
                },
                &mut dates,
            )?;
            let stamps = files.iter().map(|p| stamp(p)).collect::<Result<_>>()?;
            self.snapshot = Some((job.scope, Arc::new(Snapshot { files, stamps })));
        }
        let (_, snapshot) = self.snapshot.as_ref().context("missing file list")?;
        result.snapshot = Some(snapshot.clone());
        if job.text.trim().is_empty() {
            return Ok(());
        }
        let program = match parse_program(&job.text) {
            Ok(program) => program,
            Err(diagnostic) => {
                result.error = Some(Problem::Rules(diagnostic));
                return Ok(());
            }
        };
        validate(c, &program)?;
        if program.instructions().contains(&Instruction::Reorder) {
            bail!("Interactive reorder requires mrn --batch");
        }
        let mut interpreter = Interpreter {
            output: &output,
            effects: &mut self.effects,
        };
        let plan = interpreter
            .evaluate_at(root(c), &program, snapshot.files.clone(), dates)?
            .with_git(c.git);
        let checked = check(&plan, c);
        result.plan = Some(plan);
        checked
    }
}

// Collection indices are immutable until the next scan.
type DrawKey = ((usize, usize, usize), RangeInclusive<usize>);
#[derive(Default)]
struct PreviewEffects {
    system: SystemEffects,
    position: (usize, usize, usize),
    draws: HashMap<DrawKey, usize>,
}

impl Effects for PreviewEffects {
    fn begin_file(&mut self, step: usize, file: usize) {
        self.position = (step, file, 0);
    }
    fn random(&mut self, range: RangeInclusive<usize>) -> usize {
        self.position.2 = self.position.2.saturating_add(1);
        *self
            .draws
            .entry((self.position, range.clone()))
            .or_insert_with(|| self.system.random(range))
    }
    fn sha256(&mut self, p: &Path) -> Result<String> {
        self.system.sha256(p)
    }
    fn exif_date(&mut self, p: &Path) -> Option<chrono::NaiveDate> {
        self.system.exif_date(p)
    }
    fn filesystem_date(&mut self, p: &Path) -> Option<chrono::NaiveDate> {
        self.system.filesystem_date(p)
    }
    fn reorder_input(&mut self, _: &str, _: &str) -> Result<String> {
        bail!("use --batch for reorder")
    }
}
