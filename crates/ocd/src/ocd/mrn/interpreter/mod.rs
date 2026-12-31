//! Evaluate MRN rules in instruction order.
use super::name::{Kind, Name};
use super::pattern_match;
use super::program::{Instruction, Program};
use super::transform::{apply_delete, apply_insert, apply_replace};
use crate::ocd::date::DateSource;
use crate::ocd::output::Output;
use crate::ocd::plan::Plan;
use anyhow::Result;
use chrono::NaiveDate;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
mod dates;
pub(super) mod trace;
pub use dates::Dates;
mod effects;
pub(super) mod recording;
pub(super) use effects::Effects;
pub use effects::SystemEffects;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcome {
    Applied,
    Date(DateSource),
    NoMatch,
    NoDate,
    Directory,
}

pub(super) struct WorkingFile {
    pub source: PathBuf,
    // Date-only programs retain the original OS filename without UTF-8 decoding.
    pub name: Option<Name>,
    pub folder: Option<(DateSource, NaiveDate)>,
    pub digest: Option<String>,
}

impl WorkingFile {
    fn text(&mut self) -> Result<&mut Name> {
        self.name
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("text instruction requires a decoded name"))
    }

    fn finish(self, root: &Path, plan: &mut Plan) -> Result<()> {
        // Validate transformed text before placing its basename under a date folder.
        let mut destination = match self.name {
            Some(name) => name.replace_in(&self.source)?,
            None => self.source.clone(),
        };
        if let Some((_, day)) = self.folder {
            destination = root
                .join(day.to_string())
                .join(crate::ocd::files::file_name(&destination)?);
        }
        plan.insert(
            self.source,
            destination,
            self.folder.map(|(source, _)| source),
        );
        Ok(())
    }

    /// A fresh working file per evaluation keeps the digest local to that run.
    pub fn digest(&mut self, effects: &mut dyn Effects) -> Result<&str> {
        if let Some(ref digest) = self.digest {
            return Ok(digest);
        }
        Ok(self.digest.insert(effects.sha256(&self.source)?))
    }
}

pub struct Interpreter<'a> {
    pub output: &'a Output,
    pub effects: &'a mut dyn Effects,
}

impl Interpreter<'_> {
    #[cfg(test)]
    pub(super) fn evaluate(&mut self, program: &Program, files: Vec<PathBuf>) -> Result<Plan> {
        self.evaluate_at(Path::new("."), program, files, Dates::default())
    }

    /// Each instruction sees the previous instruction's names, in selected collection order.
    /// Only final names become paths; an intermediate stem may be empty.
    pub fn evaluate_at(
        &mut self,
        root: &Path,
        program: &Program,
        files: Vec<PathBuf>,
        dates: Dates,
    ) -> Result<Plan> {
        self.evaluate_with_names(
            root,
            program,
            files.into_iter().enumerate(),
            dates,
            &HashMap::new(),
            |_, source| Kind::from_directory(source.is_dir()).name(source),
        )
    }

    /// Corrections seed the working name, never the physical source or collection order.
    pub(super) fn evaluate_with_names(
        &mut self,
        root: &Path,
        program: &Program,
        files: impl Iterator<Item = (usize, PathBuf)>,
        mut dates: Dates,
        names: &HashMap<PathBuf, Name>,
        original: impl Fn(usize, &Path) -> Result<Name>,
    ) -> Result<Plan> {
        // Preserve MRN's initial name validation, but never require a UTF-8
        // basename for a standalone date sort.
        let date_only = !program.instructions().is_empty()
            && program
                .instructions()
                .iter()
                .all(|rule| matches!(rule, Instruction::DateSort(_)));
        let mut working = Vec::with_capacity(files.size_hint().0);
        // Preserve snapshot indexes even when the caller omits rows.
        for (index, source) in files {
            working.push((
                index,
                WorkingFile {
                    name: match names.get(&source) {
                        Some(name) => Some(name.clone()),
                        None if date_only
                            || (program.instructions().is_empty() && !names.is_empty()) =>
                        {
                            None
                        }
                        None => Some(original(index, &source)?),
                    },
                    folder: None,
                    digest: None,
                    source,
                },
            ));
        }
        for (step, instruction) in program.instructions().iter().enumerate() {
            let mut matched = 0;
            for (index, file) in &mut working {
                let index = *index;
                self.effects.begin_file(step, index);
                let result = self.apply_instruction(
                    root,
                    &mut dates,
                    index,
                    &mut matched,
                    instruction,
                    file,
                );
                result.inspect_err(|_| self.effects.failed(step, index))?;
            }
        }
        let mut plan = Plan::new();
        for (_, file) in working {
            file.finish(root, &mut plan)?;
        }
        Ok(plan)
    }

    fn date_sort(
        &mut self,
        root: &Path,
        file: &mut WorkingFile,
        sources: &[DateSource],
        dates: &mut Dates,
    ) -> Result<Outcome> {
        let name = file.name.as_ref().map(Name::file_name);
        let result = dates.find(
            self,
            &file.source,
            sources,
            name.as_deref(),
            file.folder.map(|(_, day)| day),
        )?;
        self.effects.date_result(result);
        let Some((source, day)) = result else {
            self.output.skipped(&file.source, "no date");
            return Ok(Outcome::NoDate);
        };
        if file.source.parent() == Some(root.join(day.to_string()).as_path()) {
            self.output.skipped(&file.source, "already sorted");
        }
        file.folder = Some((source, day));
        Ok(Outcome::Date(source))
    }

    fn apply_instruction(
        &mut self,
        root: &Path,
        dates: &mut Dates,
        index: usize,
        matched: &mut usize,
        instruction: &Instruction,
        file: &mut WorkingFile,
    ) -> Result<Outcome> {
        if let Some(name) = &file.name {
            self.output
                .instruction(index, &file.source, || name.file_name(), instruction);
        }
        let updated = match (instruction, file.name.as_mut()) {
            (Instruction::DateSort(sources), _) => {
                return self.date_sort(root, file, sources, dates);
            }
            (_, None) => anyhow::bail!("text instruction requires a decoded name"),
            (Instruction::Style(style), Some(name)) => style.apply(&name.stem),
            (Instruction::Replace { pattern, replace }, Some(name)) => {
                apply_replace(&name.stem, pattern, replace)
            }
            (Instruction::Insert { position, text }, Some(name)) => {
                apply_insert(&name.stem, text, position)
            }
            (Instruction::Delete { from, to }, Some(name)) => apply_delete(&name.stem, *from, to),
            (
                Instruction::PatternMatch {
                    match_pattern,
                    replace_pattern,
                },
                Some(_),
            ) => {
                let Some(updated) =
                    pattern_match::apply(self, *matched, file, match_pattern, replace_pattern)?
                else {
                    return Ok(Outcome::NoMatch);
                };
                *matched = matched
                    .checked_add(1)
                    .ok_or_else(|| anyhow::anyhow!("too many pattern matches"))?;
                updated
            }
            (Instruction::ExtensionModify(_) | Instruction::ExtensionRemove, Some(name))
                if name.is_directory() =>
            {
                return Ok(Outcome::Directory);
            }
            (Instruction::ExtensionModify(extension), Some(name)) => {
                name.set_extension(extension);
                return Ok(Outcome::Applied);
            }
            (Instruction::ExtensionRemove, Some(name)) => {
                name.set_extension("");
                return Ok(Outcome::Applied);
            }
        };
        file.text()?.stem = updated;
        Ok(Outcome::Applied)
    }
}

#[cfg(test)]
mod tests;
