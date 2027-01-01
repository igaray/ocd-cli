# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Commands

- `cargo build` — debug build (release: `make build` or `cargo build --release`)
- `cargo test --workspace` — run all tests
- `cargo test <name>` — run a single test, e.g. `cargo test parse_pattern_match`
- `cargo fmt --all -- --check` — format check (CI enforces this)
- `make check` — formatting, lint and locked workspace tests
- `cargo lint` — clippy over the whole workspace, all targets, `-D warnings` (CI enforces this)
- `make complexity` — rank functions by cognitive complexity
- `make install` / `make uninstall` — `cargo install --locked --path crates/ocd` / `cargo uninstall ocd-cli`; the binary goes to `~/.cargo/bin/`

## Workspace

This is a Cargo workspace. `crates/ocd` (package `ocd-cli`) is the main crate and builds the `ocd` binary; `crates/dlurl` is a library used by `ocd pkb dlurl`.

Code health rules apply to every crate:

- Lints live in `[workspace.lints]` in the root `Cargo.toml`; each crate declares `[lints] workspace = true`. rustc's `unsafe_code` is denied and `missing_docs` is required for public items. Clippy's `pedantic` and `nursery` groups are denied, plus `arithmetic_side_effects`, `indexing_slicing`, `string_slice`, `as_conversions`, `panic_in_result_fn`, `exit` and `unchecked_time_subtraction`. Complexity thresholds are in `clippy.toml` (cognitive complexity 10, nesting 4).
- `rustfmt.toml` and `rust-toolchain.toml` (pinned toolchain, edition 2024) are at the root.
- Dependency versions live in `[workspace.dependencies]`; crates use `name.workspace = true`.
- A new crate goes in `crates/` and inherits all of the above.
- Non-test code does not panic: `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!` and `unreachable!` are denied by clippy. Return an `anyhow` error with context instead. Unit tests are exempt (`clippy.toml`); integration test files opt out with a crate-level `#![allow]`.
- Exceptions are `#[expect(..., reason = "...")]` on the item, never a blanket allow. There are three: `clippy::future_not_send` on `dlurl::run` (the parsed page is not `Send`) and `clippy::struct_excessive_bools` on the `mrn` and `tss` argument structs (command-line flags). The two generated LALRPOP parser modules allow every clippy group.

## Architecture

`ocd` is a Rust CLI (clap derive) for batch file renaming. `crates/ocd/src/main.rs` dispatches subcommands; `mrn` (mass rename), `tss` (timestamp sort) and `pkb` (`bmcleaner`, `dlurl`) are implemented — `id3`, `lphc`, `lphs` are `todo!()` stubs.

### Build-time code generation

`crates/ocd/build.rs` does two things that matter when editing:

1. Runs LALRPOP over all `.lalrpop` grammar files, generating parsers into `OUT_DIR`. The generated modules are pulled in via `include!(concat!(env!("OUT_DIR"), ...))` in `crates/ocd/src/ocd/mrn/lalrpop/mod.rs` — so grammar changes require a rebuild, and grammar files won't show up in plain grep of compiled symbols.
2. Embeds the git commit hash into the `VERSION_STR` env var, used by clap's `#[clap(version)]`. Without `git`, or outside a git checkout, the version is the plain crate version.

### Parsing pipeline (mrn)

There are two languages. The instruction language has a Logos-derived lexer feeding a LALRPOP parser: token-matching rules live in `#[derive(Logos)]` annotations on the `Token` enum (`mrn_tokens.rs`), and `mrn_lexer.rs` is only a handwritten iterator wrapper adapting Logos output to what LALRPOP expects. The pattern language inside the strings of `p` is parsed by hand; the grammar action for `p` calls those parsers, so one parse of the rule string covers both.

- **MRN instruction language** (`crates/ocd/src/ocd/mrn/lalrpop/`): parses the comma-separated rule string (e.g. `"s l,r s u,i 0 'x'"`) into `Vec<Instruction>` (`crates/ocd/src/ocd/mrn/program.rs`). The `Instruction` enum is the central IR — adding a new rule means touching tokens, lexer, grammar, `Instruction`, `apply_instruction` in `crates/ocd/src/ocd/mrn/interpreter/mod.rs`, and the `apply_*` function in `crates/ocd/src/ocd/mrn/transform.rs`.
- **Diagnostics** (`crates/ocd/src/ocd/mrn/diagnostics.rs`): `parse_program` returns a `Diagnostic` (message, byte span in the rule string, label, optional help) for an invalid rule string, and `Diagnostic::render` draws it with `ariadne`. The lexer wrapper gives Logos errors a span, a word that is no instruction is `Token::Unknown` so the parser reports it with what it expected, and grammar actions report their own errors as `LexicalError` variants with a span (`DeleteRange`, `Pattern`). Tests assert the parts of a `Diagnostic`, not the drawing; only a few check the rendered text.
- **Pattern language** (`crates/ocd/src/ocd/mrn/pattern_match/`): used inside the `p '<match>' '<replace>'` instruction. The match side is literal text and "florbs" (`{A}`, `{N}`, `{T}`, `{X}`, `{D}`); `MatchPattern::parse` (`match_pattern.rs`) escapes the literal text, gives each florb one capture group and compiles the regex once, while the rules are parsed. `braces.rs` is the brace syntax (`{...}` groups, `{{`/`}}` escapes) that both sides share. `replace_pattern::parse` turns the replace side into `ReplacePatternComponent`s (florb numbers, literals, sequential/random number generators, sha generator); text outside braces is literal as written.

### Plan / execute model

MRN opens the Ratatui editor (`mrn/tui/`) by default. Use `--noui` in batch tests and scripts or use the equivalent `--batch`. Preview workers never write. Only Enter on the current reviewed plan can execute it after freshness and preflight checks.

Shared infrastructure lives in `crates/ocd/src/ocd/`: `plan.rs` (`Plan`, `PlannedChange`, `ChangeKind`), `preflight.rs` (plan safety checks), `execution.rs` (`carry_out`), `files.rs` (rename and move helpers), `prompt.rs` (confirmation), `options.rs` (`Mode`, `Verbosity`, `OutputArgs`, `ExecutionArgs`) and `cli.rs` (the top-level command line). Shared `selection.rs` handles depth, extension filters, MRN glob precedence and command-specific traversal policies before ordering. Within `mrn`, `args.rs` holds the arguments, `name.rs` is a file name as text (the interpreter changes a `Name`, never a path, and the path is built once after the whole program), `transform.rs` holds the file name transformations, and `interpreter/` evaluates each instruction across sources in the order supplied by `ordering/` before constructing final actions. MRN `tss` accepts distinct positional p/e/f sources (default p e f) in files mode. It changes only the working date folder beneath the selected root; missing dates preserve earlier changes. Standalone TSS builds a typed `Instruction::DateSort` program directly, without parsing MRN text. Keep effects (hashing, random draws and physical date lookups) injectable. Share one `interpreter::Dates` cache across ordering and evaluation, including unavailable metadata. Recompute path dates from working text and the assigned date folder, never by resolving rewritten names. Date-only programs preserve OS basenames. Cache digests only on working files; do not carry counters or digests on the parsed program. Both commands build a `Plan` — an insertion-ordered `IndexMap<PathBuf, PlannedChange>` from original source to complete destination and optional date source, excluding identities — then hand it to `execution::carry_out`, which presents it, asks for confirmation (unless `--yes` or `--dry-run`), executes, and optionally writes an `undo.sh` script. The concrete `Output` in `output/` owns MRN and TSS verbosity policy. Derive rename, move or both from the paths. A pure move displays its parent directory, but preflight, execution and undo always use the full target. Keep text rendering in `output/plan.rs` separate from the structured plan. Borrow data for debug diagnostics and defer expensive formatting until Debug. Plans and summaries go to stdout; diagnostics go to stderr. Keep prompts in `prompt.rs`: silence does not grant consent. Empty plans skip confirmation and execution. `carry_out` first runs `preflight::check`, which refuses a plan that would overwrite or lose a file (shared or occupied destinations, chains, nested sources). New safety checks on a plan belong there. Renames can go through `git mv` with `--git`. No renames or moves happen until `Plan::execute()`, which records every completed step in a `Journal` (`journal.rs`). With `--undo`, `undo.sh` is written after execution from that journal, so it describes what was really done, also after a failure part way. It is not written for a dry run, a declined confirmation or a plan that did nothing, and an existing `undo.sh` is never overwritten.

`crates/ocd/src/ocd/date.rs` is shared date extraction (absolute path components, EXIF, filesystem metadata, returning a `chrono::NaiveDate` tracked via `DateSource`) used both by tss and the `{D}` florb.

### Tests

Unit tests sit next to the code. Large ones are in sibling files: `crates/ocd/src/ocd/mrn/transform_tests.rs` (insert, delete, replace, sanitize), `crates/ocd/src/ocd/mrn/style/` (character and word formatting), `crates/ocd/src/ocd/mrn/language_tests.rs` (parser-independent instruction semantics via `parse_program`), `crates/ocd/src/ocd/mrn/lalrpop/tests.rs` (backend-specific lexer tests) and `crates/ocd/src/ocd/mrn/pattern_match/tests.rs` (a name, a match pattern and a replace pattern give a new name). `crates/ocd/src/ocd/mrn/program_tests.rs` runs whole rule programs over a list of paths. Small ones are inline `#[cfg(test)]` modules, e.g. in `plan.rs`, `tss/mod.rs`, `mrn/listing.rs` and `date.rs`.

Command-line tests live in `crates/ocd/tests/cli/` (one test binary: `mrn.rs`, `tss.rs`, `pkb.rs`, fixtures in `common.rs`). They run the built `ocd` binary in a temporary directory with `assert_cmd` and `assert_fs`, and compare the exact output and the resulting file tree. Tests marked `CURRENT BEHAVIOR` pin output that is questionable; change them only on purpose. `crates/ocd/tests/dlurl_requests.rs` covers `ocd pkb dlurl` against a local HTTP server.

## Notes

- The README documents a `--parser handwritten|lalrpop` option that no longer exists; only the LALRPOP parser is wired up (`parse_with_lalrpop`).
- Verbosity is a shared pattern: `-v` count plus `--silent`, resolved by `OutputArgs` into a `Verbosity` enum; output code branches on it rather than using a logging framework.
