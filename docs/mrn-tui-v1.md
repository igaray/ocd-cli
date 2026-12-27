# MRN TUI — first release

Design draft for [#48](https://github.com/igaray/ocd-cli/issues/48), not implemented.
**One editor, one synchronized list, one reviewed plan.** Ratatui presents
the existing MRN engine. No new language or standalone TSS interface.

## Start

`ocd mrn` opens the editor. A supplied program prefills it, even if invalid.
Selection and ordering come from the existing CLI options. Without an
interactive terminal, fail with a `--noui` example rather than changing modes.
This is a breaking change: scripts must use `ocd mrn --noui 's l'`.
Batch confirmation and the batch prohibition on `o` stay unchanged.

## Edit and review

```text
> 1  20240229 Summer Trip.jpg      2024-02-29/summer_trip.jpg
  2  notes.jpg                     notes.jpg

./photos · files · *.jpg · extension ↑ · 2 files1 change · Ready
› tss p,p '{D} {X}' '{2}',s l u▏                                 
```
- two file listing panels side by side
- one status bar with information
- one input area
- Show every source in collection order, including unchanged rows. 
- Use relative paths, not just basenames. 
- Focus starts and stays in the single-line program. 
- Printable keys insert text.
- Enter accepts scope only; Esc discards it. 
- Up/Down inspect rows without moving the caret; 
- F2 shows the full pair and any error.
- Esc closes a detail view first, otherwise cancels. 
- Restore the terminal on every exit.
- Ctrl-F edits the glob, root, mode and recursion. 
- Ctrl-R rescans. 
- Neither typing nor scrolling adds files.
- Show the action Enter would take, including dry-run, Git and undo flags.
- If the terminal cannot show the action and current state, disable apply.
- Reject multiline paste; paste and key repeats can never apply.

## When Enter is safe

Every edit immediately invalidates the previous result. Evaluate the whole
program from original inputs. Ignore late results even after delete/retype.
Keep random draws stable for unchanged generators per source; navigation
never reevaluates. Show syntax errors inline and mark conflicts, including
those off screen. No writes during preview.

| State | Enter |
|---|---|
| Empty, unchanged, scanning or evaluating | Do nothing; never queue apply |
| Invalid, failed or unsafe | Show the first problem; never skip a file |
| `o` needs input | Edit one file's numbered field order; accepting an answer only resumes preview |
| Ready with changes | Apply the displayed plan once, or finish a dry run |


Only a fresh Enter in the main editor authorizes a ready plan. No second
confirmation; `--yes` never auto-applies. Recheck source freshness and shared
preflight without regenerating names. If stale, require refresh and another
review. Use the normal executor and journal; report partial failures after
restoring the terminal. `--silent` affects the report, not the screen.

## Future
- do not implement `o`: batch mode serves as its fallback.
- Interactive sort panel, per-file exclusions and selection persistence.
- Per-instruction trace, date provenance, highlighted differences and help.
- Templates, completion, history and reusable reorder answers across files.
- Execution progress, custom keymaps, file browser and in-UI filesystem undo.

See the [original interaction proposal](mrn-tui.md) for sketches and test ideas.
