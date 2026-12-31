//! Per-preview evidence, not an executable plan. Each column is appended in
//! collection order, so inspecting one file needs no scan of earlier sources.
use super::{
    DateSource, Dates, Effects, Instruction, Interpreter, NaiveDate, Name, Outcome, Path, Program,
    Result, WorkingFile,
};
use std::{collections::HashMap, ops::RangeInclusive};

type Date = Option<(DateSource, NaiveDate)>;
type Column<T> = HashMap<usize, Vec<(usize, T)>>;

#[derive(Default)]
pub(in crate::ocd::mrn) struct Inputs {
    ranks: Column<usize>,
    draws: Column<usize>,
    dates: Column<Date>,
    hashes: HashMap<usize, (usize, String)>,
    pub failure: Option<(usize, usize)>,
}

impl Inputs {
    pub fn observations(
        &self,
        digests: bool,
        mut emit: impl FnMut(usize, usize, usize, &str, Option<String>) -> Result<()>,
    ) -> Result<()> {
        for (kind, (&step, values)) in self
            .ranks
            .iter()
            .map(|v| ("sequence_rank", v))
            .chain(self.draws.iter().map(|v| ("random", v)))
        {
            let mut previous = None;
            let mut occurrence = 0usize;
            for &(file, value) in values {
                occurrence = previous
                    .filter(|i| *i == file)
                    .map_or(1, |_| occurrence.saturating_add(1));
                previous = Some(file);
                emit(file, step, occurrence, kind, Some(value.to_string()))?;
            }
        }
        for (&step, values) in &self.dates {
            for &(file, date) in values {
                let kind = match date.map(|v| v.0) {
                    Some(DateSource::Path) => "date_path",
                    Some(DateSource::Filesystem) => "date_filesystem",
                    Some(DateSource::Exif) => "date_exif",
                    None => "date_miss",
                };
                emit(file, step, 1, kind, date.map(|v| v.1.to_string()))?;
            }
        }
        if digests {
            for (&file, (step, digest)) in &self.hashes {
                emit(file, *step, 1, "sha256", Some(digest.clone()))?;
            }
        }
        Ok(())
    }

    pub fn rank(&mut self, step: usize, file: usize, index: usize) {
        let column = self.ranks.entry(step).or_default();
        if column.last().is_none_or(|&(i, _)| i != file) {
            column.push((file, index));
        }
    }
    pub fn draw(&mut self, step: usize, file: usize, value: usize) {
        self.draws.entry(step).or_default().push((file, value));
    }
    pub fn date(&mut self, step: usize, file: usize, value: Date) {
        self.dates.entry(step).or_default().push((file, value));
    }
    pub fn hash(&mut self, step: usize, file: usize, value: String) {
        self.hashes.insert(file, (step, value));
    }
}

fn values<T>(columns: &Column<T>, step: usize, file: usize) -> &[(usize, T)] {
    let Some(column) = columns.get(&step) else {
        return &[];
    };
    let start = column.partition_point(|&(i, _)| i < file);
    column.get(start..).unwrap_or_default()
}

struct Replay<'a> {
    inputs: &'a Inputs,
    file: usize,
    step: usize,
    draw: usize,
    missing: bool,
}
impl Effects for Replay<'_> {
    fn sequence(&mut self, _: usize) -> usize {
        self.value(&self.inputs.ranks, 0)
    }
    fn random(&mut self, _: RangeInclusive<usize>) -> usize {
        let index = self.draw;
        self.draw = self.draw.saturating_add(1);
        self.value(&self.inputs.draws, index)
    }
    fn sha256(&mut self, _: &Path) -> Result<String> {
        self.inputs
            .hashes
            .get(&self.file)
            .map(|(_, value)| value.clone())
            .ok_or_else(|| anyhow::anyhow!("missing preview digest"))
    }
    fn exif_date(&mut self, _: &Path) -> Option<NaiveDate> {
        self.missing = true;
        None
    }
    fn filesystem_date(&mut self, _: &Path) -> Option<NaiveDate> {
        self.missing = true;
        None
    }
}
impl Replay<'_> {
    fn value(&mut self, column: &Column<usize>, index: usize) -> usize {
        if let Some(&(i, value)) = values(column, self.step, self.file).get(index)
            && i == self.file
        {
            return value;
        }
        self.missing = true;
        0
    }
}

pub(in crate::ocd::mrn) struct Step {
    pub path: String,
    pub outcome: Outcome,
}

impl WorkingFile {
    // Do not validate, normalize or join an intermediate stem as a path.
    fn display(&self, root: &Path) -> String {
        let name = self.name.as_ref().map_or_else(
            || {
                self.source
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            },
            Name::file_name,
        );
        if let Some((_, day)) = self.folder {
            return format!("{day}/{name}");
        }
        let relative = self.source.strip_prefix(root).unwrap_or(&self.source);
        match relative.parent().filter(|dir| !dir.as_os_str().is_empty()) {
            Some(dir) => format!("{}/{name}", dir.display()),
            None => name,
        }
    }
}

impl Inputs {
    fn assign_date(&self, step: usize, index: usize, file: &mut WorkingFile) -> Result<Outcome> {
        let Some(&(i, date)) = values(&self.dates, step, index).first() else {
            anyhow::bail!("missing date observation")
        };
        anyhow::ensure!(i == index, "missing date observation");
        let Some((source, _)) = date else {
            return Ok(Outcome::NoDate);
        };
        file.folder = date;
        Ok(Outcome::Date(source))
    }
    pub fn inspect(
        &self,
        program: &Program,
        root: &Path,
        index: usize,
        source: &Path,
        name: Option<Name>,
    ) -> Result<Vec<Step>> {
        let mut file = WorkingFile {
            source: source.to_owned(),
            name,
            folder: None,
            digest: None,
        };
        let mut replay = Replay {
            inputs: self,
            file: index,
            step: 0,
            draw: 0,
            missing: false,
        };
        let output = crate::ocd::output::Output::new(crate::ocd::options::Verbosity::Silent);
        let mut steps = Vec::new();
        for (step, instruction) in program.instructions().iter().enumerate() {
            if self.failure.is_some_and(|stop| (step, index) >= stop) {
                break;
            }
            replay.step = step;
            replay.draw = 0;
            let outcome = if matches!(instruction, Instruction::DateSort(_)) {
                self.assign_date(step, index, &mut file)?
            } else {
                Interpreter {
                    output: &output,
                    effects: &mut replay,
                }
                .apply_instruction(
                    root,
                    &mut Dates::default(),
                    index,
                    &mut 0,
                    instruction,
                    &mut file,
                )?
            };
            anyhow::ensure!(!replay.missing, "missing generator observation");
            steps.push(Step {
                path: file.display(root),
                outcome,
            });
        }
        Ok(steps)
    }
}
