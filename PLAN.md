# PLAN: Resolve outstanding TODOs and codebase improvements

Phases 1–4 cover every `// TODO` comment and `todo!()` macro in the codebase.
Phases 5–8 cover further improvements surfaced by a full audit: correctness
bugs, robustness hardening, project hygiene, and refactors/tests. Items are
grouped into phases by shared infrastructure; phases are independent of each
other and can land as separate PRs.

## Inventory

| # | Location | Kind | Issue |
|---|----------|------|-------|
| 1 | `src/ocd/mrn/pattern_match/mod.rs:145` | `// TODO` | Invalid match-pattern regex panics instead of returning an error |
| 2 | `src/ocd/mrn/pattern_match/mod.rs:78` | `// TODO` | Out-of-range florb index in replace pattern is silently dropped |
| 3 | `src/ocd/mod.rs:368` | `// TODO` | `git mv` output ignored — failures are silently swallowed |
| 4 | `src/ocd/mrn/pattern_match/mod.rs:386` | `// TODO` | Test `rng_case5_parse` uses `#[should_panic]` instead of asserting the parse error |
| 5 | `src/ocd/mrn/pattern_match/mod.rs:408` | `// TODO` | Test `rng_case6_parse` — same as #4 |
| 6 | `src/ocd/tss/mod.rs:75` | `todo!()` | `ocd tss --source` panics: date-source selection unimplemented |
| 7 | `src/main.rs:27` | `todo!()` | `ocd id3` / `lphc` / `lphs` panic with an unhelpful backtrace |

## Phase 1 — Pattern-match error handling (items 1 and 2)

These two share a root cause: validation that should happen once, when the
program is parsed, instead happens (or silently doesn't) per-file during apply.
`Program::check()` (`src/ocd/mrn/program.rs:16`) is already the designated
validation hook but is a stub returning `Ok(())`. Fix at that altitude rather
than patching the apply loop.

**Item 1 — regex compile panic.** The match pattern is produced by
`process_match()` from user input, so a pattern that escapes to an invalid
regex must surface as a CLI error, not a panic.

- In `Program::check()`, compile the match pattern of every
  `Instruction::PatternMatch` with `Regex::new` and return the error on
  failure. `run()` in `src/ocd/mrn/mod.rs` already propagates `check()` errors.
- `extract_florb_matches` keeps a `Regex::new` call for now; replace the
  `panic!` arm with `unreachable!` referencing the check, or (better, optional)
  change `Instruction::PatternMatch` to store the compiled `Regex` instead of
  `match_pattern: String` so compilation happens exactly once. Note
  `Instruction` derives `PartialEq` and `Regex` doesn't implement it, so the
  stored-`Regex` variant requires a manual `PartialEq` impl comparing
  `Regex::as_str()` — do this only if the test fallout stays small.

**Item 2 — florb index validation.** A replace pattern referencing `{3}` when
the match pattern has two capture groups currently produces an empty insertion
with no warning. The TODO itself suggests the right behavior: reject up front.

- In the same `Program::check()` pass, count capture groups in the match
  pattern (`Regex::captures_len() - 1` on the compiled regex from item 1) and
  error if any `ReplacePatternComponent::Florb(n)` has `n == 0` or
  `n > group_count`, naming the offending index in the message.
- The `else` branch at `pattern_match/mod.rs:78` becomes unreachable for
  parsed programs; keep a defensive `eprintln!` warning (per the TODO) rather
  than silence, and delete the TODO comment.

**Tests:** add `Program::check()` cases — valid program passes; florb index 0,
florb index > group count, and an uncompilable pattern each return `Err` with
the expected message fragment.

## Phase 2 — `git mv` failure detection (item 3)

`fs_rename_file` (`src/ocd/mod.rs:360`) discards `Command::output()`, so with
`--git` a failed rename (file not tracked, target exists, not a repo) is
reported as success, and `Plan::execute()` continues blind.

- Check `output.status.success()`; on failure return an
  `io::Error::other(...)` containing the exit status and trimmed stderr. The
  signature already returns `io::Result<()>`, so callers need no changes.
- Replace the `.expect("Error invoking git.")` on spawn failure with `?` so a
  missing git binary is also an error, not a panic.
- Apply the same status check to the other unchecked `Command` invocation that
  feeds output into results: `sha256sum` in `pattern_match/mod.rs:88`
  (currently `.expect()` on spawn and silently skips on non-zero exit — also
  not portable to macOS, where the binary is `shasum -a 256`; portability can
  be a follow-up, but failure should at least warn).

**Tests:** unit-test `fs_rename_file` with `use_git = true` in a temp dir that
is not a git repo and assert `Err`; with `use_git = false` assert a plain
rename works.

## Phase 3 — Replace `#[should_panic]` placeholder tests (items 4 and 5)

`rng_case5_parse` (`{rng-10}`) and `rng_case6_parse` (`{rng-10,5}`) are
malformed random-number-generator patterns. The tests only assert "something
panics", which would keep passing for the wrong reason (e.g. an index bug).
The TODO says what to do: assert the actual error.

- Add a `try_parse` helper next to the existing `parse` helper
  (`pattern_match/mod.rs:220`) that returns the `Result` instead of unwrapping.
- Rewrite both tests to call `try_parse`, assert `is_err()`, and match the
  expected `lalrpop_util::ParseError` variant (likely `UnrecognizedToken`)
  including the offending token, then drop `#[should_panic]` and the TODOs.

## Phase 4 — Remove runtime `todo!()` panics (items 6 and 7)

**Item 6 — implement `tss --source`.** The pieces already exist: `destination()`
(`src/ocd/tss/mod.rs:196`) tries `filename_date → exif_date → metadata_date`
in fixed order, and `DateSource` (`src/ocd/date.rs`) names exactly those three
sources. The flag is currently a mis-typed `bool` ("Restricts sources for
inferring the image date").

- Change the arg to `source: Vec<DateSourceArg>` where `DateSourceArg` is a
  new `ValueEnum` (`filename`, `exif`, `filesystem`), defaulting to all three
  in that order, e.g. `--source filename --source exif`.
- Thread it into `destination()`: try only the selected sources, preserving
  the fixed precedence order. Remove the `todo!()` guard in `run()`.
- Map `DateSourceArg` → behavior near `DateSource` in `date.rs` so the two
  enums can't drift apart silently (a `From` impl or a match that the compiler
  exhaustiveness-checks).

**Item 7 — unimplemented subcommands.** `ocd id3`, `ocd lphc`, and `ocd lphs`
hit `todo!()` (`src/main.rs:27`), which panics with a backtrace. Implementing
ID3 fixing and the Elephant client/server is out of scope for this plan.

- Replace the `todo!()` with a message to stderr
  ("the '<name>' subcommand is not implemented yet") and
  `std::process::exit(1)`.
- Mark the three variants `#[clap(hide = true)]` so `ocd --help` stops
  advertising commands that don't work, or delete the variants outright if
  hiding them; keeping them visible-but-broken is the worst option. Deleting
  is cleaner but loses the declared intent — prefer hiding.

## Phase 5 — Correctness bugs

All verified by reading the code; each is a user-visible misbehavior.

| # | Location | Bug |
|---|----------|-----|
| 5.1 | `src/main.rs:16-28` | Errors print to stdout and the process exits 0 |
| 5.2 | `src/ocd/date.rs:12` | `{D}` florb regex typo `[0-9];{4}` |
| 5.3 | `src/ocd/date.rs:140` | "created today" guard never fires |
| 5.4 | `src/ocd/tss/mod.rs:203`, `src/ocd/mrn/pattern_match/mod.rs:137` | Unpadded date folder names |
| 5.5 | `src/ocd/mrn/mod.rs:134` | Verbosity banner prints even with `--silent` |
| 5.6 | `src/ocd/mrn/mod.rs:529-571` | Insert/delete panic on multi-byte filenames |
| 5.7 | `src/ocd/mrn/mod.rs:594-606` | Interactive reorder crashes on index 0 / bad input |
| 5.8 | `src/ocd/mod.rs:326` | `is_hidden` tautology |
| 5.9 | `src/ocd/tss/mod.rs:166` | `is_image` misses uppercase extensions |
| 5.10 | `src/ocd/mrn/pattern_match/mod.rs:102` | `{rng}` panics on empty range; end-exclusive vs docs |
| 5.11 | `src/ocd/mrn/mod.rs:89`, `README.md` | "Join snaje case" typo |

- **5.1 Exit code / stderr.** When a subcommand returns `Err`, `main()` prints
  via `println!` and falls through, exiting 0 — failures are invisible to
  shell scripts. Use `eprintln!` and `std::process::exit(1)`.
- **5.2 `{D}` florb regex typo.** `DATE_FLORB_REGEX_STR` contains `[0-9];{4}`
  (one digit, then four literal semicolons) instead of `[0-9]{4}`, so the
  case-A alternative of the `{D}` florb can never match a real date.
  Additionally `DATE_FLORB_REGEX` is compiled from
  `DEFAULT_DATEFINDER_REGEX_STR`, not from `DATE_FLORB_REGEX_STR` that
  `process_match()` interpolates — reconcile to one canonical florb regex and
  add tests exercising `{D}`.
- **5.3 `metadata_date` guard.** `creation_date != today` compares
  `DateTime<Local>` at nanosecond precision, so it is always true and the
  documented "skip files created today" behavior never happens. Compare
  `date_naive()` instead.
- **5.4 Unpadded dates.** `format!("{year}-{month}-{day}")` produces `2026-6-1`
  in both tss destination folders and `{D}` florb output. Use
  `{year:04}-{month:02}-{day:02}`.
- **5.5 Verbosity banner.** `if config.verbosity() >= Verbosity::Silent` is
  true for every level (Silent is the lowest variant). Print only at `Debug`.
- **5.6 UTF-8 indices.** `apply_insert`/`apply_delete` pass user-supplied
  indices to `insert_str`/`replace_range` as byte offsets — panics on
  multi-byte filenames (`café.txt`). Treat indices as character positions and
  map via `char_indices()` (the commented-out old `apply_delete` was
  char-based; restore that semantic, not the code).
- **5.7 Interactive reorder.** The bound check `> &fields.len()` admits 0, and
  `fields[0 - 1]` underflows; any unparseable input panics. Reject 0 and
  re-prompt in a loop instead of `panic!`.
- **5.8 `is_hidden`.** `(s != "." || s != "./")` is always true; simplify to
  `s.starts_with('.')`, handling `.`/`./` explicitly if that was the intent.
- **5.9 `is_image`.** `ext.ends_with("jpg")` is case-sensitive (misses `.JPG`)
  and substring-loose. Compare with `eq_ignore_ascii_case` against exact
  extensions.
- **5.10 `{rng}` range.** `Uniform::new(start, end)` panics when
  `start >= end` (validate in `Program::check()` — dovetails with Phase 1)
  and is end-exclusive, so `{rng10-20}` never produces 20 — make it inclusive
  or document the bound.
- **5.11 Typo.** `Join snaje case` → `Join snake case` in the clap help text
  and README.

## Phase 6 — Robustness hardening

- **Destination collision pre-flight** (`src/ocd/mod.rs:251`): nothing stops
  two sources renaming to one destination, or a destination that already
  exists — `fs::rename` silently overwrites (data loss). Add a validation
  pass to `Plan` before presenting: error on duplicate destinations and on
  existing target files.
- **Shell-escape `undo.sh`** (`src/ocd/mod.rs:266-298`): embedded quotes break
  the `mv` lines and the `rmdir` line is entirely unquoted. Quote and escape
  both; manual escaping is fine, no new crate needed.
- **Non-UTF-8 path panics**: `path_length` (`mod.rs:304`), `rename_file`
  (`mod.rs:354`), `fs_rename_file` (`mod.rs:362`) unwrap `to_str()`. Use
  `to_string_lossy()` for display and propagate errors for git-mv.
- **`entries()` unwraps** (`src/ocd/mrn/mod.rs:~280-309`): glob, metadata, and
  walkdir results are unwrapped — panics on unreadable entries or bad
  patterns. Propagate with `?` (the function already returns `Result`).
- **Sha slice panic** (`src/ocd/mrn/pattern_match/mod.rs:93`):
  `output.stdout[0..64]` panics on short output; use `.get(0..64)`
  (complements the Phase 2 exit-status check).
- **`regex_date` fragility** (`src/ocd/date.rs:34-48`): positional
  `capture.get(2/3/4/6/7/8).unwrap()` even though the regex defines named
  groups (`y1`, `m1`, …). Switch to `capture.name(..)` so regex edits cannot
  silently misparse.

## Phase 7 — Project hygiene

- **Cargo.toml**: pin the 13 wildcard (`"*"`) dependencies to the versions
  already resolved in Cargo.lock (wildcards also block crates.io publishing);
  remove unused deps `tracing`, `chrono-tz`, and `strum` (only `strum_macros`
  is used — verify the build after removal); delete the commented-out deps
  (`unicode-segmentation`, `indicatif`, `console`, `ratatui`).
- **CI** (`.github/workflows/rust.yml`): `actions/checkout@v2` → `@v4`;
  replace the unmaintained `actions-rs/*` actions with
  `dtolnay/rust-toolchain@stable` (with rustfmt/clippy components); add
  `Swatinem/rust-cache@v2`.
- **README.md**: remove the stale `--parser` option docs (~line 111); fix
  `Interative` → `Interactive`; fill the empty sections (Pattern Matching /
  Match Pattern / Replace Pattern / Examples) from the implementation —
  florbs `{A}/{N}/{X}/{D}`, replace components `{1}…`, `{sngN+S,P}`,
  `{rngA-B,P}`, `{sha}`.
- **build.rs**: panic with a clear message when LALRPOP fails (currently
  `eprintln!` then continues, deferring to a confusing `include!` error
  later); fall back to `"unknown"` instead of `unwrap()` for the git hash so
  builds work without git.
- **Makefile**: `mkdir -p ${HOME}/.local/bin` in `install`; add `test`/`lint`
  targets mirroring CI.
- **.gitignore**: add `undo.sh` (the tool's own artifact).

## Phase 8 — Refactors & tests

- **Deduplicate CLI args**: `MassRenameArgs` (`src/ocd/mrn/mod.rs:35`) and
  `TimeStampSortArgs` (`src/ocd/tss/mod.rs:23`) repeat 8 identical fields
  (verbosity, silent, dir, dry_run, undo, yes, git, recurse). Extract a
  `CommonArgs` struct used via `#[command(flatten)]`; the `Speaker` impl
  moves with it.
- **Delete dead code**: the commented-out `create_plan` versions 1–4
  (`src/ocd/tss/mod.rs:107-143`) and the old `apply_delete` implementation
  comment (`src/ocd/mrn/mod.rs:540-556`).
- **Test coverage**: `src/ocd/tss/` and `src/ocd/mod.rs` have zero tests. Add
  unit tests for `is_image`, `destination()` padding, `metadata_date`
  (today-guard), and `Plan` collision validation; add a `tests/` integration
  suite driving `ocd mrn --dry-run --yes` in a tempdir (dev-deps:
  `assert_cmd`, `predicates`, `tempfile`).

## Suggested order

Phases are independent; within the codebase the natural sequence is
3 (smallest, pure test changes) → 2 → 1 → 4 (item 6 is the only real feature
work), then 5 (bugs) → 6 (robustness) → 8 (refactors last, to avoid churn
under the bug fixes). Phase 7 (hygiene) touches no source logic and can land
at any point. Item 5.10 should land with or after Phase 1, since both touch
`Program::check()`. Each phase should leave `cargo test`,
`cargo fmt --all -- --check`, and `cargo clippy -- -D warnings` green, since
CI enforces all three.

## Non-goals

- Implementing `id3` / `lphc` / `lphs` functionality.
- Implementing the `--parser handwritten` option the README mentions — its
  docs are deleted instead (Phase 7).
