# MRN TUI — first release

First implementation for [#48](https://github.com/igaray/ocd-cli/issues/48), under manual testing.
**One editor, one synchronized list, one reviewed plan.** Ratatui presents
the existing MRN engine. No new language or standalone TSS interface.

## Start

`ocd mrn` opens the editor. A supplied program prefills it, even if invalid.
CLI options supply the initial selection and order. Without an
interactive terminal, fail with a `--noui` example rather than changing modes.
This is a breaking change: scripts must use `ocd mrn --noui 's l'`.
`--batch` and `--noui` are equivalent. The `o` instruction has been removed.

## Edit and review

```text
> 1  20240229 Summer Trip.jpg      2024-02-29/summer_trip.jpg
  2  notes.jpg                     notes.jpg

STATUS: READY    CHANGES: 1    FILE FILTER: *.jpg                  SORT: EXT ↑         ./photos
› tss p,p '{D} {X}' '{2}',s l u▏                                 
```
- two file listing panels side by side
- one status bar with information
- one input area
- Show every source in collection order, including unchanged rows. 
- Use relative paths, not just basenames. 
- Focus starts and stays in the single-line program. 
- Printable keys insert text.
- Up/Down inspect rows without moving the caret; 
- F1 toggles scrollable instruction and pattern help, including inside Options.
- F3 shows the full pair. Press F2 on ERROR for a diagnostic dialog.
- Esc closes a detail view first, otherwise cancels. 
- Restore the terminal on every exit.
- Ctrl-R rescans. 
- Neither typing nor scrolling adds files.
- Reserve borderless fields for mode, filter, Git, undo, dry run, sort, status and changes. Right-align the root, preserving the path tail.
- If the terminal cannot show the action and current state, disable apply.
- Ignore one trailing line ending on paste. Reject multiline paste; paste and key repeats can never apply.

## F5 Edit filename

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
individual separator (including spaces shown as ␠) is a token. Keep the
extension separate. Tab cycles filename → tokens → indexes; Shift-Tab
reverses. Left/Right focus, Home/End jump, Ctrl-Left/Right shift one
place and Ctrl-Shift-Left/Right move to the corresponding edge.

The index editor accepts whitespace-separated indexes with omissions and
repetitions. Concatenate exactly, without adding separators. Token moves
rewrite the indexes and both methods update the filename live. Invalid or
empty orders keep the last valid result but block OK. Editing the filename
directly rebuilds the tokens. Enter activates OK from any area.

Corrections belong to original source paths, not row numbers. They survive
program edits and sorting, but a rescan (including scope changes) clears them.
Selection, ordering, file reads and undo use the original files. A corrected
name seeds the interpreter before the first instruction. For example, edit
`odd.jpg` to `Trip-7.jpg` and run `p '{A}-{N}' '{2} {1}'`: only the move
from `odd.jpg` to `7 Trip.jpg` is planned. No intermediate file is written.

## When Enter is safe

Every edit immediately invalidates the previous result. Evaluate the whole
program from original inputs. Ignore late results even after delete/retype.
Keep random draws stable for unchanged generators per source; navigation
never reevaluates. Show ERROR for invalid rules or conflicts, including off-screen conflicts. No writes during preview.

| State | Enter |
|---|---|
| Empty without corrections, unchanged, scanning or evaluating | Do nothing; never queue apply |
| Invalid, failed or unsafe | No action; F2 opens the diagnostic |
| Ready with changes | Apply the displayed plan once, or finish a dry run |


Only a fresh Enter in the main editor authorizes a ready plan. No second
confirmation; `--yes` never auto-applies. Recheck source freshness and shared
preflight without regenerating names. If stale, require refresh and another
review. Use the normal executor and journal; report partial failures after
restoring the terminal. During real execution, replace the status line with a
progress bar. Count journaled moves, not directory creation or unchanged rows.
Keep the reviewed paths and program visible. `--silent` affects the report, not the screen.

After a successful rename, DONE keeps the completed comparison on screen.
Enter cannot repeat it. Use F4 then Enter to browse to another folder,
Space to select and Enter to accept Options. Review the new preview before
pressing Enter to apply. The program and settings carry over. Ctrl-R or
editing the program rescans the current folder. Esc exits. Dry runs still
finish immediately. With undo enabled, move the previous `undo.sh` out of
the working directory before the next run; OCD never overwrites it.

## F4 Options

One centered panel with rounded Ratatui borders (78 x 22 minimum), with three text fields and
six groups. Only the focused group has a border. Reverse video marks focus;
(*) selects one option, [x] toggles an independent flag. Dimmed controls
retain draft values but are skipped during navigation.

```text
Directory    ./testdata
Filter
Extensions   jpg,jpeg,png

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
( ) Modified

                            OK             RESET
```

Focus starts on Directory.
  Enter opens the directory browser. Use Up/Down to highlight folders,
  Enter to descend, Left to go up, Space to select or Esc to go back.
  Selecting a folder focuses OK; press Enter to update the preview. Outside text fields, type a red letter to focus
its group. Alt+letter also works from text fields. Neither changes settings:
S Selection, T Traversal, E Execution, R Sort (also B), O Ordering, P Output.

Tab and Shift-Tab move between fields and groups; Left/Right change groups
in the same row. Up/Down select a radio option or navigate checkboxes.
Space toggles the focused checkbox. Ctrl-U clears the current text field.
Outside Directory, Enter accepts (OK). Esc abandons the draft. Focus RESET and press Space to reset.
Reset restores the launch configuration, not factory defaults. It does
not close the panel. The main editor keeps its text and caret.

A glob takes precedence over traversal. Extensions are active only in Files
mode. Directory, glob, extension and depth errors stay in the panel and
focus the offending field. Program incompatibilities such as `tss` with
Directories are checked in the main preview.

Accepting options never executes. Selection changes rescan. Order changes
reuse the selected files, recompute numbering and keep draws with their
original sources. Execution changes recheck the same plan without regenerating
names. Output changes affect the final report only.

## Future

- Copy command: export the equivalent shell-quoted batch invocation.
- Directory completion, filter history and saved presets.
- Per-file exclusions and selection persistence.
- Per-instruction trace, date provenance, highlighted differences and contextual help.
- Templates, completion, and history.
- Custom keymaps and in-UI filesystem undo.

See the [original interaction proposal](mrn-tui.md) for sketches and test ideas.
