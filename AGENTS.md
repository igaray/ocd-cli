# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Commands

- `cargo build` — debug build (release: `make build` or `cargo build --release`)
- `cargo test` — run all tests
- `cargo test <name>` — run a single test, e.g. `cargo test parse_pattern_match`
- `cargo fmt --all -- --check` — format check (CI enforces this)
- `cargo clippy -- -D warnings` — lint (CI fails on any warning)
- `make install` / `make uninstall` — copy/remove the release binary in `~/.local/bin/`

## Architecture

`ocd` is a Rust CLI (clap derive) for batch file renaming. `src/main.rs` dispatches subcommands; only `mrn` (mass rename) and `tss` (timestamp sort) are implemented — `id3`, `lphc`, `lphs` are `todo!()` stubs.

### Build-time code generation

`build.rs` does two things that matter when editing:

1. Runs LALRPOP over all `.lalrpop` grammar files, generating parsers into `OUT_DIR`. The generated modules are pulled in via `include!(concat!(env!("OUT_DIR"), ...))` in `src/ocd/mrn/lalrpop/mod.rs` and `src/ocd/mrn/pattern_match/mod.rs` — so grammar changes require a rebuild, and grammar files won't show up in plain grep of compiled symbols.
2. Embeds the git commit hash into the `VERSION_STR` env var, used by clap's `#[clap(version)]`. The output of `git rev-parse HEAD` is unwrapped: the build panics if `git` is not installed, and produces a malformed version string (e.g. `0.0.1-`) when building outside a git repo.

### Parsing pipeline (mrn)

There are two separate grammars, each with a Logos-derived lexer feeding a LALRPOP parser. Token-matching rules live in `#[derive(Logos)]` annotations on the `Token` enums (`mrn_tokens.rs`, `replace_pattern_tokens.rs`); the `*_lexer.rs` files are only handwritten iterator wrappers adapting Logos output to what LALRPOP expects.

- **MRN instruction language** (`src/ocd/mrn/lalrpop/`): parses the comma-separated rule string (e.g. `"cl,rsu,i 0 'x'"`) into `Vec<Instruction>` (`src/ocd/mrn/program.rs`). The `Instruction` enum is the central IR — adding a new rule means touching tokens, lexer, grammar, `Instruction`, and the `apply_*` logic in `src/ocd/mrn/mod.rs`.
- **Replace pattern language** (`src/ocd/mrn/pattern_match/`): used inside the `p '<match>' '<replace>'` instruction. The match side is not a grammar — `process_match()` rewrites "florbs" (`{A}`, `{N}`, `{X}`, `{D}`) into regex capture groups by string substitution. The replace side parses into `ReplacePatternComponent`s (capture references, literals, sequential/random number generators, sha generator).

### Plan / execute model

Shared infrastructure lives in `src/ocd/mod.rs`. Both commands build a `Plan` — a `BTreeMap<PathBuf, Action>` where `Action` is `Rename` (mrn) or `Move` (tss) — then: present it to the user, optionally write an `undo.sh` script, ask for confirmation (unless `--yes` or `--dry-run`), and execute. Renames can go through `git mv` with `--git`. No renames or moves happen until `Plan::execute()` — but note `--undo` writes `undo.sh` to disk before confirmation, so declining still leaves that file behind.

`src/ocd/date.rs` is shared date extraction (filename regex, EXIF, filesystem metadata, tracked via `DateSource`) used both by tss and the `{D}` florb.

### Tests

Tests are inline `#[cfg(test)]` modules: `src/ocd/mrn/mod.rs` (the core transformations — case, insert, delete, replace, sanitize), `src/ocd/mrn/lalrpop/mod.rs` (instruction parsing), `src/ocd/mrn/pattern_match/mod.rs` (pattern matching/generators), and `src/ocd/date.rs`.

## Notes

- The README documents a `--parser handwritten|lalrpop` option that no longer exists; only the LALRPOP parser is wired up (`parse_with_lalrpop`).
- Verbosity is a shared pattern: `-v` count plus `--silent`, resolved through the `Speaker` trait into a `Verbosity` enum; output code branches on it rather than using a logging framework.
