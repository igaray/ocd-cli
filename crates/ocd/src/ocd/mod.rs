//! Main OCD module.
//!
//! `cli` defines the command line. `mrn`, `tss` and `pkb` are the subcommands.
//! `plan`, `files`, `prompt`, `options` and `date` are shared by them.

pub(crate) mod cli;
mod date;
mod files;
pub(crate) mod mrn;
mod options;
pub(crate) mod pkb;
mod plan;
mod prompt;
pub(crate) mod tss;
