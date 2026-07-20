# Pending work plan

This plan reconciles the current source tree, `README.md`, the local backlog in
`TODO.md`, a focused Rust/CLI safety review, and every open issue downloaded from
[`igaray/ocd-cli`](https://github.com/igaray/ocd-cli/issues) on 2026-07-20:

```sh
gh issue list --repo igaray/ocd-cli --state open --limit 200 \
  --json number,title,body,labels,url
```

The repository had 19 open issues at the time of the snapshot. `README.md` has
no TODO section; the backlog is in `TODO.md`. README's incomplete MRN
explanations and examples are tracked by issue #50 and Phase 5 below.

## Sources of pending work

### Source markers

| Location | Pending work |
|---|---|
| `src/ocd/mrn/lalrpop/mrn_parser.lalrpop:101` | Preserve and report the actual invalid replacement-pattern parse error |
| `src/ocd/mrn/pattern_match/mod.rs:78` | Reject invalid replacement florb indexes instead of silently dropping them |
| `src/ocd/mrn/pattern_match/mod.rs:145` | Return invalid match regex errors instead of panicking |
| `src/ocd/mrn/pattern_match/mod.rs:386,408` | Assert specific RNG parse errors instead of using `#[should_panic]` |
| `src/ocd/mod.rs:368` | Check and report `git mv` failures |
| `src/ocd/tss/mod.rs:75` | Implement `tss --source` instead of panicking |
| `src/main.rs:27` | Stop unimplemented subcommands from panicking |

### Open GitHub issues

| Issue | Title | Plan |
|---|---|---|
| [#19](https://github.com/igaray/ocd-cli/issues/19) | Improve insert error message | Phase 2 |
| [#20](https://github.com/igaray/ocd-cli/issues/20) | Add failure tests to lexer | Phase 2 |
| [#21](https://github.com/igaray/ocd-cli/issues/21) | Add failure tests to parser | Phase 2 |
| [#25](https://github.com/igaray/ocd-cli/issues/25) | Add tests to tss | Phase 3 |
| [#28](https://github.com/igaray/ocd-cli/issues/28) | Table output | Phase 6 |
| [#29](https://github.com/igaray/ocd-cli/issues/29) | Progress bar while renaming | Phase 6 |
| [#31](https://github.com/igaray/ocd-cli/issues/31) | Review output wrt verbosity levels | Phase 4 |
| [#32](https://github.com/igaray/ocd-cli/issues/32) | Refactor case commands | Phase 7 decision |
| [#33](https://github.com/igaray/ocd-cli/issues/33) | Fix multiple periods in filename | Phase 2 |
| [#36](https://github.com/igaray/ocd-cli/issues/36) | Use tracing | Phase 7 decision |
| [#37](https://github.com/igaray/ocd-cli/issues/37) | Improve ea | Phase 2 |
| [#38](https://github.com/igaray/ocd-cli/issues/38) | Refactor replace | Phase 7 decision |
| [#43](https://github.com/igaray/ocd-cli/issues/43) | Setup CI coverage | Phase 5 |
| [#47](https://github.com/igaray/ocd-cli/issues/47) | Collapse tss into mrn | Phase 7 decision |
| [#48](https://github.com/igaray/ocd-cli/issues/48) | Add ratatui | Phase 6 |
| [#49](https://github.com/igaray/ocd-cli/issues/49) | Make parsing tests parser agnostic | Phase 5 decision |
| [#50](https://github.com/igaray/ocd-cli/issues/50) | Extensively document MRN and add examples | Phase 5 |
| [#51](https://github.com/igaray/ocd-cli/issues/51) | ID3 Fixer | Phase 8 |
| [#52](https://github.com/igaray/ocd-cli/issues/52) | Elephant | Phase 8 |

No open issue is omitted. Current reconciliation: 16 pending, #31 and #38
conflict with their historical checkbox state, and #49 has a stale multi-parser
premise. Closed issues are not work items. `TODO.md` incorrectly links coverage
to closed issue #42; the open coverage issue is #43.

## Phase 1 — Prevent data loss and surface failures

Do these before adding features.

- **Destination collision preflight:** validate a `Plan` before presentation or
  execution. Resolve every action to its complete final destination first;
  `Move(dir)` means `dir.join(source.file_name())`. Reject duplicate final
  destinations and occupied destinations; `fs::rename` may otherwise overwrite
  data, including when two TSS inputs share a basename and date.
  Source-to-destination chains and cycles are also unsafe because
  `Plan::execute()` follows `BTreeMap` source order. Initially reject any
  destination that is another source in the plan; add temporary staging/order
  resolution only if chained renames are required. Also reject plans that act
  on both an ancestor directory and one of its descendants: renaming the parent
  first invalidates the remaining source paths. Test occupied destinations,
  duplicate TSS destinations, `A -> B -> C`, `A <-> B`, and nested directories.
- **MRN destination confinement:** require every generated MRN filename to be
  exactly one normal path component with the same parent as its source. Reject
  absolute paths, separators, `.`/`..`, and extension or replacement text that
  escapes the selected directory. Validate this after all transformations and
  before presentation; TSS remains allowed to move files intentionally.
- **Git-aware shared execution:** in `fs_rename_file`, replace `.expect()` with
  `?`, check `output.status.success()`, and return an `io::Error` containing
  status and stderr. Do not continue executing a plan after a failed action.
  Propagate `tss --git` into the plan and route both `Rename` and `Move` through
  the same final-destination executor; the option is currently accepted but
  ignored. Verify TSS behavior in a temporary Git repository.
- **Execution-aware undo journal:** generate undo data from successful side
  effects, not the speculative plan. Declining confirmation and `--dry-run`
  must not create or truncate `undo.sh`; refuse to overwrite an existing script
  without explicit opt-in. On partial failure, record only completed operations
  and emit their inverses in reverse execution order. Track and remove only
  directories actually created by this run, deepest first, never pre-existing
  directories. Shell-escape every path, write through a temporary file, and
  atomically install the finished script. This provides recovery from returned
  errors, not crash-safe journaling.
- **External SHA command:** report spawn/non-zero failures and avoid slicing
  `stdout[0..64]` without checking its length. Decide separately whether to
  replace the Linux-specific `sha256sum` invocation for portability.
- **CLI errors:** print errors to stderr and return a non-zero exit code instead
  of printing to stdout and exiting successfully.
- **Unimplemented commands:** replace the `todo!()` fallback for `id3`, `lphc`,
  and `lphs` with a clean non-zero error. Hide or remove those Clap variants
  until Phases 8.1 and 8.2 implement them.
- **Path failures:** remove `to_str()`/`unwrap()` panics in plan presentation,
  glob traversal, rename execution, and non-UTF-8 paths. Use lossy conversion
  only for display; propagate operational errors.

**Checks:** focused plan/rename tests, then `cargo test`, format, and Clippy.

## Phase 2 — MRN parser and filename correctness

This phase covers issues #19, #20, #21, #33, and #37 plus the parser-related
source TODOs.

### Validate once during parsing

Use `Program::check()` as the common validation boundary rather than checking
per file.

- Compile each `Instruction::PatternMatch` regex and return a useful error.
- Parse match expressions into escaped literal segments and typed florbs rather
  than manually escaping a subset of regex syntax. Apply `regex::escape` to all
  literal text, make each florb contribute one stable replacement capture, and
  normalize dates only for `{D}` captures. Date-looking `{X}`, `{A}`, or `{N}`
  captures must round-trip unchanged. Compile once per instruction instead of
  once per filename; test all regex metacharacters and multiple `{D}` florbs.
- Count capture groups and reject replacement florbs `{0}` and indexes greater
  than the available group count.
- Validate RNG ranges (`start < end`) before `Uniform::new`; settle whether the
  documented end is inclusive and make implementation and README agree.
- If a pattern does not match a filename, leave that filename unchanged.
  Currently an empty capture list still builds the replacement, so
  `p 'foo' 'bar'` can rename `alpha.txt` to `bar.txt`.
- Preserve the underlying replacement-pattern parse error in
  `mrn_parser.lalrpop` instead of replacing it with only
  `InvalidReplacePattern`.
- Replace the two RNG `#[should_panic]` tests with assertions against the exact
  `ParseError` variant.

### Lexer/parser diagnostics and failure tests

- **#19:** make malformed insert input such as `i text 0` report the expected
  grammar/string token rather than only `InvalidToken`.
- **#20:** add table-driven lexer failures for unknown tokens, malformed
  integers/strings, and malformed replacement components.
- **#21:** add parser failures for wrong argument order, missing arguments,
  invalid florbs/generator ranges, trailing junk, and malformed comma lists.
  Assert error variants and useful spans/messages.

### Filename transformations

- **#33, multiple periods:** preserve the complete stem when applying an
  instruction. `rename_file()` currently calls `set_file_name(filename)` and
  then `set_extension(extension)`; if `filename` still contains periods,
  `set_extension` can replace part of the transformed stem. Add the issue's
  regression case before fixing it.
- Treat insert/delete positions as character indexes, not UTF-8 byte offsets.
  Validate filename-dependent bounds too: reject or safely handle `from` past
  the end, `from > to`, and indexes that are valid for some planned filenames
  but not others.
- Make interactive reorder reject zero, invalid indexes, malformed input, and
  empty selections without panicking; retry instead.
- Correct alignment when a field is one character and its displayed index is
  two digits.
- **#37:** decide and document the intended extension syntax, then implement
  it. The issue requests `em` and an unquoted identifier; current grammar uses
  `ea 'txt'` and `er`. Do not add aliases until the desired compatibility
  policy is explicit.
- Fix `Join snaje case` to `Join snake case` in Clap help and README.

**Local `TODO.md` items covered:** florb/index range checks, robust interactive
reorder, immediate invalid-index retry, and reorder padding.

## Phase 3 — TSS completion and tests

This phase covers issue #25 and the unfinished TSS options in `TODO.md`.

- Replace the boolean `--source` with repeatable/enum values for `filename`,
  `exif`, and `filesystem`; default to the current precedence order and remove
  the runtime `todo!()`.
- Add an option for the image extensions considered by TSS, while retaining the
  current set as defaults.
- Make image extension matching exact and ASCII-case-insensitive.
- Fix/simplify `is_hidden`; `(s != "." || s != "./")` is a tautology, and entry
  paths should have explicit, tested hidden-file behavior.
- Compare creation dates by calendar date rather than nanosecond-precise
  `DateTime`, so files created today are actually skipped as documented.
- Format destination dates as `YYYY-MM-DD` with zero-padded month/day.
- Make `regex_date` use named captures instead of fragile numeric offsets.
- Fix the `{D}` typo (`[0-9];{4}`), use one canonical date regex, and test its
  integration with MRN.
- Return a validated date type such as `NaiveDate` from shared date parsing
  rather than unchecked `(year, month, day)` tuples. Regexes should identify
  candidates, while calendar validation rejects impossible dates and accepts
  valid leap days. Centralize zero-padded formatting for TSS and `{D}`.
- Make `filename_date()` inspect only `path.file_name()`, not the full path; a
  date in a parent directory must not suppress EXIF or metadata fallback.
- Treat malformed EXIF as a failed source rather than a panic. Empty ASCII
  vectors, invalid UTF-8, invalid dates, and NUL-terminated values need focused
  tests and must fall through to the next configured source.
- Add #25 tests for source precedence/filtering, image filtering, recursion,
  date padding, filename dates, EXIF fallback where practical, metadata's
  today guard, hidden files, no-date files, dated parent directories, calendar
  validation, and malformed EXIF payloads.

Do not collapse TSS into MRN here; that is the separate #47 architecture
choice in Phase 7.

## Phase 4 — Output and verbosity

This phase covers issue #31 and the current output defects.

- Audit every output site in MRN, pattern matching, TSS, shared plan code, and
  `main`; define which messages appear at Silent/Low/Medium/High/Debug.
- Fix the MRN verbosity banner, whose `>= Verbosity::Silent` condition prints
  even under `--silent`; it should be Debug-only or removed.
- Route pattern-match diagnostics and external-command errors through the same
  policy rather than unconditional `println!`/`eprintln!` calls.
- Keep error output visible and on stderr even when ordinary output is silent.
- Add small output-policy tests so #31 can be closed rather than repeatedly
  re-audited.

Do not introduce a logging abstraction solely for this phase. The tracing
choice remains under #36 in Phase 7.

## Phase 5 — Documentation, test organization, and CI coverage

This phase covers issues #43, #49, and #50.

### README / #50

- Fill in the MRN match-florb documentation with `{A}`, `{N}`, `{X}`, and
  `{D}` behavior and examples.
- Document replacement references, sequential/random generators, SHA behavior,
  range bounds, padding, and failure behavior from tests rather than guesses.
- Add dry-run examples for common case, replacement, extension, glob,
  recursion, pattern, and undo workflows.
- Correct existing false examples/options: the rewrite example uses unsupported
  lowercase `{a}`/`{n}` and reversed insert operands; GLOB is positional rather
  than `-g`; and the verbosity section incorrectly calls level 0 silent even
  though zero `-v` flags means Low.
- Correct `Interative Reorder` and other stale help text.
- Regenerate command help excerpts from the current binary after CLI changes.
- Do **not** remove a `--parser handwritten|lalrpop` section: current README has
  no such section.

### Parser test organization / #49

Only the LALRPOP parser is currently wired up. Before implementing #49, choose
one of these outcomes:

1. close/reword it because there is no second parser implementation; or
2. expose parser behavior through a small shared test helper so tests specify
   language behavior without importing generated parser internals.

Do not build speculative parser interfaces for a removed handwritten parser.

### Coverage / #43

- Add coverage only after the missing TSS and failure tests above.
- Run coverage in CI and publish a report/artifact; set a threshold only after
  measuring a stable baseline.
- Modernize the old `actions/checkout@v2` and `actions-rs/*` workflow while
  touching CI, keeping check/test/fmt/Clippy equivalent.

### Repository validation boundary

`bmcleaner/` is a separate Cargo package but is tracked in this repository and
is not covered by root Cargo commands. Decide whether it remains a maintained
deliverable. If so, add an explicit CI job or matrix entry for its tests,
formatting, and Clippy, fix its current formatting drift, ignore its nested
`target/`, and add focused tests before treating a green zero-test run as
behavioral coverage. Workspace membership and shared release cadence remain
separate decisions.

## Phase 6 — Optional UI features

These are valid open requests but are not prerequisites for correctness.
Implement independently and only with an accepted UX scope.

- **#28 Table output:** first try improving the existing formatted plan output;
  add a dependency only if variable-width/terminal behavior requires it.
- **#29 Progress bar:** add only for execution, where work can be slow; avoid a
  bar for dry-run planning unless measurements justify it.
- **#48 Ratatui mode:** interactive file filters/glob, MRN program editing,
  per-instruction preview, and plan preview. Keep the rename engine UI-agnostic
  before introducing the TUI.
- Local reorder ideas: optional `current / total`, index ranges, and prettier
  field-index rendering (the `TODO.md` suggestion mentions Ariadne). These can
  land without Ratatui if they remain small.

## Phase 7 — Decisions and structural work

These issues need an explicit scope decision before implementation; #38 also
conflicts directly with its completed GitHub checkboxes.

### #32 — Refactor case commands

Choose whether to keep the stable short commands or replace them with one
parameterized case operation. Define compatibility and migration syntax first;
then update tokens, grammar, `Instruction`, help, README, and parser tests.

### #38 — Refactor replace

The issue body is fully checked but the issue remains open, while current code
still supports both `r <match> <text>` and two-letter replacement shortcuts.
Verify whether the checked work is considered complete. Either close the issue
or rewrite it with the exact remaining syntax change; do not infer another
refactor from the title alone.

### #36 — Use tracing

`tracing` is already a dependency but unused. Decide between:

- use it for structured diagnostics and for a future TUI subscriber; or
- remove it and close #36 until a concrete structured-logging consumer exists.

Do not keep an unused dependency indefinitely.

### #47 — Collapse TSS into MRN

Treat this as a product/architecture migration, not a refactor hidden among bug
fixes. Define the MRN instruction syntax, image/source filters, move+rename plan
semantics, directory creation, interaction with glob/recursion, and migration
of `ocd tss`. The migration must also settle unified WalkDir/max-depth and glob
filtering, move/rename/no-op actions, intermediate versus final paths, grammar
coverage for the new instruction, created-directory tracking, and one shared
filesystem execution path. Preserve TSS behavior and tests before removing the
subcommand.

### Maintenance items without open issues

- Decide whether replacing the custom git-version build logic with `shadow-rs`
  is worth a dependency. The minimal alternative is to make `build.rs` handle
  missing git/non-repository builds with `unknown` and fail clearly on LALRPOP
  errors.
- Pin wildcard dependencies to the versions in `Cargo.lock`; preserve the lock
  file and remove only dependencies proven unused after the #36 decision.
- Add `mkdir -p ~/.local/bin` to `make install`, optional test/lint Make targets,
  and `undo.sh` to `.gitignore`.
- Deduplicate MRN/TSS Clap fields only after #47 is decided; otherwise this
  refactor creates avoidable churn.
- Delete obsolete commented-out implementations when touching their functions.
- Moving thread RNG into configuration is optional; do it only if deterministic
  tests or injectable randomness are required.

## Phase 8 — Separate product features

These open issues are pending but intentionally outside the core rename/TSS
stabilization path.

### 8.1 #51 — ID3 Fixer

The issue has no acceptance criteria. Define supported tag formats, read/write
behavior, backup/dry-run semantics, filename-to-tag mapping, and platform/file
encoding constraints before implementation. Until then, hide the command.

### 8.2 #52 — Elephant

The issue has no acceptance criteria. `TODO.md` suggests a singleton daemon,
configuration, SQLite inventory, filesystem detection, and macOS/Linux
notifications. Split those into independently testable issues and define the
client/server protocol before implementing `lphc`/`lphs`. Until then, hide both
commands.

## Suggested order

1. Phase 1: data-loss prevention and reliable errors.
2. Phase 2: MRN correctness and parser failure coverage.
3. Phase 3: finish and test TSS.
4. Phase 4: make output behavior consistent.
5. Phase 5: document verified behavior and add coverage.
6. Triage Phase 7 decisions and close/rewrite stale issues.
7. Phase 6 UI and Phase 8 products only when explicitly prioritized.

Each implementation phase must leave these root-crate checks green:

```sh
cargo test
cargo fmt --all -- --check
cargo clippy -- -D warnings
```

`bmcleaner/` is an independent package, not a workspace member. Until CI covers
it, repository-wide validation also requires running the same commands with
`--manifest-path bmcleaner/Cargo.toml`.
