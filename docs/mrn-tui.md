# MRN terminal interface

[Phase 6 · #48](https://github.com/igaray/ocd-cli/issues/48) — implemented on
`phase-6-tui`, under manual testing. This document describes the current
editor. [Pending work](#pending-work) collects the remaining proposals and
validation tasks.

**The two panels are the review.** Type a program, inspect the final paths
and press Enter to apply exactly that plan. There is no separate review
screen or confirmation prompt. To try the editor without writing files:

```sh
ocd mrn --dry-run -d ./photos -r
```

Type `s l` to lowercase stems. Add `,r`: the last valid names stay on
screen, but ERROR blocks execution. Finish with ` s u` to replace spaces
with underscores. No Enter is needed to refresh the preview.

```text
╭────────────────────────────────────┬───────────────────────────────────╮
│ 1 Hello World.TXT                  │● hello_world.TXT                  │
│ 2 My Notes.txt                     │● my_notes.txt                     │
│ 3 archive.zip                      │○ archive.zip                      │
╰────────────────────────────── 1/3 ─┴───────────────────────────────────╯
READY    CHANGES: 2    FILE                  DRY SORT: EXT ↑    ./photos
› s l,r s u
```

## Launch and batch compatibility

| Invocation | Behavior |
| --- | --- |
| `ocd mrn` | Open the editor with an empty program. |
| `ocd mrn -d photos -r 's l'` | Select recursively and prefill the program with the caret at the end. Even invalid programs are editable. |
| `ocd mrn 's l' '*.TXT'` | Prefill the program and positional glob. |
| `ocd mrn --dry-run 's l'` | Start with Dry run enabled. Enter finishes a ready preview without writes while this option is on. |
| `ocd mrn --noui 's l'` | Run in batch mode, with normal confirmation unless `--yes` is supplied. |
| `ocd mrn --batch --dry-run 's l'` | Run a batch dry run. |

Scripts must explicitly use **one** of `--noui` or `--batch`. Both require
a program and are now equivalent. Without either flag, nonterminal stdin
or stdout produces an error, not an automatic batch run. In the TUI,
`--yes` never authorizes execution and `--silent` affects reporting, not
the display. The former `o` instruction and its prompts have been removed;
use [F4](#f4-edit-filename-and-reorder) for individual exceptions instead.

The TUI uses the [MRN language](../README.md) without the shell's outer
quotes. Standalone `ocd tss` is unchanged. In MRN, `tss` is a files-only
instruction: `tss p,d 0 9,s l u` maps `20240229 Summer Trip.jpg` to
`2024-02-29/summer_trip.jpg`. A missing date skips only that instruction.
Previewing creates no folders and never sorts rows by their destinations.

## Main editor

Original and final paths are relative to the selected root. Rows stay
aligned in collection order, including unchanged inputs. The one-based
index counts sources, not successful matches or generated sequence numbers.
The bottom border shows current/total position (0/0 when empty).
Sorting and rescanning keep the inspected source selected by path. Changing
roots or losing that source selects the first available row.
The separator spans the full list height. Long paths clip from the left
to retain the basename. Control characters are escaped.

The selected row has a black background across both columns and white text.
Changed results initially appear green. After the program has been stable for
250 ms and the preview is available, a background worker compares every
changed path, including offscreen rows. Unchanged and excluded rows have
nothing to highlight. Red text marks removals in the original and green text marks
additions in the result. The row background stays unchanged. Use F2 to
inspect whitespace changes against colored backgrounds. Unchanged portions
return to the normal row style. No padding or deletion
markers are inserted into filenames. A move within a name can appear as a
removal and an insertion. F4's interactive token editor has no diff view.

Highlights are display-only. They never gate Enter, rerun instructions or
read files. A new preview revision discards stale results and cancels old
collection work between files. The comparison uses Myers on extended
grapheme clusters with a per-pair time budget; unusually expensive pairs
can have coarser highlights. This does not change MRN character offsets.

There is no arrow marker. Other text uses terminal defaults. The borderless status row reserves space for
state, change count, mode, filter, Git, undo, dry run, sort and direction.
The root is right-aligned, keeping its tail visible. ERROR is red.

| Key | Action |
| --- | --- |
| Printable characters, including `?` and `q` | Insert into the program. |
| Left/Right, Home/End, Backspace/Delete | Move or edit the caret by grapheme cluster (MRN rule offsets still count Unicode scalars). |
| Ctrl-A/E, Ctrl-B/F | Start/end, previous/next character. |
| Ctrl-H/D | Delete previous/next character. |
| Alt-B/F | Previous/next word. |
| Ctrl-U/K, Ctrl-W, Alt-D | Cut to start/end, previous whitespace-delimited word, or through next word. |
| Ctrl-Y | Paste the last program cut. These Readline bindings also work in Diagnostics and Help; F4 has a separate cut buffer. |
| Ctrl-Left/Right | Jump between instruction starts in the editor, Diagnostics and Help. Invalid rules use whitespace-separated words instead. |
| Up/Down | Inspect rows by default. With [history](../README.md#local-program-history), recall older/newer programs; Down past the newest restores the draft and caret. |
| Alt-Up/Down | Inspect rows with or without history. F2 keeps plain file arrows. |
| Page Up/Down | Move by the visible listing height. |
| Ctrl-Home/End | Select the first/last file. |
| Shift-Up/Down | Previous/next changed row in the displayed preview, also in F2. Stops at the ends. |
| Ctrl-X / Ctrl-L | Toggle exclusion of this row / include all, also in F2. |
| F6 / Shift-F6 | Next/previous conflict, also in F2. |
| F1 | Edit options and browse directories. |
| F2 | Toggle live diagnostics and the selected file’s trace. |
| F3 | Inspect the selected paths. |
| F4 | Correct or reorder the selected input filename. |
| F5 | Toggle MRN help. |
| Ctrl-R | Rescan the collection, clearing per-file corrections. |
| Enter | Apply a ready plan or finish a dry run. |
| Esc | Close all panels, or leave the editor if none are open. |
| Ctrl-C | Quit before execution, including from a panel. |

Bracketed paste is one edit. A single trailing LF, CR or CRLF is stripped;
other control characters and multiline input are rejected. Pasting or
holding Enter cannot submit a plan. A screen too small to review disables
execution and displays a resize message.

Press F1–F5 from any panel to switch directly. An unavailable target
(for example F4 after DONE) leaves the current panel open. Switching
does not accept, discard or execute edits. F1 and F4 retain their drafts,
including browser position and token order. Esc closes all panels and discards unaccepted drafts, including suspended
ones. The program, accepted options and staged corrections remain. Accepting a scope change clears
the old collection's filename draft along with its staged corrections.

### Panel layout

Minimum terminal size: 72 × 20. Smaller screens display the current and
minimum dimensions. Esc or Ctrl-C quits; resizing restores the draft.
The bottom two rows always show status and program. The listings share a rounded frame and center divider. All panels start
immediately below the top border, inside the frame. Options is horizontally
centered; the others use the full interior width. Diagnostics
and Details fit their contents; Page Up/Down scroll Diagnostics, Up/Down scroll Details. The directory
browser uses the full available panel area.

### F5 Help

The scrollable reference covers instructions, case and separator operands,
match patterns, captures, generators, date folders and F4 editing. Use
Up/Down or Page Up/Down to scroll, Ctrl-Home/End to jump. The centered
72-column reference never reflows. At minimum size the 68 columns inside
the border still fit every line. A scrollbar shows your position.

Type or paste to edit the main program while reading Help. Space inserts
a space; Home/End move the caret. Enter never applies the plan here.
F5 toggles Help and can return to a suspended draft. Esc closes all panels.

### F2 Diagnostics

F2 shows `checking program` while evaluation is pending, then `valid program`
if the check succeeds. For invalid rules it shows the relevant
part of the program, a pointer, an explanation and any available help.
The excerpt accounts for display widths and clips long rules around the
error. The TUI omits the CLI's source header, line numbers and offsets.
Planning failures and conflicts also appear here, even for off-screen rows.

The title shows the selected row and collection size. Below the diagnostic,
the table shows the original relative path, any staged correction, then
the working path after each instruction. For example:

```text
valid program

#  Instruction  Result
────────────────────────────────────────────────────────
   Original     summer.JPG
   Edited       20240229 Trip.JPG
1  tss p        2024-02-29/20240229 Trip.JPG (path)
2  d 0 9        2024-02-29/Trip.JPG
3  s l          2024-02-29/trip.JPG
4  em 'jpg'     2024-02-29/trip.jpg
```

The parser preserves the instruction spelling and measures the widest
instruction in terminal cells. Only instructions too wide to leave room
for the result wrap. The instruction at the program caret is highlighted.
A separate worker compares its input and output, independent of the listing
worker. Dark red marks removals on the preceding row (Original or Edited for
the first instruction); dark green marks additions on the active result.
Ctrl-Left/Right changes the transition without restarting the program
settling timer. Notes, errors and unreached results are not diff inputs.
Green means changed **from the previous row**; dim means unchanged.
Each successful `tss` shows its recorded winner: `(path)`, `(EXIF)` or
`(filesystem)`, even if the folder stays the same. A miss keeps the prior
folder but does not inherit its label.
Skipped steps add `(no match)`, `(no date)` or `(directory)`. Intermediate
names need not be valid destinations; `(empty)` marks an empty result.

| Key | While Diagnostics is open |
|---|---|
| Type, paste, Backspace, Delete | Edit the program and refresh the preview and trace together. |
| Up/Down | Inspect another file in preview order. |
| Shift-Left/Right | Scroll long results horizontally without moving the caret. |
| Left/Right, Home/End | Move the program caret by character or to the start/end. |
| Ctrl-Left/Right | Jump between instruction starts and highlight the active instruction. |
| Page Up/Down, Ctrl-Home/End | Scroll vertically by page or jump to the top/bottom. |
| Enter | Never execute. |
| F2 / Esc | Toggle Diagnostics / close all panels. |

Syntax errors show only the diagnostic, never a previous trace or a parsed
prefix. Evaluation stops at the first failure in instruction and file order.
The failing cell shows `ERROR`; unreached cells are blank, including on
other files. Final-name validation and preflight errors leave all completed
steps visible. The diagnostic above the table applies to the whole collection.

Each preview retains match ranks for sequential generators, random values,
digests and resolved date assignments (including misses) as needed. Opening
F2 replays the selected source with these inputs, not the collection. It
doesn't read files, draw new random numbers, or replace the reviewed plan.
Only one source's intermediate strings are cached. Editing the program
still evaluates the collection normally; execution requires a fresh Enter
in the main editor.

### F3 Details

Inspect unclipped relative paths with aligned labels and wrapped values.
An Edited row appears only for a staged correction. Last valid identifies
a retained result rather than a current final path.

```text
Original    odd.jpg
Edited      Trip-7.jpg
Final       7 Trip.jpg
```

## Exclusions and conflicts

Markers appear before the destination in the right pane. Row numbers stay on the left.

| Marker | Meaning |
| --- | --- |
| ○ | Unchanged in the displayed comparison. |
| ● | Changed in the displayed comparison. |
| ⊘ | Excluded. Both columns show the original path, dimmed. |
| ⊗ | Conflict in the current plan. Execution is blocked. |

Ctrl-X toggles the selected row without advancing. Ctrl-L includes all.
The bottom-left border counts remembered exclusions, including paths hidden
by a filter. They follow exact original paths through sorting, filtering
and rescans within the same root. Changing roots, starting a fresh operation
after DONE, or exiting clears them. They aren't saved to disk.

Excluded rows keep their listing indexes but skip every instruction,
including generators, hashes and date sorting. For example, excluding
Beta from Alpha, Beta, Gamma with `p '{X}' '{sng}-{1}'` produces
`1-Alpha`, `Beta`, `2-Gamma`. F4 can still stage a correction; it stays
inactive until reinclusion. Rescans still clear corrections. F2 and F3
identify excluded rows instead of showing a transformation that won't run.

Exclusion never frees a destination or permits moving an excluded child by
renaming its parent. The excluded row keeps ⊘; the conflicting move shows
⊗. F6 and Shift-F6 wrap through affected included rows in listing order,
including conflicts beyond the summary limit. Use F2 for the reason and
instruction trace, F3 for the proposed destination. The main comparison may
still show the last valid result during ERROR. Recheck numbering and
destinations before pressing Enter on a fresh READY plan.

## F1 Options

One fixed 70 × 16 panel replaces separate scope and sort dialogs. Directory is a selector; Filter and Extensions are
text fields. A rounded border identifies the active group, reverse video
marks focus and disabled controls are dimmed. This example shows a
recursive dry run, not the launch defaults.

```text
Directory  ./testdata
Filter
Extensions jpg,jpeg,png

SELECTION                TRAVERSAL                  EXECUTION
(*) Files                ( ) Current directory      [x] Dry run
( ) Directories          (*) Recursive              [ ] Git
( ) All                  ( ) Depth  3               [ ] Undo script
SORT                     ORDERING                   OUTPUT
(*) Extension            [ ] Reverse                ( ) Silent
( ) Name                 [x] Directories first      (*) Normal
( ) Path                 [x] Natural sorting        ( ) Summary
( ) Size                 [ ] Case sensitive         ( ) Detailed
( ) Created                                         ( ) Debug
( ) Modified                OK             RESET
```

### Directory browser

Options opens on Directory. Enter opens the folder browser without
changing the process working directory. It lists directories, including
hidden ones, but does not descend through directory symlink entries.

| Key | Browser action |
| --- | --- |
| Up/Down, Page Up/Down, Home/End | Highlight a directory. |
| Enter / Right | Open the highlighted folder. Enter on `.` selects the current folder. |
| Left / Backspace | Go to the parent, highlighting the folder just left. |
| Space | Select the highlighted folder without descending. |
| Esc | Cancel Options and return directly to the main editor. |

Selecting a folder accepts the entire Options draft and returns directly
to the preview. If validation fails, Options stays open at the invalid
field. Only a separate Enter in the main editor can apply the plan.

### Keys and validation

Tab/Shift-Tab cycle through enabled fields, groups and buttons. Left/Right
move between adjacent groups or within text. Up/Down change radio choices
or move among checkboxes. Space toggles a checkbox. Ctrl-U clears the
active text field. Depth opens a positive-integer editor.

Outside text fields, type a red mnemonic to focus a group without changing
it: **S** Selection, **T** Traversal, **E** Execution, **R** Sort (also B),
**O** Ordering, **P** Output. Alt+letter also works from text fields.
A radio group has one Tab stop. Inactive controls retain their draft values.

Except on Directory, Enter accepts the draft, even when RESET has focus.
Space activates the focused button. RESET restores the launch configuration
in the draft, not factory defaults. Esc discards the draft. Invalid paths,
globs, extensions or depths keep the panel open with the offending control
focused. Program incompatibilities such as `tss` with Directories appear
in the main preview.

### Effect on the preview

- **Selection:** changing root, mode, glob, extensions or traversal rescans.
  A glob supersedes traversal. Extensions apply only to Files. The program
  and caret survive, but a new scan clears manual corrections.
- **Sort and ordering:** reorder the existing snapshot, recompute sequence
  numbers and keep source-specific corrections and random draws. Siblings
  sort within their parents; subtrees stay together even in reverse.
  Missing dates sort last. Created uses date inference for images.
  Directories first and Natural sorting invert `--mix-dirs` and `--lexical`.
- **Execution:** Git, Undo script and Dry run recheck the reviewed plan
  without regenerating destinations. Turning off Dry run does not execute.
- **Output:** changes affect the report only. Cancel or an unchanged draft
  leaves the preview alone.

## F4 Edit Filename and reorder

Open the selected input basename, including its extension, in a single-line
editor. Enter stages a correction; Esc discards this draft. Ctrl-R inside
the panel restores the original name; Enter then removes the correction.
F3 includes an Edited row when applicable. After DONE, rescan before editing.

- Ctrl-A/E: start/end. Ctrl-B/F: back/forward one character.
- Ctrl-H/D: delete before/at the cursor. Alt-B/F: previous/next word.
- Ctrl-U/K: cut to start/end. Ctrl-W: cut the preceding whitespace-delimited
  word. Alt-D: cut through the next word. Ctrl-Y: paste the last cut.
- Home, End, arrows, Backspace, Delete and single-line paste also work.

Below Edit filename, Reorder shows the stem as selectable tokens with
stable one-based indexes below them. Each alphanumeric run and each
individual separator (including spaces shown as ␠) is a token. Files keep their final extension separate. Directories use the full
name: `Cap. 1` gives `Cap`, `.`, `␠`, `1`. The same distinction applies
to MRN instructions: `em` and `er` skip directories. Tab cycles filename → tokens → indexes; Shift-Tab
reverses. Left/Right focus, Home/End jump, Ctrl-Left/Right shift one
place and Ctrl-Shift-Left/Right move to the corresponding edge.

The index editor accepts whitespace-separated indexes with omissions and
repetitions. Inclusive ranges use a hyphen with no spaces: `1-3` selects
`1 2 3`, `3-1` reverses them and `3-1 3` repeats token 3. Both endpoints
must be valid original indexes. Visual moves expand ranges to individual
indexes. Concatenate exactly, without adding separators. Token moves
rewrite the indexes and both methods update the filename live. Invalid or
empty orders keep the last valid result but block OK. Editing the filename
directly rebuilds the tokens. Enter activates OK from any area.

```text
╭────────────── Edit filename ──────────────╮
│ › Trip-07.jpg                            │
╰──────────────────────────────────────────╯
╭───────────────── Reorder ────────────────╮
│ Trip   -   07                            │
│  1     2   3                             │
│                                          │
│ › 1 2 3                                  │
╰──────────────────────────────────────────╯
                     OK
```

For this example, `3 2 1` gives `07-Trip.jpg`; `3 1 1` gives
`07TripTrip.jpg`. Shift-Tab cycles backwards. The focused token and its
index are highlighted together. Both text fields support the editing
bindings above. The panel is 11 rows high. A correction must be
a single filename, not a path. An empty main program can apply corrections
alone.

### How corrections enter the interpreter

F4 edits the input to instruction one, regardless of when the user types
the program. It reopens the staged basename, not the last preview. There
is no post-program override. See the [worked example and correction
lifetime](../README.md#manual-filename-corrections).

| Operation | Source of the name or data |
| --- | --- |
| Discovery, glob and extension filtering, sorting (including Created) | Original paths and metadata, before corrections. |
| Initial working name | Staged basename keyed by original path, otherwise the original basename. The original entry type determines whether to split off an extension. |
| Text rules and pattern matching | Current working stem, including all preceding edits. |
| `tss p` | Current working filename, then any assigned date folder and original ancestors. |
| `{sha}`, EXIF and filesystem date lookup | Original physical source, never a proposed path. |
| Execution and undo | One original-to-final move per changed source; the journal reverses completed moves. |

A changed F4 submission invalidates the current preview. Each evaluation
starts afresh, applying each instruction to the ordered collection before
moving to the next instruction. Never feed the previous preview back into
the interpreter. For example, with `p 'Track {N}' 'Song {sng,2}'`:

| Source in collection order | Before correction | After correcting `Track 03x.mp3` to `Track 03.mp3` |
| --- | --- | --- |
| `Track 01.mp3` | `Song 01.mp3` | `Song 01.mp3` |
| `Track 02.mp3` | `Song 02.mp3` | `Song 02.mp3` |
| `Track 03x.mp3` | `Track 03x.mp3` | `Song 03.mp3` |
| `Track 04.mp3` | `Song 03.mp3` | `Song 04.mp3` |

The third source now consumes a sequence number. The fourth destination
changes even though its source and position did not. The entire resulting
plan must pass preflight again, including collisions outside the viewport.

## Preview, execution and safety

The preview worker reads and computes; it never executes. Each program
edit invalidates readiness immediately. The worker coalesces requests
and the editor ignores earlier revisions, even after deleting and retyping
the same text. Navigation and resize only redraw. Evaluation starts with
the original ordered snapshot plus corrections, never the previous result.

Random draws are tied to the source, instruction position, occurrence and
range within a scan. A digest is cached for the original file within one
evaluation. A retained preview is display-only. An off-screen collision,
occupied target, unsafe directory or failed lookup can block the whole plan.

| State | Enter in the main editor |
| --- | --- |
| CHECKING | No action. Enter is never queued. |
| ERROR | No action. Inspect the problem with F2. |
| READY without changes | No action. |
| READY with changes | Recheck and apply once, or finish a dry run. |
| DONE | No action. The completed comparison is read-only. |

A fresh Enter rechecks source metadata, shared preflight and applicable
undo constraints without expanding the selection or regenerating names.
A stale plan requires a refresh and another review. These checks reduce
races; they do not make the operation atomic.

The shared executor records completed moves and newly created directories
in the journal. On failure, execution stops; there is no automatic rollback.
With undo enabled, the script covers recorded effects even after a partial
failure. Preview, cancellation and dry runs do not create undo scripts.
The terminal is restored before reporting results or errors.

During real execution a progress bar replaces the status line, leaving the
reviewed paths and program visible. It counts journaled moves, not directory
creation or unchanged rows. For example:

```text
APPLYING 12/24   50% ████████████████████────────────────────
```

### Continue with another folder

After a successful rename, DONE keeps the completed comparison on screen.
Enter cannot repeat it. Use F1 then Enter to browse to another folder,
then Space to select it and close Options. Review the new preview before
pressing Enter to apply. The program and settings carry over. Ctrl-R or
editing the program rescans the current folder. Esc exits. Dry runs still
finish immediately. With undo enabled, move the previous `undo.sh` out of
the working directory before the next run; OCD never overwrites it.

## Design references

The original proposal compared published workflows, not benchmark results.
[regname](https://github.com/linkdd/regname) informed immediate keyboard
operation, [Renux](https://github.com/andrianllmm/renux) per-file exceptions,
[renametui](https://github.com/n8henrie/renametui) synchronized review and
conflict checks, and [goren](https://github.com/mikelexp/goren) the decision
to keep a single program rather than a dialog per instruction.

## Pending work

- [Program editing, completion and contextual help](#program-editing-completion-and-contextual-help)
- [Scope, exclusions and selection persistence](#scope-exclusions-and-selection-persistence)
- [Inspection, navigation and conflict details](#inspection-navigation-and-conflict-details)
- [Reorder conveniences](#reorder-conveniences)
- [Copy command, history and presets](#copy-command-history-and-presets)
- [Preview responsiveness and caching](#preview-responsiveness-and-caching)
- [Deferred interface ideas](#deferred-interface-ideas)
- [Validation and performance targets](#validation-and-performance-targets)

These are proposals and follow-up checks, not current shortcuts or release
commitments. The directory browser, execution progress and per-file reorder
are already implemented.

### Program editing, completion and contextual help

Consider argument hints, contextual F5 help,
mnemonic completion and templates with Tab stops. Show ambiguous choices
without modifying text. Respect quoted commas and generators such as
`{sng10+2,3}`; never insert punctuation during ordinary typing.

### Scope, exclusions and selection persistence

Consider a named `--glob` for launching without a positional program; reject
two glob sources. Add directory completion, filter history and optional sort
shortcuts using the same F1 settings.

### Inspection, navigation and conflict details

Consider a stacked narrow layout, clearer previous-result labels, inline hints and
empty/no-change feedback without adding permanent screen clutter.

### Reorder conveniences

Consider a position indicator for long token lists.
Keep reorder local to a single file; the old collection-wide prompt and
automatic reuse of permutations are not planned.

### Copy command, history and presets

Export a shell-quoted equivalent batch command for reproducible programs
and options. Explain when F4 corrections, exclusions or random values cannot
be reproduced by that command. Copying commands, presets and text undo are
deferred. [Phase 6D](mrn-history.md) implements only opt-in recording and
program recall. Recall neither restores settings nor executes a plan.

### Preview responsiveness and caching

Investigate cancellation of superseded work, bounded queues, early display
of computed names while safety checks finish, and progress for slow preview
work. None of these should enable Enter before validation completes. Reuse
hashes across compatible evaluations only with reliable source identity
and freshness checks.

### Deferred interface ideas

The built-in bindings are defined by context in `tui/keymap.rs`. A user
configuration file for custom bindings is still deferred. A visual rule builder, a general file browser beyond the
directory selector, and in-UI filesystem undo/redo are outside the current
scope. A separate log view was proposed; there is no commitment to add a
tracing subscriber or event system.

### Validation and performance targets

- Compare ready previews against batch MRN with fixed generator values,
  including README examples. Check that a prefilled ready program needs
  only Enter and that typing `s l,r s u` then Enter takes ten keystrokes.
- Stress rapid delete/retype, stale hash results, scope changes during
  scans, pasted newlines and late changes to sources or destinations.
- Exercise duplicate basenames, off-screen conflicts, exclusions and
  renumbering, partial Git failure, cancellation with undo and repeated
  folder sessions. Verify that only completed effects are journaled.
- Check 80 × 24 and narrow terminals, resize, long paths, wide and combining
  characters, redirected streams and terminal restoration on failure.
- On a documented reference machine, measure p95 edit-to-visible-result
  for `s l,r s u` on 1,000 cached names. Target under 50 ms. For 100,000
  names or cold hashes, target input echo and pending state within 50 ms.
  Measure completed safety checks separately. These are targets, not results.
