# OCD
A CLI file management swiss army knife.

**ocd** is a quirky collection of simple command-line tools for manipulating
filenames and paths, a file name swiss army knife, if you will. It operates on
single files or groups of files by populating a buffer, parsing the arguments
to generate a sequence of actions, processing the actions in order and applying
their effects to the contents of the file name buffer. The final state for
each file name is shown and confirmation is requested before renaming the files.

### License and Credits
There are many file renaming tools, but this one is mine. I was heavily
inspired by [pyRenamer](https://github.com/SteveRyherd/pyRenamer) by Adolfo
González Blázquez.

Other work similar to this:
* [kevbradwick/pyrenamer](https://github.com/kevbradwick/pyrenamer)
* [italomaia/renamer](https://github.com/italomaia/renamer)
* [Donearm/Renamer](https://github.com/Donearm/Renamer)

### Requirements
Rust must be installed to compile the executable, through
[rustup](https://rustup.rs): the toolchain version is pinned in
`rust-toolchain.toml` and rustup downloads it on the first build. A `cargo`
packaged by a Linux distribution may be too old.

The build compiles bundled SQLite with a C compiler and links against the system OpenSSL. On Debian and Ubuntu:

```bash
sudo apt install build-essential pkg-config libssl-dev
```

`ocd pkb dlurl` also needs [`rumdl`](https://github.com/rvben/rumdl) on `PATH`
at run time.

### Installation
```bash
make install      # cargo install --locked --path crates/ocd
make uninstall    # cargo uninstall ocd-cli
```

`make install` compiles in release mode and installs the `ocd` executable into
Cargo's bin directory, usually `$HOME/.cargo/bin/`. The path of the crate is
needed because the repository is a Cargo workspace: running
`cargo install --path .` in its root fails with "found a virtual manifest".

### Usage
```text
$ ocd --help
A swiss army knife of utilities to work with files.

Usage: ocd <COMMAND>

Commands:
  mrn   Mass Re-Name
  tss   Time Stamp Sort
  pkb   Personal knowledge base utilities
  id3   Fix ID3 tags
  lphc  Run the Elephant client
  lphs  Start the Elephant server
  help  Print this message or the help of the given subcommand(s)

Options:
  -h, --help     Print help
  -V, --version  Print version
```

## MRN: Mass ReNamer

**MRN now opens a terminal editor by default.** Start with
`ocd mrn --dry-run -d ./photos 's l u'` or omit the program to type it live.
Enter applies the ready plan immediately (or finishes a dry run). Esc cancels.
Even with `--yes`, the editor waits for Enter. During execution the status
line becomes a progress bar counting completed changes. Dry runs skip it.

After a successful rename, DONE keeps the completed comparison on screen.
Enter cannot repeat it. Use F1 then Enter to browse to another folder,
then Space to select it and close Options. Review the new preview before
pressing Enter to apply. The program and settings carry over. Ctrl-R or
editing the program rescans the current folder. Esc exits. Dry runs still
finish immediately. With undo enabled, move the previous `undo.sh` out of
the working directory before the next run; OCD never overwrites it.

The editor needs at least 72 × 20 terminal cells. Resize to resume a
suspended session, or use Esc or Ctrl-C to exit.

- Press F1–F5 to switch panels directly without accepting pending edits.
- **F5 opens the MRN reference**, including match patterns, captures and
  generators. Scroll with Up/Down or Page Up/Down, jump with Ctrl-Home/End
  and close with Esc or F5. You can edit the program while reading Help.
  Enter cannot execute until you return to the main editor.
- Up/Down inspect rows unless [history](#local-program-history) is enabled.
  Alt-Up/Down inspect rows either way. Shift-Up/Down jump between changes, also in F2.
  Page Up/Down move by a page and Ctrl-Home/End select the first/last file
  in the main listing. F3 shows full paths. [F2 Diagnostics](docs/mrn-tui.md#f2-diagnostics)
  shows each result and the winning date source for each `tss`. Edit live;
  after 250 ms without edits, red and green text marks removed and added
  characters in the listings. F2 uses backgrounds for the active step.
  Highlighting runs independently of preview validation and execution.
  Up/Down change files and Shift-Left/Right scroll results. Enter never
  executes in Diagnostics.
- In the editor, Diagnostics and Help, Left/Right move the caret and
  Ctrl-Left/Right jump between instructions (by word for invalid rules).
  [Readline shortcuts](docs/mrn-tui.md#main-editor) work in all three views.
- Esc closes all panels and discards unaccepted drafts. The last valid preview stays visible
  during CHECKING or ERROR but cannot be applied.
- **[F4 edits the selected filename](#manual-filename-corrections)** (including its extension) before the
  program runs. Enter stages the edit; Esc discards the draft. To remove a
  staged correction, select its row and press **F4 → Ctrl-R → Enter**. F3 shows
  original, edited and final names. Only Enter in the main editor applies
  the reviewed plan. An empty program can apply filename edits alone.
  Sorting keeps edits attached to their original paths. Rescanning or
  changing the selection scope clears them.
  Tab cycles through filename, tokens and indexes; Shift-Tab goes back.
  See [Interactive reorder](#interactive-reorder) for the controls.
- **Ctrl-X** excludes or includes the selected source. **Ctrl-L** clears
  all exclusions. The bottom-left border counts excluded paths.
  **F6 / Shift-F6** cycle through conflicts. These keys also work in F2.
  See [Exclusions and conflicts](docs/mrn-tui.md#exclusions-and-conflicts):
  ○ unchanged, ● changed, ⊘ excluded, ⊗ conflict. Excluded files stay on
  disk and don't consume sequence numbers. Review renumbered results.
- **F1 opens Options** for selection, traversal, sorting, execution and output.
  Tab/Shift-Tab move between groups, arrows select items, Space toggles a
  checkbox and Ctrl-U clears a text field. Focus starts on Directory.
  Enter opens the directory browser. Use Up/Down to highlight folders,
  Enter to descend, Left to go up, Space to select or Esc to cancel Options.
  Selecting a folder accepts the draft and returns to the preview if valid.
  Press the red letter to focus
  a group (S Selection, T Traversal, E Execution, R Sort, O Ordering, P Output).
  Inside a text field, letters type normally; Alt+letter still jumps to a group. Outside Directory, Enter
  accepts the draft; Esc cancels. Focus RESET and press Space to restore
  launch settings in the draft only.
- To go from preview to execution, open F1, turn off Dry run, enable Undo
  script and press Enter. **Accepting options never executes the plan.**
  Review the filenames and press Enter again in the main editor to apply.
- Ctrl-R rescans the current selection.
  The status bar reserves positions for GIT, UNDO and DRY. CHANGES counts
  planned operations and is blank when there are none.
- **Scripts and redirected streams:** add `--noui` for the original batch
  workflow. `--batch` is equivalent to `--noui`. The `o` instruction and its interactive batch prompts have been removed.
  Both require a program. Only `--yes` skips batch confirmation.

```text
$ ocd mrn --help
Mass Re-Name

Usage: ocd mrn [OPTIONS] [INPUT] [GLOB]

Arguments:
  [INPUT]  The rewrite rules to apply to filenames.
           The value is a comma-separated list of the following rules:
           s [case [separator]] Sanitize without arguments; case alone preserves separators
                                Case: l lower, u upper, i invert, t title, s sentence, c camel
                                Split words and join: n none, s space, p period, u underscore, d dash
           r <from> <to>        Replace all occurrences of <from> with <to>
                                Each operand: 'text', d (dash), p (period), s (space), u (underscore)
           i <pos> <text>       Insert <text> before the character at <pos>
                                <text> is a single-quote delimited string
                                <pos> may be a non-negative integer or the unquoted keyword end
           d <index> <pos>      Delete from <index> up to, not including, <pos>
                                <index> is a non-negative integer,
                                <pos> may be a non-negative integer or the unquoted keyword end
                                Positions count characters from 0. One past the end of
                                a name is the end of that name.
           em <extension>       Add or change a file extension. Skip directories.
                                <extension> is a single-quote delimited string
           er                   Remove a file extension. Skip directories.
           tss [src [src [src]]] Set the date folder (files only). Try distinct sources in order:
                                p path, e EXIF, f filesystem. Default: p e f.
           p <match> <replace>  Pattern match, see documentation on use.
  [GLOB]   Optional positional glob, e.g. "*.mp3". Quote it to prevent shell expansion.
           Paths are relative to --dir. A glob takes precedence over --recurse and conflicts with --max-depth.

Options:
      --sort <SORT>              Sort siblings before planning. Created uses TSS dates for images [default: extension] [possible values: extension, name, path, size, modified, created]
      --reverse                  Reverse sibling order, keeping parents first and missing dates last
      --mix-dirs                 Mix directories and files instead of grouping directories first
      --lexical                  Compare digits as text rather than numeric runs
      --case-sensitive           Preserve case when comparing names and extensions
  -v...                          Show a short plan by default. -v adds a summary, -vv shows details,
                                 -vvv or more also sends diagnostics to stderr.
      --silent                   Suppress plans and debug output, not prompts, warnings or errors.
  -d, --dir <DIR>                Run inside this directory, including an explicitly selected hidden root [default: ./]
  -r, --recurse                  Recurse into subdirectories without a depth limit
      --max-depth <N>            Limit traversal to N levels below the root (1 = immediate children)
      --dry-run                  Preview the plan without changing the filesystem.
  -u, --undo                     Create undo script.
      --yes                      Do not ask for confirmation.
      --noui                     Run without the TUI. Use --yes to skip confirmation.
      --batch                    Run without the TUI (same as --noui)
      --git                      Rename files by calling `git mv`
  -m, --mode <MODE>              Specify whether the rules are applied to directories, files or all. [default: files] [possible values: all, directories, files]
      --extensions <EXTENSIONS>  Select files by original final extension (files mode only). Repeat or separate with commas. One leading dot is optional; ASCII case is ignored
  -h, --help                     Print help
```

### Local program history

History is **off by default**. Opt in per invocation:

```bash
ocd mrn --history
ocd mrn --batch --history-db "$HOME/rename.sqlite3" --dry-run 's l u'
```

Use the same database to recall batch and interactive programs. In the main
editor, **Up** recalls an older program and **Down** returns toward the
draft, including its original caret. Alt-Up/Down select files. F2 keeps
plain file arrows. Recall changes only the program; review the new preview
and press Enter separately. A program from a dry run can make real changes
if Dry run is off now.

`--history` uses `ocd/history.sqlite3` under macOS
`~/Library/Application Support`, Linux `$XDG_STATE_HOME` (default
`~/.local/state`) or Windows `%LOCALAPPDATA%`. `--history-db PATH` opts
in at a specific path instead. `--no-history` explicitly disables history.
Keep the database in a private directory outside the collection.

**The database is not encrypted.** Approved runs, including dry runs and
failed executions, retain programs, settings, relative filenames, corrections,
exclusions, planned destinations, generator/date inputs and outcomes.
No keystrokes, previews, declined confirmations or file contents are saved.
Add `--history-root` to retain the absolute root or `--history-digests`
for separate SHA observations. Even without those flags, program literals,
filters and resulting names may reveal paths or hashes. Nothing is sent
over the network. There is no automatic expiration. Close all users of the
database before removing it and its SQLite sidecars.

Storage failures warn without authorizing or cancelling a rename. History
is not an undo log. See the [design and limitations](docs/mrn-history.md).

### Collection order (MRN and TSS)

Both commands sort the selected source paths **before** planning. This changes
which file receives each `{sng}` number, not just the order of the preview.
Preview and execution preserve that order; undo reverses completed operations.

At each level, directories come first, then extensionless files, then files
grouped by final extension. Names within a group use case-insensitive natural
order: `Track1.jpg`, `Track01.jpg`, `Track2.JPG`, `Track10.jpg`. Dots in directory
names do not create extension groups. Original paths break remaining ties.

Recursive collections are depth-first. Each directory precedes its children,
and its whole subtree stays together even when only files match. This does
not override the safety check against changing a parent and child together.

| `--sort` | Sibling order |
|---|---|
| `extension` (default) | Final extension, then name |
| `name`, `path` | By name at each path component; equivalent because subtrees stay together |
| `size` | Smallest first, by entry size in bytes (not recursive totals) |
| `modified` | Oldest modification first |
| `created` | Oldest creation first; images use TSS dates |

Use `--reverse` to reverse sibling order, `--mix-dirs` to remove the directories-first
group, `--lexical` to compare digits as text, and `--case-sensitive` to preserve case.
Missing timestamps stay last within a group, even with `--reverse`.

For `created`, MRN uses TSS's default image extensions and date lookup (path,
EXIF, then filesystem, skipping today's filesystem date). Inferred dates
have day precision. Other entries use filesystem creation timestamps.
TSS respects its own `--extensions` and `--source` and still skips undated files.

```sh
ocd mrn --noui --sort modified --reverse --dry-run "p '{X}' '{sng,3}-{1}'"
ocd tss --sort created --source exif,path --dry-run
```

### Verbosity

MRN and TSS print the proposed plan **before** confirmation and execution.
A plan describes intended changes, not a record of completed operations.
`--dry-run` shows the same plan without applying it.

| Flags | Level | Output |
|---|---|---|
| `--silent` | Silent | No plan, summary, undo announcement or debug trace, even with `-v`. |
| None | Low | One line per action, e.g. `rename ./A.txt to ./a.txt` or `move ./20240229.jpg to ./2024-02-29`. |
| `-v` | Medium | Short plan, action count and an announcement when writing an undo script. |
| `-vv` | High | Detailed plan (including TSS date sources) instead of short lines, with the same summary and announcements. |
| `-vvv` or more | Debug | High plus MRN instructions and pattern matches or TSS date lookups and skip reasons. |

Empty plans skip confirmation and execution. Medium and above print
`No changes planned.` instead of a plan. Debug traces can still explain skips.

Plans, summaries and undo announcements go to stdout. Debug traces, warnings
and errors go to stderr. Warnings and errors remain visible at every level.

```sh
ocd mrn --noui --dir ./photos -vvv --dry-run 's l,r s u' >plan.txt 2>diagnostics.txt
```

### `--yes`

`--silent` does not authorize changes. Use `--yes` to skip confirmation.
`--noui` alone does not skip confirmation.

### `--undo`
Creates a shell script `undo.sh` with commands which may be run to undo the last
renaming operations: `sh undo.sh`.

The script is written after the operations and lists only what was really done,
so it is also correct when an operation failed part way. Nothing is written for
`--dry-run`, when the confirmation is declined, or when there was nothing to do.
An existing `undo.sh` is never overwritten: move it away first.

### Rewrite instructions
Pass the comma-separated rules as **one** argument. MRN applies them from
left to right to each selected name. Use double quotes around the rules in
a POSIX shell and single quotes around text inside them. A comma inside
quoted text is literal. There is no escape for a single quote in rule text.
An empty program changes nothing; a trailing comma is allowed.

By default MRN selects files directly under `--dir` (the current directory
if omitted). Use `--mode directories` or `--mode all` to include directories.
`--recurse` visits descendants, not the root. A positional glob after the
rules replaces recursive discovery; quote it so the shell does not expand it.
Use `**/*.mp3` to match recursively with a glob. MRN includes hidden entries
on ordinary walks. TSS prunes hidden descendants.

Both commands accept `--max-depth N` instead of `--recurse`. Depth 1 means
immediate children (the default), 2 includes their children, and so on.
Zero is invalid. Do not combine a depth limit with a positional glob;
the glob itself controls traversal.

In MRN files mode, `--extensions` restricts the original files before ordering,
numbering or any rules. Without it, MRN accepts every extension. The filter
matches the complete final extension, ignoring ASCII case, and intersects
with a supplied glob. Changing the extension later does not change selection.

```sh
ocd mrn --noui --dry-run --max-depth 2 --extensions .jpeg,jpg --extensions png 's l u'
ocd mrn --noui --dry-run --extensions jpeg "em 'jpg'" 'trip/**/*'
ocd tss --dry-run --max-depth 3 --source path
```

| Rule | Effect on the working file |
|---|---|
| `s` | Keep runs of ASCII letters and digits, joined by single spaces. Non-ASCII letters are separators, not transliterated. |
| `s <case>` | Change capitalization without replacing separators. |
| `s <case> <separator>` | Split, capitalize and rejoin words. |
| `r 'old' 'new'` | Replace every literal occurrence, case-sensitively. Use `''` to remove matches. |
| `i 2 'x'`, `i end 'x'` | Insert before character 2 or append. |
| `d 2 5`, `d 2 end` | Delete characters 2 through 4 or everything from 2 onward. |
| `em 'txt'`, `er` | Set or remove the extension instead of editing the stem. |
| `p 'match' 'replacement'` | Capture and rearrange fields (see below). |
| `tss e p` | Set a date folder using EXIF, then path as fallback (files only). |

### Style and replacement grammar

Brackets mark optional arguments. Use lowercase letters and separate
arguments with spaces. `text` is a single-quoted string, including `''`.

```text
style         := "s" [case [join]]
case          := "l" | "u" | "i" | "t" | "s" | "c"
join          := "n" | separator
replace       := "r" operand operand
operand       := text | separator
separator     := "s" | "p" | "u" | "d"
```

Position determines meaning: in `s s s`, the three letters mean **style**,
**sentence case**, and **space**. A join requires a case: `s u` means
uppercase, not underscore. Only a join accepts `n`; use `r u ''` to delete
underscores.

On `HelloWorld-Test.txt`, compare these rules:

| Rules | Result | Why |
|---|---|---|
| `s l` | `helloworld-test.txt` | Change case only. |
| `s l n` | `helloworldtest.txt` | Split words and concatenate them. |
| `s l u` | `hello_world_test.txt` | Split words and join with underscores. |
| `s l,r d u` | `helloworld_test.txt` | Lowercase, then replace only existing dashes. |

### Style: `s [case [separator]]`

Bare `s` sanitizes without changing case. With a case argument, MRN instead
preserves punctuation and uses Unicode capitalization. With **no separator
argument**, spacing and separators stay exactly as written. Only whitespace,
periods, underscores and dashes mark word starts for title and camel case.

| Case | Operation | On `helloWorld__BLUE-fox` |
|---|---|---|
| `s l` | Lowercase | `helloworld__blue-fox` |
| `s u` | Uppercase | `HELLOWORLD__BLUE-FOX` |
| `s i` | Invert each letter | `HELLOwORLD__blue-FOX` |
| `s t` | Capitalize each word, lowercase the rest | `Helloworld__Blue-Fox` |
| `s s` | Capitalize the first cased letter only, lowercase the rest | `Helloworld__blue-fox` |
| `s c` | Lowercase the first cased word, capitalize subsequent words | `helloworld__Blue-Fox` |

Adding **any** separator argument enables word detection. MRN collapses
runs of the four explicit separators, splits lower-to-upper transitions,
recognizes acronym boundaries (`HTTPServer` → `HTTP`, `Server`) and separates
numbers from letters (`S01E02` → `S`, `01`, `E`, `02`). Other punctuation stays
in the text. A leading period keeps a hidden name hidden. Numbers alone
don't consume the first cased word.

Combine any case with `n` (concatenate), `s` (space), `p` (period),
`u` (underscore) or `d` (dash). For example, `s l` preserves existing
separators but `s l n` removes them. Use `s c n` for lowerCamelCase,
`s t n` for PascalCase, `s l u` for snake_case or `s s s` for sentence case.

**Migrating older rules:** replace `cl`/`cu` with `s l`/`s u`, `ct` and
`sc`/`sk`/`ss` with `s t s`, `cs` with `s s s`, and `jc`/`js`/`jk` with
`s t n`/`s l u`/`s l d`. Preview first: punctuation and numeric boundaries
can change results. Compact replacements such as `rdp` now require spaces
(`r d p`). The old spellings are not aliases.

### Replacement and positions

Each replacement operand can be single-quoted text or a separator:
`d` dash, `p` period, `s` space, `u` underscore. Write the operands separately:
`r d p` replaces dashes with periods, `r s u` is equivalent to `r ' ' '_'`,
and `r u ''` removes underscores. Quote a letter to match it literally:
`r 'd' s` replaces the letter d with a space.

Positions start at zero and count Unicode scalar values, not bytes or
grapheme clusters. Combining marks count separately. Positions beyond a
stem clamp to its end. Equal deletion bounds do nothing; reversed bounds
are errors.

Example:
```bash
$ ocd mrn --noui --dry-run "s l,r u s,p '{a} {n}' '{2} {1}',i end '-FINAL'"
```

Directories use their entire basename as the stem, including periods.
For example, `r p ''` changes the directory `Cap. 1` to `Cap 1`.
Both `em` and `er` skip directories, including in `--mode all`.

For files, instructions change the name without its extension. The extension is the text
after the last period of the original name; it is set aside before the first
instruction and put back after the last one, so only `em` and `er` change it.
A period that an instruction puts into the name is part of the name:
`r ' ' '.'` renames `a b.txt` to `a.b.txt`.

The final name must be a plain filename with a nonempty stem. Text rules
cannot inject directories, even when combined with `tss`. Only the final
name is validated. Text transformations require UTF-8 names; date-only
programs can retain the original filename without decoding it. Before execution, even in a
dry run, MRN rejects duplicate or occupied destinations, rename chains,
swaps and selecting both a directory and a descendant for renaming.
Use `--git` to move tracked paths with `git mv`.

An invalid rule is reported before any file is read, with the place in the
rules that is wrong:

```
$ ocd mrn --noui "er,i 0 text"
Error: invalid rules: expected text in single quotes, found `text`
   ╭─[ rules:1:8 ]
   │
 1 │ er,i 0 text
   │        ──┬─
   │          ╰─── expected text in single quotes
   │
   │ Help: text is written in single quotes: 'text'
───╯
```

The report is colored when standard error is a terminal. Set `NO_COLOR` to
switch the colors off.

### Pattern Matching
Use `p 'match' 'replacement'` to rewrite the **entire current stem**. A
match pattern combines literal text with placeholders called *florbs*.
Each florb captures one field. The replacement builds the new stem from
literal text, captured fields and generated values. Neither pattern may
be empty.

A nonmatch skips this instruction, including its generators. It does not
discard earlier edits or prevent later instructions from running.

#### Match Pattern

All text in a match pattern is literal, except the florbs. Characters such as
`.`, `+`, `*` and `(` match themselves.

| Florb | Captures |
|---|---|
| `{A}` | One or more letters `a`-`z`, `A`-`Z`. |
| `{N}` | One or more digits `0`-`9`. |
| `{T}` | One or more non-whitespace characters, such as `S01E03` or `café-42`. |
| `{X}` | Any text. It may be empty. |
| `{D}` | A date: `YYYY-MM-DD`, with one optional non-digit between parts (numeric years 1000–2099), or `DD MONTH YYYY`, with the month as an English name or its first three letters in any case. Dates are written as `YYYY-MM-DD`. An impossible date in a matched `{D}` stops the run before any renames. |

- Florb names may be in upper or lower case: `{a}` is `{A}`.
- Florbs are numbered from 1, left to right. The replace pattern refers to
  them by number.
- Write `{{` and `}}` for a literal `{` and `}`. Any other text in braces is an
  error.

Example: `p '{D} {X} - {N}' '{3} {2} {1}'` renames `20240229 Trip - 7.txt`
to `7 Trip 2024-02-29.txt`.

To move the first token to the end, `p '{T} {X}' '{2} [{1}]'` renames
`S01E03 The Big Day.mkv` to `The Big Day [S01E03].mkv`.

#### Replace Pattern

All text in a replace pattern is literal, digits and punctuation included,
except the groups in braces:

- Florb number: `{1}`, `{2}`, ...: the text that the florb with that number
  captured in the current stem. Index zero is invalid. A number that the match pattern does not
  have is an error.
- SHA Generator: `{sha}` streams the original file through SHA-256 in process.
  The first request per source produces 64 lowercase hexadecimal digits.
  Later requests for that source reuse the digest until evaluation ends.
- Sequential Number Generator: the value is `S + index × T`. Each `p` instruction
  counts its matches from zero in the selected collection order. Skips no longer
  leave gaps. Identity replacements count, and all generators in the same
  replacement share the match index. Arithmetic overflow stops planning. `S` is the first
  number (default 1), `T` is the step (default 1), and `P` pads the number with
  leading zeros to `P` digits.
  - `{sng}`
  - `{sng,P}`
  - `{sngS}`
  - `{sngS,P}`
  - `{sng+T}`
  - `{sng+T,P}`
  - `{sngS+T}`
  - `{sngS+T,P}`
- Random Number Generator: a random number from `S` (default 1) to `E`
  (default 100), both included, padded with leading zeros to `P` digits. `S`
  must not be above `E`.
  - `{rng}`
  - `{rng,P}`
  - `{rngE}`
  - `{rngE,P}`
  - `{rngS-E}`
  - `{rngS-E,P}`

For example, `{sng10+2,3}` gives 010, 012, 014 for the first three
matches. Padding is a minimum width, not a truncation limit.
`{rng5-5,3}` always gives 005. `{rng0}` is invalid (1 through 0);
`{rng0-0}` is valid. Random values need not be unique and can change
between separate invocations. Confirmation executes the previewed plan without
rerunning generators. Destination collisions abort the plan.

`{sha}` reads the original file even during a dry run. Open or read errors
abort planning. No external hashing command is required.

`P` is at most 255. Generator names may be in upper or lower case. Write `{{` and `}}` for a
literal `{` and `}`. Any other text in braces is an error, and so is an empty
replace pattern.

Example: `p '{A} {N}' 'S01E0{2} - {1}.final'` renames `pilot 7.mkv` to
`S01E07 - pilot.final.mkv`.

### Date folders: `tss`

```text
date_sort := "tss" [source [source [source]]]
source    := "p" | "e" | "f"
```

Try sources from left to right. **The first usable date wins.** Bare `tss`
means `tss p e f`. Explicit operands replace the defaults; use each at most once.

| Source | Reads |
|---|---|
| `p` | Current filename, then nearest parent outward, one component at a time |
| `e` | EXIF DateTimeOriginal on the original file |
| `f` | Original filesystem creation date, excluding today in local time |

For example, `tss e p` prefers EXIF and never uses filesystem timestamps.
A missing date skips just this instruction. An invalid calendar date recognized
by `p` stops planning rather than falling back.

**Position matters.** For `20240229 Holiday.jpg` in an undated directory:

| Rules | Final path |
|---|---|
| `tss p,d 0 9` | `2024-02-29/Holiday.jpg` |
| `d 0 9,tss p` | `Holiday.jpg` |

Each successful `tss` sets the folder to `YYYY-MM-DD` directly under `--dir`.
Later rules can change the name or assign another date without nesting
folders. A move and rename produces one final change. No instruction
reorders the collection or restarts numbering per folder. `--sort created`
uses original inputs before the program runs, independent of `tss` operands.

Unlike standalone `ocd tss`, MRN applies `tss` to **all selected files**,
including non-images and hidden files. Use `--extensions` or a glob to narrow
the selection. Directory and mixed modes are rejected. Standalone `ocd tss`
keeps its image defaults, hidden-file exclusions and `--source` option.

```sh
ocd mrn --noui --dry-run --extensions jpg,jpeg "tss e p,p '{D} {X}' '{2}',s l u,em 'jpg'"
ocd mrn --noui --dry-run --sort created "tss,p '{X}' 'Photo-{sng,4}'"
```

### Manual filename corrections

**F4 changes the input to the program, not its output.** You can correct a
filename first or wait until the preview reveals an exception. Either way,
F4 opens the last staged correction for that source, or its original name
if you haven't edited it. It never opens the transformed result.

```text
Original on disk → F4 correction (if any) → MRN program → Final preview
```

For example, type `p '{X} - {N}' '{2} - {1}'`. The middle file below
doesn't match. Select it, press F4, enter `Cowboy Bebop - 03.mkv` and
press Enter to stage the correction. F3 shows all three names for that row.

| Original | F4 correction | Final preview |
| --- | --- | --- |
| `Cowboy Bebop - 02.mkv` | — | `02 - Cowboy Bebop.mkv` |
| `Cowboy Bebop Episode Three.mkv` | `Cowboy Bebop - 03.mkv` | `03 - Cowboy Bebop.mkv` |
| `Cowboy Bebop - 04.mkv` | — | `04 - Cowboy Bebop.mkv` |

Staging a correction reruns the whole program over the collection. If a
file now matches a pattern containing `{sng}`, later matches can receive
different numbers. Review the other rows before pressing **Enter in the
main editor**. That moves each changed source directly to its final path.
The intermediate name is never written, and undo restores the original.

With an empty program, corrections alone form the plan. With a program,
there is no per-file override after the last instruction: for example,
`s l` will lowercase a corrected stem too.

| Action | Effect on staged corrections |
| --- | --- |
| Edit or clear the program, change sorting, or edit another file | Keep them attached to the original paths. |
| Press Esc in F4 | Discard all open drafts; keep previously staged corrections. |
| Select the file, then press **F4 → Ctrl-R → Enter** | Restore the original basename and rerun the program. Keep all other corrections. |
| Press Ctrl-R **in the main editor** or change the selection scope | Rescan and clear all corrections. |
| Exit without applying | Discard all staged corrections. |

After a successful rename, DONE prevents another Enter from repeating it.
Rescan to edit the new names. **The program is still in the editor**:
`i 0 'NEW-'` would now preview `NEW-NEW-Song.mp3` for a file just renamed
to `NEW-Song.mp3`. Review or clear the program before applying again.

### Interactive reorder

Press F4 on an entry, then Tab to focus **Reorder**. Directories use the
whole name; for files the final extension
stays outside the token list. Each run of letters and digits is one token;
each separator is a separate token. A space is displayed as `␠`.

- Left/Right focus a token; Home/End focus the first/last.
- Ctrl-Left/Right move it one place. Ctrl-Shift-Left/Right move it to
  the beginning/end. Its original one-based index moves with it.
- Tab again to edit the space-separated indexes. Omit indexes to remove
  parts, repeat them to duplicate parts. Inclusive ranges work in either
  direction: `3-1 3` means `3 2 1 3`. No separators are inserted.
- Both methods update the filename live. Editing the filename directly
  creates a new set of tokens. Enter stages the result, Esc cancels.

For `Trip-07.jpg`, tokens are `Trip` (1), `-` (2), `07` (3).
`3 2 1` gives `07-Trip.jpg`; `3 1 1` gives `07TripTrip.jpg`.

### Examples

Each row starts in a fresh directory with just the indicated file. Run
`ocd mrn --noui --dry-run "RULES"`, substituting the middle column, to preview it.
These rows double as CLI test fixtures.

<!-- mrn-examples -->
| Input | RULES | Output |
|---|---|---|
| `Hello World.TXT` | `s l,r s u` | `hello_world.TXT` |
| `abc.txt` | `r 'b' ''` | `ac.txt` |
| `Notes.md` | `em 'txt'` | `Notes.txt` |
| `a.tar.gz` | `er,s u` | `A.TAR` |
| `café.txt` | `d 0 3,i end '!'` | `é!.txt` |
| `Track_07.mp3` | `s l,r u s,p '{a} {n}' '{2} {1}',i end '-FINAL'` | `07 track-FINAL.mp3` |
| `20240229 Trip - 7.txt` | `p '{D} {X} - {N}' '{3} {2} {1}'` | `7 Trip 2024-02-29.txt` |
| `pilot 7.mkv` | `p '{A} {N}' 'S01E0{2} - {1}.final'` | `S01E07 - pilot.final.mkv` |
| `Clip.mp4` | `p '{X}' '{sng10+2,3}-{1}'` | `010-Clip.mp4` |
| `Mix.wav` | `p '{X}' '{rng5-5,3}-{1}'` | `005-Mix.wav` |
| `Hello_World-Test.TXT` | `s l n` | `helloworldtest.TXT` |
| `HTTPServer007.log` | `s c n` | `httpServer007.log` |
| `S01E02-MyShow.mp4` | `s l u` | `s_01_e_02_my_show.mp4` |
| `helloWorld__BLUE-fox.txt` | `s t` | `Helloworld__Blue-Fox.txt` |
| `Rock & Roll.mp3` | `s l d` | `rock-&-roll.mp3` |
| `Part-01.txt` | `r d p` | `Part.01.txt` |
| `20240229 Summer Trip.JPG` | `tss e p,p '{D} {X}' '{2}',s l u,em 'jpg'` | `2024-02-29/summer_trip.jpg` |
| `20240315 Notes.txt` | `tss p` | `2024-03-15/20240315 Notes.txt` |
<!-- /mrn-examples -->

For a larger collection, start with a preview. These are independent examples:

```sh
ocd mrn --noui --dry-run 's l' '*.MP3'
ocd mrn --noui --dry-run --recurse 's l u'
ocd mrn --noui --dry-run --git 'r s u'
ocd tss --dry-run --extensions .heic,mov --source path
```

To try undo in a scratch directory containing `One File.txt`:

```sh
ocd mrn --noui --dry-run --undo 'r s u'  # preview only; no undo.sh yet
ocd mrn --noui --yes --undo 'r s u'      # rename and record the operation
sh undo.sh                    # restore One File.txt
```

Inspect the script before running it from the same directory. Move it
aside before requesting another undo script.

## TSS: Time Stamp Sorter
TSS uses the same [verbosity levels](#verbosity) as MRN. It sorts images into date directories. By default it matches the final extension
against `jpg`, `jpeg`, `tif`, `tiff`, `webp` and `png`, ignoring ASCII case.
For example, `photo.JPG` qualifies, but `photo.notjpg` and `photo.jpg.bak` do not.

TSS skips files and subdirectories whose names start with a dot. With
`--recurse`, it never descends into those subdirectories. An explicitly
selected root such as `ocd tss --dir .photos --recurse` is still searched.

Use `--extensions` to **replace** the default list. Repeat the option or
separate extensions with commas. A leading dot is optional. Only the final
extension is matched; TSS preserves the original filename and capitalization.

```sh
ocd tss --extensions jpg,png
ocd tss --extensions .heic,AVIF --extensions mov --source path
```

By default TSS tries `path`, `exif`,
then `filesystem`. Use `--source` to replace that list. Repeat the option or
separate values with commas. The first occurrence of each source determines
its priority. TSS stops at the first usable date and skips images with none.

```sh
ocd tss --source exif                      # Only trust EXIF
ocd tss --source exif,path                 # Prefer EXIF, then try the path
ocd tss --source exif --source path        # Same order
```

Filesystem dates use creation time, not modification time. TSS ignores
files created today (local time) for this source, even when explicitly
selected. A recently copied file may have lost its original creation time.

The `path` source recognizes two common patterns:
- `YYYY?MM?DD` (years 1000–2099, each `?` is an optional non-digit),
- `DAY MONTH YEAR` where `DAY` may be 1-31 and `MONTH` is the case-insensitive
  English name of the month or its three-letter abbreviations.

By default, TSS checks the filename first, then each directory in the absolute path,
nearest first, including ancestors above `--dir`. A date must fit in one
component: `2024/03/15` does not count. If no component contains a date,
TSS tries the EXIF `DateTimeOriginal` tag. It accepts the standard
`YYYY:MM:DD HH:MM:SS` format (including a trailing NUL) and tries
`dateparser` for nonstandard timestamps. If the tag is missing or unreadable,
TSS falls back to filesystem creation time.

The `path` source uses the first candidate it finds. If it is not a valid calendar
date, TSS reports the date and path and stops before moving any files. For
example, `trip-2023-02-29-to-2024-03-01.jpg` is an error, not a March photo.
This includes out-of-range months and days such as `2024-13-01` or `2024-01-32`.
TSS groups files in `YYYY-MM-DD` directories directly under the selected
root, even during recursive sorts. Files already in their destination
directory are left alone. If a different file would overwrite one of them,
TSS rejects the whole plan, including in `--dry-run`. A required date folder
must be absent or an existing directory, not a regular file or symbolic link.
OCD checks these folders before displaying the plan or moving any files.

## PKB: Personal Knowledge Base Utilities

### Bookmark cleaner

```text
Usage: ocd pkb bmcleaner <INPUT> [OUTPUT] [LOG]
```

The bookmark cleaner reads a Markdown file and adds page titles to untitled
bookmark-list links. A bare list entry is recognized only when its URL starts
with `https://`; an empty-title Markdown link such as `[](http://example.com)`
uses its contained URL as written. `OUTPUT` defaults to `output.md`, and `LOG`
defaults to `bmcleaner.log`. Existing titled links and non-link text are
preserved. Exact Hacker News, X, and Reddit hosts use fixed short titles; other
pages are fetched with bounded concurrency and a 10-second request timeout.

Input, output, and log paths must identify three distinct files. Output and log
content is written to temporary files in the destination directories and is
published only after processing succeeds. Existing regular output and log files
are overwritten, preserving the historical behavior and their permissions. The
log is published first and the primary output last, so a log publication failure
does not replace the output. Directories and symbolic links are rejected as
destinations. Retrieval failures are non-fatal: their links receive a
`TITLE UNKNOWN` title and details are written to the log. Filesystem, setup, and
publication failures are fatal and return a nonzero exit status.

### URL downloader

```text
Usage: ocd pkb dlurl [OPTIONS] <URL>
```

Downloads a webpage as portable Markdown with local images, in a new
title-slug/URL-hash folder below `--output` (default: the current directory).
The article is selected and cleaned before images are downloaded, and the
result is formatted with `rumdl`, which must be installed. Options, policies
and failure behavior are documented in
[`crates/dlurl/README.md`](crates/dlurl/README.md).

## Development

The repository is a Cargo workspace: `crates/ocd` builds the `ocd` binary and
`crates/dlurl` is the library behind `ocd pkb dlurl`. Lints, formatting, the
pinned toolchain and dependency versions are set once at the workspace root and
apply to every crate. Run `make check` for the first three checks below, or
use `make fmt` to apply formatting.

```sh
cargo fmt --all --check
cargo lint              # clippy, whole workspace, all targets, -D warnings
cargo test --workspace --locked
make complexity         # rank functions by cognitive complexity
```

### Testing and coverage

Add grammar examples to `mrn/language_tests.rs` using `parse_program`,
not a generated parser. Diagnostics tests use the same boundary. Run
the README examples in the marked table with `cargo test --test cli readme::`.

To reproduce the Coverage job with the repository toolchain:

```sh
rustup component add llvm-tools-preview
cargo install --locked --version 0.9.2 cargo-llvm-cov
make coverage
```

Open `target/coverage/html/index.html` for annotated source or read
`target/coverage/summary.txt`. CI publishes the summary and a
`workspace-coverage` artifact (14 days). The report excludes generated
`mrn_parser.rs`, not the handwritten lexer or parser adapter. Inline unit
tests can contribute to these counts. Compare like platforms and toolchains;
coverage is informational, not a minimum percentage. Failed tests or report
generation still fail the job.
