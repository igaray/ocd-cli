# MRN history and transformation corpus — Phase 6D

## Decisions after review

The original proposal is reproduced in full below, including illustrative
SQL and future ideas. **These decisions supersede it**:

- Collect accepted MRN TUI and batch runs in local SQLite with explicit
  consent. Include real executions, approved dry runs, exclusions, corrections,
  effective settings, ordered instructions, generator/date observations and
  intended versus completed changes. No logging of keystrokes or previews.
- The only interactive history feature is shell-like Up/Down recall of
  program text. Preserve the draft, never restore scope or execution flags,
  and never auto-apply. Alt-Up/Down navigate files; F2 keeps file arrows.
- No analysis, query commands, history panel, search, export, saved presets,
  or automatic program suggestions in this release. No standalone TSS changes.
- Keep recovery independent of history. No network, telemetry service,
  filesystem rollback or recording of file contents.

## Implementation notes

[Invocation, locations and privacy](../README.md#local-program-history) ·
[Schema v1](../crates/ocd/src/ocd/mrn/history/schema.sql)

- Both entry points record at approval, not at evaluation. A batch dry
  run counts as an explicit request. TUI Enter requires a nonempty plan;
  correction-only runs can have an empty program. Recall loads nonempty
  single-line programs without control characters at startup, in run order,
  including repeated programs. It does not import or execute historical
  settings. With history off, plain arrows retain file navigation.
- The first transaction stores intent and sparse evidence. A second marks
  the completed prefix, failure or skipped remainder and undo result.
  Interruptions can leave incomplete runs and unknown results. SQLite
  cannot commit together with the filesystem. Recheck safety after writes
  to history. Neither replay nor regenerated effects drive execution.
- File and instruction positions are one-based; generator ranks are
  zero-based. Excluded rows keep inactive edits, not generated changes.
  Reorder indexes describe the last accepted token order against its
  working dictionary, not a full edit transcript. Direct editing can
  replace that dictionary. Do not assume all corrections are replayable.
- Store UTF-8 paths only. Unrepresentable records, unknown schema versions,
  lock timeouts and unavailable storage warn without blocking normal use.
  Database files must be private regular files (0600, one link on Unix).
  Reserve database and sidecar names and their ancestors during discovery.
  Use separate databases for synthetic and personal data.

## Pending and future work

- Evaluate the corpus before deciding on any statistics or query interface.
  Distinguish runs from examples, dry runs from real use, synthetic fixtures
  from personal data, and manual intent from interpreter output.
- Historical replay across language versions, full intermediate traces,
  dataset export, configurable retention, pruning, and storage benchmarks.
- Investigate structural feature extraction, ranking, programming by example,
  inference and verification, then possibly prediction. Never execute an
  inferred program without review.
- Broader history UI, restoring settings, copy command, presets, text undo,
  standalone TSS capture and contextual help remain deferred. See also
  [TUI pending work](mrn-tui.md#pending-work).

## Original proposal (verbatim)

I think SQLite is absolutely the right choice here. In fact, what you're describing is considerably more interesting than conventional program history.

You're proposing collecting a **corpus of filename transformations** from actual usage, with the eventual goal of synthesizing MRN programs from input/output examples.

That changes what I would recommend storing and how I would design the feature.

I would also separate the collection of this information from the interface used to browse it. We can start gathering useful data immediately without having to design a history panel yet.

# Phase 6D — Program history and transformation corpus

## 1. The long-term objective

There are several increasingly sophisticated capabilities that this information could enable.

### Level 1 — Program history

Find previously executed programs and reuse them.

```text
2026-12-28  s l u
2026-12-28  s t s,em 'mp3'
2026-12-27  p '{N} - {X}' '{2} - {1}'
2026-12-26  tss p,d 0 9,s l u
```

### Level 2 — Usage analysis

Answer questions such as:

- Which instructions do I use most frequently?
- Which instructions tend to follow one another?
- Which combinations of case and separator are most common?
- Which match patterns do I repeatedly write?
- Which instructions are rarely or never used?
- Which programs are associated with particular extensions?
- How often do I have to make manual corrections?
- How often do I exclude files?
- How often is a particular transformation a no-op?

This could inform future language design as well.

### Level 3 — Program recommendation

Given a collection of filenames:

```text
01 - HELLO WORLD.MP3
02 - ANOTHER SONG.MP3
03 - MY FAVORITE SONG.MP3
```

OCD might recognize that historically, when presented with similar filenames, you tend to apply:

```text
s t s,em 'mp3'
```

And suggest that program, with its corresponding preview.

### Level 4 — Programming by example

Given one or more examples of the desired transformation:

```text
01 - HELLO WORLD.MP3
          ↓
01_hello_world.mp3
```

OCD could infer a candidate program:

```text
s l u,em 'mp3'
```

Or:

```text
Cowboy Bebop - 03 - Honky Tonk Women.mkv
                    ↓
03 - Honky Tonk Women.mkv
```

Infer:

```text
p 'Cowboy Bebop - {N} - {X}' '{1} - {2}'
```

The important part is that the inferred program is expressed in the **existing MRN language**, so it remains understandable, editable, previewable and subject to the same safety checks as a handwritten program.

### Level 5 — Predictive renaming

Eventually, given a directory of files, OCD could predict:

1. The naming convention you probably want.
2. A candidate destination for each file.
3. One or more programs that produce those destinations.
4. A confidence or ranking for each candidate.

This is the most ambitious level, and it is worth distinguishing it from programming by example:

- **Prediction:** What do I probably want this filename to become?
- **Synthesis:** What program would produce that filename?

They are related but distinct problems.

The corpus should support both.

---

## 2. Why SQLite

Compared with a plain text log:

| Capability | Text log | SQLite |
|---|:---:|:---:|
| Append execution history | ✓ | ✓ |
| Human-readable without tools | ✓ | |
| Query frequent programs | | ✓ |
| Query instruction sequences | | ✓ |
| Associate programs with thousands of files | | ✓ |
| Store configuration values | ✓ | ✓ |
| Efficient filtering and aggregation | | ✓ |
| Referential integrity | | ✓ |
| Atomic multi-record writes | | ✓ |
| Schema migrations | | ✓ |
| Multiple concurrent OCD processes | Limited | ✓ |
| Export to analytical tools | ✓ | ✓ |
| Selective deletion | | ✓ |
| Single local database file | ✓ | ✓ |

SQLite gives us practically everything we need without introducing a database service or external runtime infrastructure.

I would use `rusqlite`, probably with its bundled SQLite feature, and handwritten SQL.

No ORM, database server, background service or general-purpose persistence framework.

## 3. What constitutes a history entry?

This is the first important design decision.

Consider the following interactive session:

```text
s
s l
s l u
s l u,
s l u,e
s l u,em
s l u,em 'mp3'
```

The user then edits three individual filenames, excludes two files and executes the program.

We could record:

- Every keystroke.
- Every successfully parsed program.
- Every successfully evaluated program.
- Every program that remains unchanged for some time.
- Only the explicitly accepted program.

**I strongly recommend starting with explicitly accepted programs.**

Every intermediate keystroke is noisy, and a syntactically valid program is not necessarily a program the user wanted.

The moment the user presses Enter to approve a reviewed plan is a much stronger indication of intent.

I would distinguish the following outcomes:

| Event | Record? | Reason |
|---|---|---|
| Typing a program | No | Incomplete intent |
| Syntax error | No | Not a transformation example |
| Valid preview | No | May be exploratory |
| Opening Diagnostics | No | Inspection only |
| Exiting without applying | No | No explicit acceptance |
| Confirmed dry run | Yes | Explicitly requested, weaker signal |
| Successful execution | Yes | Strongest signal |
| Partial execution | Yes | Preserve intended and actual outcomes |
| Failed execution after approval | Yes | Preserve intent, distinguish failure |
| Successful batch execution | Yes | Real usage |
| Batch dry run | Yes | Explicit program evaluation |
| Declined batch confirmation | No | Rejected intent |

I would **not limit recording to the TUI**.

Batch mode is equally valuable, especially for identifying programs that become part of repeated workflows.

The history mechanism should live in shared MRN execution infrastructure, not inside Ratatui.

## 4. What information should we capture?

I would organize the information into five categories.

### A. Execution context

- Timestamp.
- Program as entered.
- OCD version.
- MRN language version.
- Invocation mode: TUI or batch.
- Dry run or real execution.
- Working root.
- Selection mode.
- Filter/glob.
- Extensions.
- Recursion and maximum depth.
- Sorting and ordering options.
- Git execution.
- Undo script generation.
- Output verbosity.
- Number of selected files.
- Number of excluded files.
- Number of changed files.
- Number of successfully executed changes.
- Execution outcome.

Not all of these will be useful for synthesis, but they are inexpensive to retain and useful for reproducing a historical run.

### B. Program structure

In addition to the complete source string, store each instruction individually and in order.

For example:

```text
s l,r ' - ' u,em 'mp3'
```

Becomes:

| Position | Instruction | Kind |
|---:|---|---|
| 1 | `s l` | `s` |
| 2 | `r ' - ' u` | `r` |
| 3 | `em 'mp3'` | `em` |

This makes instruction-level analysis straightforward without having to parse every historical program repeatedly.

We already have the necessary instruction spans thanks to the Diagnostics trace work.

### C. Original, edited and final filenames

This is probably the most valuable information for your long-term objective.

For every source in the accepted collection, capture:

- Original relative path.
- Original basename.
- Original extension.
- File or directory.
- Collection position.
- Exclusion status.
- Manually edited basename, if any.
- Intended final relative path.
- Whether the final destination was actually applied.
- Date source, when applicable.

For example:

| Original | Edited | Final |
|---|---|---|
| `HELLO WORLD.MP3` | — | `hello_world.mp3` |
| `MY FAVORIT SONG.MP3` | `MY FAVORITE SONG.MP3` | `my_favorite_song.mp3` |
| `track3.mp3` | — | `track_3.mp3` |
| `cover.jpg` | — | `cover.jpg` |

I would capture **unchanged files as well**.

They are important for understanding the conditions under which a transformation should be applied.

An excluded file is also different from an unchanged file. One represents an explicit user decision, while the other represents the result of evaluating the program.

### D. Manual interventions

Manual edits are particularly interesting because they identify places where the program alone was insufficient.

Consider:

```text
Original      Beatls - Yesterday.mp3
Edited        Beatles - Yesterday.mp3
Program       s t s
Final         Beatles Yesterday.mp3
```

There are actually three useful transformation examples here:

```text
Original → Edited
```

A human correction.

```text
Edited → Final
```

A deterministic program transformation.

```text
Original → Final
```

The user's overall desired outcome.

If we stored only the original and final filenames, we might incorrectly conclude that `s t s` corrected `Beatls` to `Beatles`.

Keeping the edited state prevents that mistaken attribution.

I would also consider recording **how** the manual correction was made:

| Method | Meaning |
|---|---|
| `text` | Direct filename editing |
| `reorder` | Interactive token reordering |
| `mixed` | Both methods |

For reorder operations, a future enhancement could retain the token permutation itself.

For example:

```text
Original     Beatles - 01 - Yesterday.mp3
Tokens       [Beatles] [ ] [-] [ ] [01] [ ] [-] [ ] [Yesterday]
Order        5 6 7 8 1 2 3 4 9
Edited       01 - Beatles - Yesterday.mp3
```

This could eventually help identify common reorder patterns that deserve first-class language support.

I would not record every individual editing keystroke.

### E. Intermediate transformations

This is the part I would give some additional thought to.

When we designed Diagnostics, we deliberately avoided retaining every intermediate state for every file during normal evaluation.

I still agree with that decision.

However, for a historical transformation corpus, the intermediate states are potentially very useful.

Consider:

```text
Program: tss p,d 0 9,r ' - ' s,s l u,em 'jpg'
```

```text
Original       20240229 Summer Trip - 007.JPG

tss p          2024-02-29/20240229 Summer Trip - 007.JPG
d 0 9          2024-02-29/Summer Trip - 007.JPG
r ' - ' s      2024-02-29/Summer Trip 007.JPG
s l u          2024-02-29/summer_trip_007.JPG
em 'jpg'       2024-02-29/summer_trip_007.jpg
```

Storing this information gives us not just one example of a five-instruction transformation, but five examples of individual instruction transformations.

We could use the existing trace replay infrastructure to obtain these states **only when a program is accepted**, avoiding any change to normal preview responsiveness.

There are three alternatives.

| Approach | Storage | Future analytical value |
|---|---|---|
| Store original, edited and final states only | Low | Good |
| Store those states plus resolved generator and date inputs | Moderate | Very good |
| Store every intermediate transformation | High | Excellent |

I would recommend the **second alternative initially**, with an optional full-trace collection mode if we later determine it is worthwhile.

We can reconstruct intermediate states using the recorded inputs and the corresponding interpreter semantics. We just need to account for language changes over time.

---

# 5. Proposed database schema

I would start with five tables.

```text
                         runs
                           │
              ┌────────────┼────────────┐
              │            │            │
              ▼            ▼            ▼
         run_options   instructions    files
                           │            │
                           └─────┬──────┘
                                 ▼
                           observations
```

## `runs`

One row per accepted program execution.

```sql
CREATE TABLE runs (
    id                  INTEGER PRIMARY KEY,
    started_at          TEXT NOT NULL,
    finished_at         TEXT,

    ocd_version         TEXT NOT NULL,
    language_version    INTEGER NOT NULL,

    invocation          TEXT NOT NULL,
    program             TEXT NOT NULL,

    dry_run             INTEGER NOT NULL,
    outcome             TEXT NOT NULL,

    selected_count      INTEGER NOT NULL,
    excluded_count      INTEGER NOT NULL,
    changed_count       INTEGER NOT NULL,
    completed_count     INTEGER NOT NULL
);
```

Example:

| id | program | invocation | selected | changed | outcome |
|---:|---|---|---:|---:|---|
| 1 | `s l u` | tui | 6517 | 6385 | success |
| 2 | `s t s,em 'mp3'` | tui | 24 | 24 | success |
| 3 | `tss p` | batch | 145 | 112 | dry_run |

## `run_options`

One row per execution containing its effective configuration.

```sql
CREATE TABLE run_options (
    run_id              INTEGER PRIMARY KEY
                        REFERENCES runs(id) ON DELETE CASCADE,

    root                TEXT,
    mode                TEXT NOT NULL,
    glob                TEXT,
    extensions          TEXT,
    recursive           INTEGER NOT NULL,
    max_depth           INTEGER,

    sort                TEXT NOT NULL,
    reverse             INTEGER NOT NULL,
    mix_dirs            INTEGER NOT NULL,
    lexical             INTEGER NOT NULL,
    case_sensitive      INTEGER NOT NULL,

    use_git             INTEGER NOT NULL,
    undo                INTEGER NOT NULL,
    verbosity           TEXT NOT NULL
);
```

I would store extensions as a JSON array in the `extensions` column rather than a comma-separated string.

I would record **effective configuration**, including defaults, rather than only explicitly supplied command-line arguments.

That way, a future change to the default sorting order or selection behavior wouldn't silently change the interpretation of a historical execution.

## `instructions`

One row per instruction per execution.

```sql
CREATE TABLE instructions (
    run_id              INTEGER NOT NULL
                        REFERENCES runs(id) ON DELETE CASCADE,

    position            INTEGER NOT NULL,
    kind                TEXT NOT NULL,
    source              TEXT NOT NULL,
    canonical           TEXT,

    PRIMARY KEY (run_id, position)
);
```

The distinction between `source` and `canonical` is important.

For example:

| Source | Canonical |
|---|---|
| `r ' ' '_'` | `r s u` |
| `r s '_'` | `r s u` |
| `r ' ' u` | `r s u` |
| `r s u` | `r s u` |

All four express the same transformation.

Storing both representations lets us answer two different questions:

- How does the user prefer to write programs?
- Which transformations does the user actually perform?

I would avoid attempting aggressive semantic normalization initially. Only normalize cases that are unambiguously equivalent.

## `files`

One row per selected source per execution.

```sql
CREATE TABLE files (
    run_id              INTEGER NOT NULL
                        REFERENCES runs(id) ON DELETE CASCADE,

    position            INTEGER NOT NULL,
    kind                TEXT NOT NULL,

    original_path       TEXT NOT NULL,
    original_name       TEXT NOT NULL,
    original_extension  TEXT,

    edited_name         TEXT,
    edit_method         TEXT,

    final_path          TEXT,
    final_name          TEXT,
    final_extension     TEXT,

    excluded            INTEGER NOT NULL,
    changed             INTEGER NOT NULL,
    outcome             TEXT NOT NULL,
    date_source         TEXT,

    PRIMARY KEY (run_id, position)
);
```

Possible file outcomes:

```text
unchanged
excluded
planned
applied
failed
not_attempted
unknown
```

The distinction between intended and actual state matters particularly for partial failures and interrupted processes.

## `observations`

One row for each nontrivial external or collection-dependent observation.

```sql
CREATE TABLE observations (
    run_id              INTEGER NOT NULL,
    file_position       INTEGER NOT NULL,
    instruction_position INTEGER NOT NULL,

    occurrence          INTEGER NOT NULL,
    kind                TEXT NOT NULL,
    value               TEXT,

    PRIMARY KEY (
        run_id,
        file_position,
        instruction_position,
        kind,
        occurrence
    ),

    FOREIGN KEY (run_id, file_position)
        REFERENCES files(run_id, position)
        ON DELETE CASCADE,

    FOREIGN KEY (run_id, instruction_position)
        REFERENCES instructions(run_id, position)
        ON DELETE CASCADE
);
```

Examples:

| File | Instruction | Kind | Value |
|---:|---:|---|---|
| 1 | 1 | sequence_rank | `0` |
| 2 | 1 | sequence_rank | `1` |
| 3 | 1 | sequence_rank | `2` |
| 1 | 2 | random | `42` |
| 1 | 3 | date_exif | `2024-02-29` |
| 2 | 3 | date_miss | `NULL` |

This largely corresponds to the replay infrastructure we have already implemented.

For SHA-256 digests, I would make storage an explicit decision because they can identify known file contents even though the contents themselves aren't stored.

---

# 6. What could we learn with this database?

Even before building any predictive functionality, useful analysis becomes very easy.

### Most frequently executed programs

```sql
SELECT
    program,
    COUNT(*) AS executions
FROM runs
WHERE outcome = 'success'
GROUP BY program
ORDER BY executions DESC;
```

### Most frequently used instructions

```sql
SELECT
    kind,
    COUNT(*) AS uses
FROM instructions
GROUP BY kind
ORDER BY uses DESC;
```

### Most frequent instruction pairs

```sql
SELECT
    a.kind AS first_instruction,
    b.kind AS second_instruction,
    COUNT(*) AS occurrences
FROM instructions a
JOIN instructions b
    ON a.run_id = b.run_id
   AND b.position = a.position + 1
GROUP BY a.kind, b.kind
ORDER BY occurrences DESC;
```

Potential results:

| First | Second | Occurrences |
|---|---|---:|
| `s` | `em` | 183 |
| `p` | `s` | 126 |
| `tss` | `d` | 97 |
| `r` | `r` | 81 |
| `d` | `i` | 63 |

This would give us empirical evidence about which combinations might deserve language improvements.

### Most frequent programs for MP3 files

```sql
SELECT
    r.program,
    COUNT(DISTINCT r.id) AS executions
FROM runs r
JOIN files f ON f.run_id = r.id
WHERE LOWER(f.original_extension) = 'mp3'
  AND f.excluded = 0
  AND r.outcome = 'success'
GROUP BY r.program
ORDER BY executions DESC;
```

### Programs requiring the most manual intervention

```sql
SELECT
    r.program,
    COUNT(*) AS files,
    COUNT(f.edited_name) AS corrections,
    ROUND(
        100.0 * COUNT(f.edited_name) / COUNT(*),
        2
    ) AS correction_percentage
FROM runs r
JOIN files f ON f.run_id = r.id
WHERE f.excluded = 0
GROUP BY r.program
ORDER BY correction_percentage DESC;
```

This particular query might be useful for discovering limitations in MRN itself.

### Extract clean transformation examples

```sql
SELECT
    f.original_name,
    f.final_name,
    r.program
FROM files f
JOIN runs r ON r.id = f.run_id
WHERE f.changed = 1
  AND f.excluded = 0
  AND f.edited_name IS NULL
  AND f.outcome = 'applied';
```

This is the beginning of a dataset for program synthesis.

---

# 7. One very important consideration: statistical bias

Your `testdata/` collection contains 6,517 files.

Suppose you execute:

```text
s l u
```

once against that collection, then execute:

```text
s t s
```

100 times against collections of ten files each.

If we count individual file transformations:

| Program | Examples |
|---|---:|
| `s l u` | 6,517 |
| `s t s` | 1,000 |

If we count user decisions:

| Program | Executions |
|---|---:|
| `s l u` | 1 |
| `s t s` | 100 |

These tell very different stories.

**One execution is one user decision, regardless of the number of files.**

Individual files are still valuable transformation examples, but they aren't independent expressions of preference.

This is another reason to retain the relationship between runs, instructions and files rather than simply having a large table of filename pairs.

I would also distinguish:

- Successful real executions.
- Accepted dry runs.
- Repeated executions of identical programs.
- Synthetic test collections.
- Real-world collections.
- Human corrections.
- Unchanged inputs.
- Explicitly excluded inputs.

These categories are useful for assigning different weights when analyzing the corpus later.

I would not automatically interpret an excluded file as a negative training example. You may have excluded it for an unrelated reason.

## 8. Filename structural analysis

For the eventual prediction feature, literal filenames might be less useful than their structure.

Consider:

```text
01 - Yesterday.mp3
02 - Something.mp3
03 - Come Together.mp3
```

All three share the same structure:

```text
{N} - {X}.mp3
```

Similarly:

```text
20240229_IMG_001.JPG
20240301_IMG_002.JPG
20240302_IMG_003.JPG
```

Share:

```text
{D}_IMG_{N}.JPG
```

We could eventually derive structural representations such as:

```text
NUMBER DASH TEXT
DATE UNDERSCORE TEXT UNDERSCORE NUMBER
TEXT SPACE OPEN_PAREN NUMBER CLOSE_PAREN
```

And additional features:

- Separator frequency.
- Token count.
- Numeric token position.
- Numeric padding.
- Date presence and position.
- Capitalization pattern.
- Extension.
- Repeated prefixes and suffixes.
- Common tokens across sibling files.
- Differences between sibling filenames.
- Directory naming structure.

This would allow us to discover rules such as:

> When presented with a collection of MP3 files whose stems start with a two-digit number followed by a dash, the user usually preserves the number, removes spaces around separators and normalizes capitalization.

We already have some useful building blocks in OCD:

- The MRN parser.
- The style tokenizer.
- The interactive reorder tokenizer.
- The match-pattern language.
- The date recognizer.
- The interpreter.
- The single-source trace replay mechanism.

**I would not store derived structural features in the initial database.** They can be computed later from the raw examples, and our understanding of which features are useful will evolve.

---

# 9. How I would approach program synthesis eventually

I wouldn't start with machine learning or an LLM.

MRN is a small, intentionally composable language. That makes it a good candidate for more conventional program synthesis techniques.

Given:

```text
Input                       Output
──────────────────────────────────────────────
HELLO WORLD.MP3             hello_world.mp3
MY FAVORITE SONG.MP3        my_favorite_song.mp3
```

A synthesis engine could:

1. Identify the extension transformation.
2. Identify the case transformation.
3. Identify separator transformations.
4. Generate candidate instruction sequences.
5. Evaluate them using the actual MRN interpreter.
6. Discard candidates that fail any example.
7. Rank the remaining candidates using historical preferences.

Possible candidates:

```text
s l u,em 'mp3'
```

```text
s l,r s u,em 'mp3'
```

```text
r s u,s l,em 'mp3'
```

All three could produce the desired output for these examples, but they are not equivalent for every possible filename.

Historical usage provides a way to rank them.

For example, the ranking could consider:

- Exact agreement with supplied examples.
- Frequency of previous programs.
- Frequency of instruction sequences.
- Similarity of the input collection to historical collections.
- Program length.
- Number of literal operands.
- Number of unexplained exceptions.
- Whether the program generalizes across the remaining collection.

The crucial advantage is that we already have a deterministic evaluation engine against which to verify proposed programs.

A generated program should always be a **proposal**, never an automatically executed operation.

---

# 10. Storage requirements

For a rough estimate, assume an average of 300–600 bytes per file record, including paths, filenames, SQLite overhead and some indexes, but excluding extensive intermediate traces.

| Recorded file examples | Approximate storage |
|---:|---:|
| 1,000 | 0.3–0.6 MB |
| 10,000 | 3–6 MB |
| 100,000 | 30–60 MB |
| 1,000,000 | 300–600 MB |
| 10,000,000 | 3–6 GB |

These are estimates, not measurements. Long paths, indexes and generator observations could increase them considerably.

For personal usage, I would initially favor retaining the data rather than establishing aggressive automatic retention policies.

SQLite should comfortably accommodate this scale.

I would use:

- Foreign-key enforcement.
- Prepared statements.
- Transactions for bulk insertion.
- WAL mode for concurrent reading and writing.
- A bounded busy timeout.
- Explicit schema versioning through `PRAGMA user_version`.

I would not introduce compression or deduplication until we have measured actual storage usage.

## 11. Database location and privacy

This database will potentially contain considerable personal information: filenames, media titles, dates, directory names and literal string operands.

I would keep it entirely local.

Suggested platform-specific locations:

```text
macOS
~/Library/Application Support/ocd/history.sqlite3

Linux
~/.local/state/ocd/history.sqlite3

Windows
%LOCALAPPDATA%\ocd\history.sqlite3
```

I would also provide:

```bash
ocd mrn --no-history
```

And potentially:

```bash
ocd mrn --history-db /path/to/history.sqlite3
```

The latter would be useful for maintaining separate real-world and experimental datasets, particularly with your `testdata` collection.

I recommend:

- No network transmission.
- Restrictive filesystem permissions.
- No storage of file contents.
- Relative source and destination paths.
- Explicit control over whether absolute root paths are retained.
- No automatic history collection during automated tests.
- No silent fallback to writing history in the current working directory.

We should also keep the history database and its SQLite sidecar files out of its own source collection if the selected root encompasses the database location.

## 12. Execution architecture

I would keep history independent of both the interpreter and the filesystem journal.

```text
                 Arguments / TUI
                        │
                        ▼
                    Discovery
                        │
                        ▼
                   Interpreter
                        │
                        ▼
                 Checked preview
                        │
                 User approval
                        │
             ┌──────────┴──────────┐
             ▼                     ▼
       History capture         Execution
             │                     │
             │                 Undo journal
             │                     │
             └──────────┬──────────┘
                        ▼
                 History outcome
```

The existing journal is concerned with filesystem recovery.

The history database is concerned with learning from user decisions.

They should not become dependent on one another.

In particular, I would establish these rules:

- History never authorizes execution.
- History never replaces preflight.
- History never changes a generated value.
- History never prevents creation of an undo script.
- A history database failure should warn the user but not prevent an otherwise valid rename by default.
- A history record must never claim that an unsuccessful operation completed successfully.
- An interrupted execution may leave an explicitly incomplete history record.

There is no atomic transaction spanning SQLite and arbitrary filesystem renames, so the database must represent uncertainty honestly.

## 13. Proposed Rust organization

Something along these lines:

```text
crates/ocd/src/ocd/
├── history/
│   ├── mod.rs
│   ├── database.rs
│   ├── migrations.rs
│   ├── record.rs
│   ├── schema.sql
│   └── tests.rs
├── mrn/
│   ├── interpreter/
│   ├── tui/
│   └── ...
├── execution.rs
├── journal.rs
└── plan.rs
```

The module would expose a small interface, conceptually:

```rust
impl History {
    fn open(path: &Path) -> Result<Self>;

    fn begin(&mut self, run: &RunRecord) -> Result<RunId>;

    fn finish(
        &mut self,
        id: RunId,
        outcome: &RunOutcome,
    ) -> Result<()>;
}
```

No SQL inside the interpreter.

No SQL inside Ratatui widgets.

No generalized event framework.

No dependency on the tracing infrastructure.

The database is simply a consumer of already available program, configuration, planning and execution information.

---

# 14. Recommended implementation phases

Given your stated objective, I would divide Phase 6D into smaller sub-phases rather than treat it as a history panel feature.

### 6D.1 — History collection

- SQLite dependency and database location.
- Schema and migrations.
- Record accepted TUI programs.
- Record batch programs.
- Effective configuration.
- Ordered instructions with original source.
- Original, edited and intended final filenames.
- Exclusions and per-file execution outcomes.
- Privacy controls.
- Failure handling and regression tests.

### 6D.2 — Reproducible transformation corpus

- Sequence ranks.
- Random generator outputs.
- Resolved date observations.
- Optional digest recording.
- Manual correction provenance.
- Reorder permutations where meaningful.
- Historical replay verification.
- Dataset export.

### 6D.3 — Usage analysis

Initially, I would provide documented SQL queries rather than implementing a complete analysis interface.

Potentially later:

```bash
ocd history
ocd history programs
ocd history instructions
ocd history sequences
ocd history extensions
ocd history corrections
ocd history export
```

### 6D.4 — Interactive history

- Browse previous programs.
- Search history.
- Load a previous program into the editor.
- Optionally restore selected configuration values.
- Preview against the current collection.
- Never automatically execute historical programs.

### Future phase — Program inference and synthesis

A separate design and implementation effort once enough useful examples have accumulated.

I would leave copy-command functionality, named presets and text undo/redo out of 6D for now, as you suggested.

---

# 15. Decisions to settle before implementation

| Decision | My recommendation |
|---|---|
| Storage | SQLite |
| Rust library | `rusqlite` with bundled SQLite |
| Scope | MRN TUI and batch |
| Standalone TSS | Defer, but leave room in the schema |
| Recording point | Explicit acceptance, not every preview |
| Dry runs | Record separately |
| Failed and partial executions | Record accurately |
| Configuration | Store all effective values |
| Original and final filenames | Store both |
| Unchanged files | Include |
| Excluded files | Include with explicit status |
| Manually corrected names | Include as a distinct state |
| Instruction representation | Original source and kind; canonical form where unambiguous |
| Intermediate transformations | Initially reconstruct from recorded inputs |
| Generator observations | Include |
| Absolute directory paths | Optional |
| Database location | Platform-specific local application data |
| History enabled by default | After explicit initial consent |
| Disable recording | `--no-history` |
| Alternate database | `--history-db PATH` |
| Retention | Unlimited initially, explicit deletion later |
| Database failure | Warn, continue normal operation |
| History browsing UI | Later |
| Machine learning | Much later, if necessary |

My strongest recommendation is to **start collecting the raw transformation corpus before investing in any inference algorithm**.

We can always improve the analysis, invent new structural representations, introduce ranking algorithms or experiment with machine learning later. What we cannot do is retroactively recover the original filenames, manual corrections, collection order and user intentions from operations that have already happened.

That makes the quality of the information we preserve now considerably more important than the sophistication of the features we build on top of it.
