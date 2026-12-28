# Pending work plan

This plan reconciles the current source tree, `README.md`, the local backlog in
`TODO.md`, a focused Rust/CLI safety review, and every open issue downloaded from
[`igaray/ocd-cli`](https://github.com/igaray/ocd-cli/issues) on 2026-07-20:

```sh
gh issue list --repo igaray/ocd-cli --state open --limit 200 \
  --json number,title,body,labels,url
```

The repository had 19 open issues at the time of the snapshot. `README.md` has
no TODO section; the backlog is in `TODO.md`. Phase 5 addresses the MRN documentation gaps tracked by #50.

## Sources of pending work

### Open GitHub issues

| Issue | Title | Plan |
|---|---|---|
| [#19](https://github.com/igaray/ocd-cli/issues/19) | Improve insert error message | Phase 2, done in PR #60 |
| [#20](https://github.com/igaray/ocd-cli/issues/20) | Add failure tests to lexer | Phase 2, done in PR #60 |
| [#21](https://github.com/igaray/ocd-cli/issues/21) | Add failure tests to parser | Phase 2, done in PR #60 |
| [#25](https://github.com/igaray/ocd-cli/issues/25) | Add tests to tss | Phase 3, done in PR #61 |
| [#28](https://github.com/igaray/ocd-cli/issues/28) | Table output | Phase 6 |
| [#29](https://github.com/igaray/ocd-cli/issues/29) | Progress bar while renaming | Phase 6 |
| [#31](https://github.com/igaray/ocd-cli/issues/31) | Review output wrt verbosity levels | Phase 4, done in PR #62 |
| [#32](https://github.com/igaray/ocd-cli/issues/32) | Refactor case commands | Phase 7A, PR #64 |
| [#33](https://github.com/igaray/ocd-cli/issues/33) | Fix multiple periods in filename | Phase 2, done in PR #60 |
| [#36](https://github.com/igaray/ocd-cli/issues/36) | Use tracing | Phase 7C |
| [#37](https://github.com/igaray/ocd-cli/issues/37) | Improve ea | Phase 2, done in PR #60 |
| [#38](https://github.com/igaray/ocd-cli/issues/38) | Refactor replace | Phase 7A, PR #64 |
| [#43](https://github.com/igaray/ocd-cli/issues/43) | Setup CI coverage | Phase 5, done in PR #63 |
| [#47](https://github.com/igaray/ocd-cli/issues/47) | Share DateSort and expose MRN tss; keep both commands | Done (7C) |
| [#48](https://github.com/igaray/ocd-cli/issues/48) | Add ratatui | Phase 6 |
| [#49](https://github.com/igaray/ocd-cli/issues/49) | Make parsing tests parser agnostic | Phase 5, done in PR #63 |
| [#50](https://github.com/igaray/ocd-cli/issues/50) | Extensively document MRN and add examples | Phase 5, done in PR #63 |
| [#51](https://github.com/igaray/ocd-cli/issues/51) | ID3 Fixer | Phase 8 |
| [#52](https://github.com/igaray/ocd-cli/issues/52) | Elephant | Phase 8 |

Issue #38 conflicts with its historical checkbox state. Closed issues are not work items.

## Phase 1 — Prevent data loss and surface failures

Do these before adding features.

- **Destination collision preflight:** done, in `preflight.rs`, called from
  `execution::carry_out` before presentation and also for `--dry-run`. A plan
  is refused when two sources share a final destination, a destination exists
  on disk as another file, a destination is another source of the plan (chains
  and swaps), or a source is inside another source. Remaining: paths are
  compared as written, so two different destinations that a case-insensitive
  filesystem treats as one name are not detected; and chained renames are
  refused, not reordered or staged.
- **MRN destination confinement:** done, in `mrn::name`. The name a program
  gives a file must stay a plain file name in the same directory: an empty
  stem, `.`, `..`, a path separator or an absolute path is an error. Only the
  final name is checked; a name may be invalid between two instructions.
- **Git-aware shared execution:** done. `files::move_path` is the one executor
  for renames and moves; with `--git` it runs `git mv`, and a `git mv` that
  cannot start or exits non-zero is an error carrying its status and stderr.
  `tss --git` now reaches the plan. Tested in temporary Git repositories.
- **Execution-aware undo journal:** done, in `journal.rs`. `Plan::execute`
  records each completed move and each directory it created; `undo.sh` is
  written after execution from that record, in reverse order, also after a
  partial failure. Nothing is written for `--dry-run`, a declined
  confirmation or an empty run. Only directories created by the run are
  removed. Paths are single-quoted for the shell, the script is written
  through a temporary file, and an existing `undo.sh` is refused before
  anything changes. This provides recovery from returned errors, not
  crash-safe journaling. Remaining: there is no option to overwrite an
  existing script, and a path that is not valid UTF-8 makes `--undo` refuse
  the run.
- **SHA failures:** done. Phase 7B replaced the external command with
  streaming SHA-256. Open and read errors abort planning.
- **Path failures:** done. Plan presentation, glob traversal, rename execution
  and non-UTF-8 paths return errors instead of panicking; lossy conversion is
  used only for display.

**Checks:** focused plan/rename tests, then `cargo test`, format, and Clippy.

## Phase 2 — MRN parser and filename correctness

This phase covers issues #19, #20, #21, #33, and #37 plus the parser-related
source TODOs.

### Validate once during parsing

A rule string is validated while it is parsed: the grammar action for `p`
parses both patterns. There is no separate `Program::check()` pass.

- Match patterns: done, in `pattern_match/match_pattern.rs`. A pattern is
  parsed into literal text and florbs and compiled once, while the rules are
  parsed; an error quotes the pattern and gives the reason and position. All
  literal text is escaped. Each florb is one capture group, a pattern may have
  several `{D}`, and only `{D}` captures are rewritten as dates. `{A}` and
  `{N}` need at least one character, `{X}` may be empty, florb names ignore
  case, and `{{` / `}}` are literal braces (`pattern_match/braces.rs`).
  Remaining: `{A}` and `{N}` are ASCII only, so `{A}` does not match `é`.
- Replace patterns: done, in `pattern_match/replace_pattern.rs`, a small
  parser on `braces.rs` that replaces the Logos lexer and LALRPOP grammar of
  the replace side. All text outside braces is literal as written, so leading
  zeros (`S01E0{1}`), punctuation and long digit runs are kept. An empty
  pattern, an unknown group and a malformed generator are errors that name
  the group, its position and the accepted forms. Generator names ignore
  case; `{{` / `}}` are literal braces.
- Replace pattern numbers: done, in `replace_pattern::parse`, which is given
  the florb count of the match pattern. `{0}` and a florb number above the
  count are errors, as are a random range whose start is above its end and a
  padding above 255. The end of a random range is included.
- Unmatched patterns: done. A pattern that does not match a filename leaves
  it unchanged, and later instructions still apply.
- **Sequence gaps:** resolved in Phase 7B. Only matches consume a number,
  including identity replacements, with one counter per pattern instruction.

### Lexer/parser diagnostics and failure tests

Done, in `mrn/diagnostics.rs`. An invalid rule string is reported like a
compiler diagnostic, drawn with `ariadne`: a message, the rules with the wrong
text underlined and labelled, and a hint where one is known. Colors are used
when standard error is a terminal and `NO_COLOR` is not set.

- **#19:** `i text 0` is "expected a number or `end`, found `text`", and
  `i 0 text` is "expected text in single quotes". A word that is no
  instruction is a token (`Token::Unknown`), so it reaches the parser, which
  knows what it expected.
- **#20:** the lexer gives its errors a span; tests in `lalrpop/tests.rs`.
- **#21:** table tests in `mrn/diagnostics/tests.rs` for wrong argument order,
  missing arguments, trailing junk, malformed comma lists, unclosed quotes,
  numbers that do not fit, delete ranges and both patterns. Each asserts the
  message, the text the report points at, the label and the hint.

Remaining:

- Only the first problem in a rule string is reported.
- Text in single quotes cannot contain a single quote: there is no escape.
- `s l,` and an empty rule string are accepted on purpose; the grammar is
  unchanged.

### Filename transformations

- **#33, multiple periods:** done. The interpreter works on a `Name` (stem
  and extension as text, in `mrn/name.rs`) and builds the path once, after the
  whole program. The extension is split off once, before the first
  instruction. Consequence: a file name that is not valid UTF-8 is an error
  for `mrn`, also when only the extension is invalid.
- Insert and delete positions: done. Positions count characters, not bytes.
  A position past the end of a name is the end of that name, so insert
  appends and delete removes nothing there. `d <from> <to>` with `from` after
  `to` is an error while the rules are parsed. Remaining: a character is a
  Unicode scalar value, so a letter stored as a base letter and a combining
  mark (as macOS often stores accented names) counts as two.
- **#37:** done. `ea` is renamed to `em` ("extension modify"), since it
  replaces an extension as well as adding one. `ea` is no longer an
  instruction, and gets no special message. The quotes stay: a bare word after `em` is read by the general lexer, so `mp3`
  would be the word `mp` and the number `3`, and `cs` or `end` would be an
  instruction or a keyword. Making bare extensions work needs a second lexer
  mode, which was decided against.
- `Join snaje case` is fixed to `Join snake case` in the help text and README.

Interactive reorder (`o`) is not part of this phase. It moved to Phase 6, to
be designed together with the Ratatui mode.

**Local `TODO.md` items covered:** florb/index range checks. Robust
interactive reorder, immediate invalid-index retry and reorder padding are in
Phase 6.

## Phase 3 — TSS completion and tests

Implemented in [PR #61](https://github.com/igaray/ocd-cli/pull/61), covering #25 and both TSS options in `TODO.md`.

### Baseline before Phase 3

- Shared date parsing uses named captures. Phase 2 fixed numeric and repeated
  MRN `{D}` captures. Dates are displayed as `YYYY-MM-DD`.
- TSS tries the path, EXIF, then filesystem. It ignores filesystem creation
  dates from today (machine-local calendar day).
- EXIF parsing already guards against empty ASCII vectors and invalid UTF-8.
- TSS builds a plan and uses shared preflight, dry run, Git and undo handling.

### Completed work, in review order

1. **Validate calendar dates (done in PR #61).** Replaced the unchecked `Date` struct with
   `chrono::NaiveDate`. Use the first date candidate, not the first valid
   date. If it is impossible, report the date and path as an error. Do not
   try a later date, a parent or another source. Test valid and invalid leap
   days and an invalid date followed by a valid one.
2. **Consolidate date recognition (done in PR #61).** One builder generates
   named captures for TSS and a capture-free fragment for MRN `{D}`. Numeric
   separators are optional non-digits. Chrono validates month and day;
   impossible dates in matched florbs abort planning.
3. **Search the absolute path (done in PR #61).** The `path` source never
   joins dates across components. Search the filename first, then each
   parent directory from nearest to farthest, only advancing when there is
   no candidate. For `2020-01-01/2021-02-02/2022-03-03.jpg`, use 2022-03-03;
   for `2020-01-01/2021-02-02/photo.jpg`, use 2021-02-02.
4. **Isolate EXIF value parsing (done in PR #61).** `parse_exif_date` tries
   the standard EXIF format before the permissive `dateparser` fallback.
   It accepts trailing NULs. Empty, undecodable or invalid values
   mean no EXIF date; try the next configured source.
5. **Implement `--source` (done in PR #61).** Accept repeated and comma-separated values.
   Default to `path,exif,filesystem`. Explicit values replace the
   defaults; try only those sources in argument order, ignoring duplicates
   after their first occurrence. Keep the local today exclusion even for
   explicit `--source filesystem`. Skip files without a usable date.
6. **Match extensions exactly (done in PR #61).** Ignore ASCII case. Accept `photo.JPG`
   but not `photo.notjpg` or `photo.jpg.bak`.
7. **Implement `--extensions` (done in PR #61).** Accept repeated and comma-separated values,
   with or without a leading dot. Match as in step 6. Explicit values
   replace the defaults (`jpg,jpeg,tif,tiff,webp,png`).
8. **Skip hidden descendants (done in PR #61).** Use WalkDir's
   `filter_entry` to skip hidden files and prune hidden directories. Honor
   an explicitly selected hidden root. Test both recursive and shallow walks.
9. **Complete #25 integration coverage (done in PR #61).** CLI tests cover
   ordered and restricted sources, invalid EXIF fallback, dated ancestors,
   extension filters, hidden descendants, recursion, missing dates and padded
   destinations. Recursive reruns skip files already in their date directory,
   even when sorting other images into it. Dry runs and real runs still
   refuse overwrites. Git and undo tests cover shared execution.

Do not collapse TSS into MRN here; that is the separate #47 architecture
choice in Phase 7.

## Phase 4 — Output and verbosity

Implemented in [PR #62](https://github.com/igaray/ocd-cli/pull/62) for #31 (MRN and TSS). Earlier phases already made lexer, Git and
SHA failures propagate to stderr and gated pattern details behind Debug.

1. Share a concrete `Output` and derive presentation from verbosity.
2. Move pure text rendering to `output/plan.rs`; borrow structured plan data.
3. Remove the MRN banner. Silent wins over any number of `-v` flags.
4. Centralize lazy MRN debug diagnostics in `output/mrn.rs` on stderr.
5. Use imperative verbs and a Plan heading. Low shows short actions; Medium
   (-v) adds counts and undo announcements; High (-vv) and Debug (-vvv or
   more) show detailed actions instead of short ones, retaining summaries.
   Empty plans skip confirmation and execution; report them at Medium and up.
6. Show readable TSS date sources and trace only attempted lookups at Debug.
7. Test both streams, including failures and warnings even under --silent.
8. Update help and documentation and audit output sites.

Plans and summaries go to stdout. Keep interaction separate in `prompt.rs`;
silence never implies consent. No logging framework (#36), TUI (#48),
new dependencies or changes to date inference.

## Phase 5 — Documentation, test organization, and CI coverage

Implemented in [PR #63](https://github.com/igaray/ocd-cli/pull/63) for #50, #49 and #43.

Local baseline (macOS arm64, Rust 1.100.1, cargo-llvm-cov 0.9.2):
before targeted tests, 95.09% lines, 93.50% functions, 92.96% regions.
After testing MRN word transformations, bookmark path aliases and local HTTP
responses, 96.17% lines, 94.39% functions, 93.70% regions. Generated
`mrn_parser.rs` excluded; inline tests included. These are not branch
coverage figures. Review uncovered behavior in the artifact before setting
a threshold; first collect comparable Linux runs across several changes.

Completed work:

1. Fix stale CLI help and refresh README excerpts. GLOB is positional;
   lowercase florbs and position-first inserts are already supported.
2. Describe MRN rules, ordering and filename constraints.
3. Document matching, references, generators, errors and limitations.
4. Exercise README examples against the binary in temporary trees.
5. Keep language behavior tests independent of any parser framework. Use
   `parse_program` and domain instructions/diagnostics, not generated types.
   Only lexer tests depend on the backend. No speculative parser trait.
6. Modernize CI. Keep the pinned toolchain, Nextest and named checks.
   Borrow scoped permissions, pinned actions and HTML artifacts from
   Txakurra Hero and workspace validation with Rust caching from Fondue.
7. Measure local workspace coverage, separating generated parser code.
8. Publish a CI summary and downloadable report.
9. Add regression tests for significant uncovered paths.
10. Record the baseline, exclusions and threshold policy. Do not gate on
    a percentage until coverage is stable.

### Repository validation boundary

The former standalone `bmcleaner/` package has been folded into the root binary
as `ocd pkb bmcleaner`. Root Cargo commands now compile and validate it. The
tracked standalone package, generated output, and logs were removed.

## Phase 6 — Optional UI features

These are valid open requests but are not prerequisites for correctness.
Implement independently and only with an accepted UX scope.

- **#28 Table output:** first try improving the existing formatted plan output;
  add a dependency only if variable-width/terminal behavior requires it.
- **#29 Progress bar:** add only for execution, where work can be slow; avoid a
  bar for dry-run planning unless measurements justify it.
- **#48 Ratatui mode:** first editor and live preview under manual testing (see `docs/mrn-tui-v1.md`). Future work includes
  per-instruction preview. Keep the rename engine UI-agnostic.
- **F5 Edit filename:** stage per-source corrections before the shared program.
  Keep one original-to-final move and journal entry per changed source. The
  single-file editor can later host interactive reorder; `o` remains batch-only.
- Local reorder ideas: optional `current / total`, index ranges, and prettier
  field-index rendering (the `TODO.md` suggestion mentions Ariadne, which is a
  dependency since Phase 2). These can land without Ratatui if they remain
  small.

### Interactive reorder (`o`)

Moved here from Phase 2: decide it together with #48, since a TUI may replace
the prompt altogether.

For each file, `o` splits the name at spaces, prints the fields with a number
under each, and asks for the new order:

```
    field1 field2 field3
    1      2      3
>: 3 2 1
```

Known problems, in `apply_interactive_reorder` and `reorder_fields`
(`mrn/transform.rs`):

- Any bad answer aborts the whole run: a typo, a number out of range, `0`, an
  empty line or a double space returns an error, and the answers already given
  for earlier files are lost.
- The number row goes out of line. Each number is padded to the width of its
  field in bytes, so a one-letter field under a two-digit number, or a
  non-ASCII field, shifts everything after it.
- It cannot be tested: the prompt is called directly, so only the pure
  `reorder_fields` has tests.

Proposed fix, if the prompt is kept:

1. Retry on bad input: ask again for the same file and say why the answer was
   refused. Only a failure to read at all (no terminal, end of input) stays
   an error.
2. Split the answer on any whitespace, so leading, trailing and double spaces
   are accepted.
3. Print both rows from the same column widths: each column as wide as the
   longer of the field and its number, counted in characters.
4. Pass "ask a question" and "print a line" to the reorder function as
   parameters, so tests can give scripted answers. This is the prompt part of
   the hasher/RNG/prompt injection that is still open for `mrn`.

Open decisions:

- **Empty answer:** ask again, or take it as "keep this name"? The second
  gives a way to skip a file without typing every number.
- **Splitting the name:** at single spaces, as now, where `a  b` has an empty
  middle field with its own number; or at runs of whitespace, where a
  reordered name always comes back joined with single spaces.

Unchanged in either case: choosing a subset drops the other fields, and
repeating a number repeats the field.

## Phase 7 — Decisions and structural work

[PR #64](https://github.com/igaray/ocd-cli/pull/64) implements Phase 7A (#38 and #32).

### #32 — Refactor case commands

The grammar uses `s [case [separator]]`. Bare `s` preserves sanitization.
Case alone (l lower, u upper, i invert, t title, s sentence, c camel) preserves
separators. An explicit separator enables word splitting and rejoining:
n (no separator), s (space), p (period), u (underscore), d (dash).
Support all 30 pairs. Split on whitespace, underscores, periods, dashes,
case boundaries (including acronym runs) and independent digit runs.
Preserve other punctuation, leading hidden-file dots and extensions.
Legacy shortcuts are removed. Style::Sanitize, Characters and Words distinguish
bare s, an omitted separator and an explicit join (None for n).

### #38 — Refactor replace

Phase 7A starts with a single `r <from> <to>` production. Either operand
can be single-quoted literal text or a separator: d (dash), p (period),
s (space), u (underscore). Compact forms such as `rdp` become `r d p`;
there are no aliases. Equal operands are valid no-ops.

### #36 — Use tracing

`tracing` is already a dependency but unused. Decide between:

- use it for structured diagnostics and for a future TUI subscriber; or
- remove it and close #36 until a concrete structured-logging consumer exists.

Do not keep an unused dependency indefinitely.

### Phase 7B — Interpreter and testability (done)

Evaluate immutable programs instruction-first on sorted working files, then
build a concrete plan once. Inject hashing, randomness and reorder input.
Stream SHA-256 in process and cache successful results by original source
only for the current evaluation. Count matches per pattern, including identity
replacements. Reject reorder with MRN --noui before file discovery. Defer
the interaction redesign to the TUI.

### Phase 7B.1 — Collection ordering (done)

Share sibling ordering before planning. Traverse each subtree parent first,
including under reverse order. Default to directories first, extension then
natural name. Creation sorting reuses TSS date inference for images. Preserve
insertion order through presentation and execution; undo reverses journal order.
The future UI must reevaluate from original paths when settings change.

### Phase 7C — #47: one implementation, two frontends

Keep both commands. Each sub-phase gets its own PR and review.

1. **7C.1 — Final destinations (done).** Store an ordered map of original paths to
   complete final paths and optional date provenance. Derive rename, move or
   both. Omit identities. Check directory conflicts before preview, execute one
   move per change and journal only completed effects.
2. **7C.2 — Selection (done).** Share traversal, extensions and depth controls.
   Preserve glob precedence and command-specific hidden and image policies.
   Default depth one; --recurse is unlimited, --max-depth is positive and
   exclusive with --recurse and positional globs. Apply extension filters
   to original file names before ordering and date lookup.
3. **7C.3 — Interpreter (done).** Track working directories. Standalone TSS builds
   `Instruction::DateSort` directly. Use working text for path dates, original
   sources for physical metadata, and the selected root for date folders.
   Cache successful and unavailable physical dates per run across ordering
   and evaluation. Preserve non-UTF-8 basenames for date-only operations
   and keep TSS diagnostics independent of MRN instruction tracing.
4. **7C.4 — Language (done).** Expose only `tss [source [source [source]]]` with
   distinct positional p/e/f operands in priority order (default p e f).
   Restrict to files. Missing dates skip this instruction, not the file.
   Repeated instructions assign from the same root without reordering or
   resetting sequence counters. No directory instruction family.

### Maintenance items without open issues

- Decide whether replacing the custom git-version build logic with `shadow-rs`
  is worth a dependency. The minimal alternative is to make `build.rs` handle
  missing git/non-repository builds with `unknown` and fail clearly on LALRPOP
  errors.
- Pin wildcard dependencies to the versions in `Cargo.lock`; preserve the lock
  file and remove only dependencies proven unused after the #36 decision.
- Add optional test/lint Make targets, and `undo.sh` to `.gitignore`.
- Deduplicate MRN/TSS Clap fields only after #47 is decided; otherwise this
  refactor creates avoidable churn.
- Delete obsolete commented-out implementations when touching their functions.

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
3. Phase 3: finish and test TSS (implemented in PR #61).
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

The bookmark cleaner is part of the root crate and requires no separate
validation command.
