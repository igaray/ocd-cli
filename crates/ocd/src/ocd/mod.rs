//! Main OCD module.
//!
//! `cli` defines the command line. `mrn`, `tss` and `pkb` are the subcommands.
//! `plan`, `preflight`, `execution`, `journal`, `files`, `prompt`, `options` and `date` are shared by them.

pub mod cli;
mod date;
mod execution;
mod files;
mod journal;
pub mod mrn;
mod options;
mod ordering;
mod output;
pub mod pkb;
mod plan;
mod preflight;
mod prompt;
mod selection;
pub mod tss;
