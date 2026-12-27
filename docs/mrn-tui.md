# MRN: Edit the Program, See the Final Names

**Proposal for [#48](https://github.com/igaray/ocd-cli/issues/48), not implemented.**
Revisit after the shared discovery, program representation and executable plan
work settles. This specifies user-visible behavior, not Rust types or module
boundaries. Ratatui is the presentation layer. Standalone TSS and changes to the MRN language
are out of scope.

## The Shortest Useful Session

Run `ocd mrn`. Start typing immediately. No file selection, focus change,
rule picker, preview command or separate review screen. The two panels *are*
the review. The bottom line is the same program you'd pass to the CLI,
without the shell's outer quotes.

```text
mrn  ./  files  *  Name ↑                 3 in scope · 2 changes · 0 conflicts
  # │ Original                        │   Final
> 1 │ Hello World.TXT                 │ ~ hello_world.TXT
  2 │ My Notes.md                     │ ~ my_notes.md
  3 │ archive.zip                     │ = archive.zip
    │                                 │
Ready   Enter rename 2 · ↑↓ inspect · ^F scope · F1 help · Esc quit
mrn › s l,r s u▏
```

Type `s l`: see `hello world.TXT`. Type `,r`: the previous result stays in
place but the heading changes to `Previous · s l` and the status reads
`Expected another rule · cannot apply`. Finish with ` s u`: see `hello_world.TXT`
without pressing Enter. Press **Enter** to rename both files immediately.
There is no confirmation dialog or follow-up CLI prompt.

Count key presses **after launch**, not characters rendered. Targets:

| Task | Keys | Count |
| --- | --- | ---: |
| Preview lowercase | `s l` | 3 |
| Apply lowercase | `s l` Enter | 4 |
| Apply lowercase and spaces to underscores | `s l,r s u` Enter | 10 |
| Change the last `r s u` to `r s d` | Backspace `d` | 2 |
| See the first conflict from anywhere in the list | F4 | 1 |
| Abandon an edit from the main screen | Esc | 1 |

With a ready, prefilled program, applying takes just **one key**: Enter.

## What Other Renamers Teach Us

Based on published usage and keymaps, not hands-on timing tests.

| Tool | Observed interaction | Decision for MRN |
| --- | --- | --- |
| [regname](https://terminaltrove.com/regname/) · [upstream](https://github.com/linkdd/regname) | Tab between Match and Rename; Enter renames matches; Ctrl-C cancels. | Keep its immediate keyboard workflow. MRN already expresses both operands in one line. Keep Enter to apply without requiring Tab. |
| [Renux](https://terminaltrove.com/renux/) · [upstream](https://github.com/andrianllmm/renux) | Preview transformations, exclude individual files, undo/redo; dry run can bypass the TUI. | Make exceptions cheap without changing the program. Distinguish editing text from undoing actual filesystem operations. |
| [renametui](https://github.com/n8henrie/renametui) | Live before/after, matched spans, arrow scrolling, blocking conflicts and separate confirmation. | Borrow synchronized inspection and conflict gating. Highlight the net change, since multiple instructions can undo one another. Show errors inline rather than requiring dialog dismissal. |
| [goren](https://github.com/mikelexp/goren) | Files → Rules → Preview, letter shortcuts and rule parameter dialogs. | Offer discoverable shortcuts, but use the program as the rule stack. A separate panel and modal for each rule cost space and keys. |

## When the Interface Opens

**MRN always opens the TUI unless explicitly passed `--noui`.** Supplying a
program prefills the editor; it never opts out of the UI. This changes existing
invocations: add `--noui` to scripts, aliases and pipelines that rely on batch
behavior. No automatic fallback when input or output is redirected.

| Invocation | Behavior |
| --- | --- |
| `ocd mrn`, `ocd mrn -d photos -r` | Open with an empty editor and the requested discovery options. |
| `ocd mrn 's l,r s u' '*.TXT'` | Open with program and glob prefilled; cursor at end. Invalid programs are editable. |
| `ocd mrn --glob '*.TXT'` | Proposed named alternative for a glob without a program. Reject two glob sources. |
| `ocd mrn --dry-run 's l'` | Preview-only UI; Enter finishes with a dry-run report, never a write. |
| `ocd mrn --noui 's l,r s u' '*.TXT'` | Existing batch behavior, including the usual confirmation unless `--yes` is passed. |
| `ocd mrn --noui --dry-run 's l'` | Batch dry run without opening the UI. |

Without a usable terminal, fail before execution and suggest `ocd mrn --noui
's l'`. Batch mode requires a program. In the UI, `--yes` never auto-applies
and `--silent` affects the report, not the interactive display. Keep `--git`,
`--undo` and dry-run state visible. Restore the terminal before emitting the
normal report.

## One Editor, One Synchronized List

- Pin a right-aligned, one-based `#` column to the left of Original. Size it
  for the largest index, independent of the viewport. Count all included
  inputs, even unchanged ones. Excluded rows show `–`; renumber on scope or
  inclusion changes, never on scrolling or program edits. This is the input
  position, not a generated value with a custom start, step or padding.
- Keep every discovered row in selected collection order, including unchanged names. The
  right panel never sorts or scrolls independently. Anchor the inspected row
  by source path, not row number. Show relative paths when parents matter.
- `~` changed, `=` unchanged, `!` problem, `…` pending, `–` excluded. Use
  color as reinforcement only. Emphasize differing spans on both sides;
  prioritize the changed region and extension when clipping. Escape control
  characters and distinguish display escapes from literal text.
- Up/Down and PageUp/PageDown inspect rows without moving the text caret.
  F2 expands the selected pair to wrapped full paths and any error. F4 and
  Shift-F4 cycle problems, including ones off screen. No automatic jumping
  while typing. At narrow widths stack each original/final pair. Never hide
  the editor, current validity or Enter action; disable apply if too small
  to show them safely.
- Left/Right, Home/End, Backspace/Delete edit normally. Ctrl-A/E go to
  start/end, Ctrl-U clears to the left, Ctrl-W deletes the preceding word.
  Respect grapheme boundaries and terminal cell widths, including when mapping
  parser byte spans to underlines. Printable keys, including `q`, `?`, space
  and commas, always type text in the editor.
- F1 toggles a compact rule reference with examples, narrowed by the current
  instruction. Show the current argument hint without opening help. Tab on a
  unique mnemonic completes it; on an exact parameterized rule it can insert
  a template (`r` Tab → `r '▏' ''`, Tab to the replacement). Ambiguous prefixes
  show choices without changing the program. No automatic commas or quotes
  during ordinary typing. Use language-aware boundaries: commas also occur
  inside patterns such as `{sng10+2,3}`.
- Paste is one edit, never a series of commands. Reject multiline programs
  with a hint; pasted newlines must never trigger execution. Esc closes
  the innermost overlay first, otherwise exits without writing. Ctrl-C cancels
  before execution. No discard dialog for an unapplied draft.

### Change Scope Without Starting Over

Ctrl-F opens a small scope editor with the glob focused. Tab reaches root,
mode and recursion; Enter accepts, Esc restores the previous scope. Explain
when a glob supersedes recursion. Use the same discovery rules as batch MRN.
Keep the program and caret. Never apply a partly discovered list. A failed
scan leaves the draft editable; zero matches is not a successful rename.

Ctrl-X toggles exclusion of the inspected source in place. Keep it visible,
count it separately and recompute from the remaining inputs, including
sequence numbering. An excluded file still occupies its path. Preserve
exclusions by exact source within the same root; clear on root change.
Ctrl-R explicitly refreshes discovery. Ordinary typing does not rescan or
silently add new files to a reviewed batch.

### Change Collection Order

Open a Midnight Commander-style sort panel from the synchronized list. Show
the active criterion and direction in the list header. Column shortcuts can
select a criterion or reverse it, but must use the same settings as the panel
and the batch CLI.

```text
┌────────────────── Sort order ───────────────────┐
│ Criterion                 Comparison           │
│ ( ) Name                  [x] Natural sorting  │
│ (•) Extension             [ ] Case sensitive   │
│ ( ) Path                  [x] Folders first    │
│ ( ) Size                  [ ] Reverse order    │
│ ( ) Modified                                   │
│ ( ) Created                                    │
│ Extension → Name · Ascending · Folders first   │
│        [ Apply ]   [ Reset ]   [ Cancel ]      │
└────────────────────────────────────────────────┘
```

- Reset restores the defaults above. Cancel discards edits. Apply changes
  the input collection, never just the display. Sort siblings at every level;
  keep subtrees together and parents before children even in reverse. Keep
  unavailable timestamps last. For images, Created uses TSS date inference.
- Invalidate readiness immediately. Reevaluate from original paths, recompute
  match-local numbering and preflight, and replace both panels atomically.
  Ignore stale results. Keep exclusions and selection keyed by source.
- A sort change alone must not reroll random values, invalidate fresh hashes
  or discard compatible reorder answers. Test these across repeated sorts,
  including off-screen rows. Commit only the newly reviewed plan.
- With `--noui`, reject programs containing `o` before discovery.

### Preview Date Folders

For a program containing `tss`, show both original and final paths relative
to the selected root, including directory changes. For example,
`tss p,d 0 9,s l u` maps `20240229 Summer Trip.jpg` to
`2024-02-29/summer_trip.jpg` in one row. Never reorder by destination.
Show the winning source and folder in the inspector. A missing date skips
only that step. Directory conflicts and incompatible selection modes block
execution. Never create folders while evaluating the preview.

### Understand a Long Program

Final names are always the default, even with the caret in an earlier rule.
F3 opens a trace for the inspected source, not a third permanent pane:

```text
    Hello World.TXT
1   s l      hello world.TXT
2   r s u     hello_world.TXT
```

Use the same batch context, not a one-file rerun that could change counters.
Esc returns to the same caret. A trace is never an executable prefix.

## Live Preview Contract

Every text-changing key immediately starts interpretation of the **whole**
program against the original inputs. No debounce before parsing, no Enter to
refresh, no transformation of the previous preview. Navigation and resize
only redraw. A valid prefix is a real program: show it immediately even if
another key might extend it. Don't invent a valid prefix for invalid text.

| Current state | Right panel and feedback | Enter from editor |
| --- | --- | --- |
| Empty | Mirror originals, show a short example | No action |
| Incomplete or invalid | Clearly labeled, dim previous result for the same scope, else `—`. Underline the span and show one concise hint. | Stay in editor; never use previous result |
| Evaluating or checking | Current results as available; `…` elsewhere, progress count | No action; never queue execution |
| Evaluation error or unsafe plan | Show computed names where available, mark affected rows and explain why | Reveal first problem, no writes |
| Valid with no changes | Originals, `Nothing to rename` | No action |
| Ready | Current final names, total changes and scope | Execute immediately, or finish dry run |

For example, `A.txt` and `a.txt` on a case-sensitive filesystem with `s l`
produce one change but an occupied destination. Show `a.txt` on the right,
mark the source and occupant, and block the whole batch. Never silently skip
conflicts. A collision is not a syntax error.

### Keep the Screen Responsive and Trustworthy

1. Treat program, ordered scope, exclusions and resolved inputs as one
   revision. Any relevant edit immediately invalidates readiness.
   Discard late results for older revisions, even if the text matches again.
2. Publish cheap results by the next redraw. For expensive work, supersede
   obsolete requests, bound outstanding work and keep accepting keystrokes.
   Don't defer final names just because filesystem checks are still pending.
   Preserve batch ordering even when only a viewport is visible.
3. Keep sequence generation in selected collection order as defined by the shared
   engine. Reuse random draws for unchanged generator occurrences per source
   within the session. Scrolling, editing a later rule or applying must not
   reroll names. Cache hashes by original file identity and freshness, not
   transformed name. Read only when required; report failures inline.
4. `o` must never launch a prompt on a keypress. Treat unanswered reorder
   instructions as **needs input**. Enter there opens a labeled field-order
   editor, not execution. Show the intermediate name, numbered fields and
   `current / total`. Retry bad answers in place; preserve prior answers.
   Offer one explicit shortcut to reuse an order on compatible remaining
   rows, showing the affected count. Reuse answers only for the same source,
   instruction and ordered input fields. Esc returns to the program; unresolved
   rows block apply. Preserve batch field semantics. If deferred, explicitly
   block `o` with a batch-mode hint rather than ignoring it.

### Commit Exactly What Was Reviewed

The preview includes unchanged rows and diagnostics; it is not itself the
executable plan. Ask the shared engine for a checked plan for this revision.
A fresh Enter in the editor freezes and immediately executes the displayed
ready plan, subject to the final checks below. No confirmation or batch
prompt. Ignore repeat events and further submissions once execution begins.
Never reparse or regenerate names on Enter.

Recheck source freshness and shared safety rules against the frozen plan
immediately before writing. If inputs changed or a destination appeared,
stop, explain the affected paths and require a refreshed preview and another
Enter. Don't expand scope during this check. Rechecking reduces
races; it does not make a multi-file rename atomic.

Restore terminal state on every exit path. Run the normal executor once,
report actual completions and failures, and honor Git and journal-based undo.
A partial failure is not a rollback. Never create an undo script merely for
previewing, cancelling or doing nothing. No independent TUI rename logic.

## How to Evaluate the Design After Refactoring

- Replay the key counts above. Compare every ready preview with batch MRN on
  the same inputs and fixed generator values, including the README examples.
- Try `s l` → `s l,r` → Enter → ` s u`, rapid delete/retype, slow hashes finishing
  out of order, scope changes during a scan, and pasted newlines.
  No stale revision can authorize a write.
- Test off-screen conflicts, excluded occupants, renumbering, duplicate
  basenames, an externally created destination just before execution, Git
  failure partway through, and cancellation with `--undo`.
- Exercise 80×24, narrow terminals, wide and combining characters, long paths,
  resize, redirected streams and terminal restoration on error.
- Proposed performance targets, not measurements: on a documented reference
  machine, p95 edit-to-visible-result under 50 ms for `s l,r s u` on 1,000 cached
  names; on 100,000 names or cold hashes, echo edits and mark pending within
  50 ms. Measure time to complete safety checks separately.
- Verify the index across scrolling, exclusions and scope changes. Test
  prefilled and empty launches, redirected streams and explicit `--noui`.

## Delivery Scope

**First usable slice:** default TUI, prefilled programs, explicit `--noui`,
indexed synchronized panels, live diagnostics, scope editing, Enter to apply,
dry run and batch parity. Gate unsupported instructions explicitly.

**Next:** individual exclusions, templates, instruction trace and integrated
reorder. Defer persistent history, a file browser, custom keymaps, a visual
rule builder and filesystem undo/redo inside the UI. Reassess shortcuts with
real editing sessions rather than adding more modes by default.
