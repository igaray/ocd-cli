//! Main OCD module.
//!
//! `cli` defines the command line. `mrn`, `tss` and `pkb` are the subcommands.
//! `plan`, `preflight`, `execution`, `files`, `prompt`, `options` and `date` are shared by them.

pub mod cli;
mod date;
mod execution;
mod files;
pub mod mrn;
mod options;
pub mod pkb;
mod plan;
mod preflight;
mod prompt;
pub mod tss;
