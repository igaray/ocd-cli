# Phase 6F — Responsiveness and final stabilization

I agree with the measurement-first approach. I would make this the final engineering phase before considering the MRN TUI complete and ready for merging.

The guiding principle should be:

> **The cost of evaluating a program should affect how long the user waits for a result, not how long the user waits for the interface to respond.**

There is an important distinction between making the interpreter faster and making the application more responsive. We should measure and address both independently.

I would also avoid turning this phase into a general-purpose caching framework, asynchronous runtime migration or interpreter redesign.

---

## 1. Assessment of the current architecture

Having reviewed the current implementation, we already have a reasonably good foundation.

```text
                  Main terminal thread
              ┌──────────────────────────┐
 Keyboard ───►│ Input handling           │
              │ Program editor           │
              │ Application state        │
              │ Rendering                │
              │ Execution authorization  │
              └────────────┬─────────────┘
                           │
              ┌────────────┼─────────────┐
              ▼            ▼             ▼
        Preview worker  Listing diff   Trace diff
              │           worker        worker
              │
              ├── Discovery
              ├── Ordering
              ├── Parsing
              ├── Interpretation
              ├── Metadata
              ├── SHA-256
              └── Preflight
```

### What we already do well

- Collection discovery and interpretation run outside the terminal thread.
- Preview revisions prevent obsolete results from authorizing execution.
- Pending requests are coalesced before starting another evaluation.
- Source snapshots are reused across compatible program edits.
- Changing sorting does not require rediscovering the collection.
- Random generator results remain stable across compatible evaluations.
- SHA-256 is cached within an evaluation.
- F2 reconstructs intermediate results from recorded evidence rather than reevaluating the collection.
- Character-level differences run independently in background workers after a 250 ms settling period.
- Only visible listing rows are rendered.
- Successful execution operates on the reviewed plan rather than regenerating it.

These are worth preserving.

### What deserves investigation

| Area | Current behavior | Potential concern |
|---|---|---|
| Preview requests | Unbounded MPSC channel | Accumulation during expensive evaluations |
| Running evaluation | Continues after supersession | Wasted CPU and filesystem I/O |
| SHA-256 | Cached within one evaluation | Repeated reads across program edits |
| Physical dates | Evaluation-local cache | Repeated EXIF and metadata reads |
| Discovery | Complete collection before publishing | Long initial pending state |
| Source validation | Per-source metadata checks | Large synchronous operations |
| Execution-option changes | Recheck snapshot and preflight synchronously | Terminal stalls |
| History recording | Synchronous SQLite transactions | Delay between Enter and execution |
| Diff highlighting | Background computation for all changes | Memory pressure and CPU contention |
| Terminal polling | Up to 30 ms polling interval | Delay in displaying worker results |
| Memory | Multiple representations of paths and plans | Unknown peak RSS at scale |

These are architectural observations, **not measured performance problems yet**.

Relevant implementation:

- `crates/ocd/src/ocd/mrn/tui/mod.rs:78–108` — terminal event loop.
- `crates/ocd/src/ocd/mrn/tui/preview.rs:163–190` — request channels and preview worker.
- `crates/ocd/src/ocd/mrn/tui/preview.rs:199–270` — collection management.
- `crates/ocd/src/ocd/mrn/tui/mod.rs:335–350` — execution-option revalidation.
- `crates/ocd/src/ocd/mrn/tui/mod.rs:657–705` — authorization and execution.
- `crates/ocd/src/ocd/mrn/interpreter/effects.rs:38–45` — physical SHA-256 calculation.

---

# 2. Define performance objectives

Before benchmarking, we need to define what constitutes acceptable performance.

We already established some targets in `docs/mrn-tui.md`. I would refine them into a more complete set of acceptance criteria.

## 2.1 Interactive responsiveness

These targets apply to release builds on a documented reference machine.

| Operation | Target p95 | Target p99 |
|---|---:|---:|
| Character input to visible echo | ≤ 16 ms | ≤ 50 ms |
| Program edit to visible pending state | ≤ 16 ms | ≤ 50 ms |
| File navigation | ≤ 16 ms | ≤ 50 ms |
| Opening an already available panel | ≤ 30 ms | ≤ 50 ms |
| F2 instruction navigation on cached evidence | ≤ 16 ms | ≤ 50 ms |
| F4 filename editing | ≤ 16 ms | ≤ 50 ms |
| Terminal resize to redraw | ≤ 50 ms | ≤ 100 ms |
| Esc to terminal restoration, outside execution | ≤ 100 ms | ≤ 250 ms |

These are proposed targets, not guarantees. Filesystem operations on remote shares and uninterruptible operating-system calls need separate treatment.

The **50 ms threshold** should be our primary responsiveness objective. The 16 ms targets are desirable because they correspond approximately to a 60 Hz display.

## 2.2 Preview computation

We should separate:

1. Input acknowledgement.
2. Program parsing.
3. Result computation.
4. Safety validation.
5. Character-difference availability.

For example:

```text
Time ──────────────────────────────────────────────────────────►

Input       │
Echo        ├─┤
Pending     ├─┤
Parsing     ├──┤
Evaluation     ├───────────────┤
Preflight                      ├────────────┤
READY                                       │
Diff work                          ├─────────────┤
```

The timing of these stages will vary. Difference computation must never be a prerequisite for READY.

For the initial baseline, I would use the following provisional targets:

| Collection | Simple text transformation | Input acknowledgement |
|---:|---:|---:|
| 100 | < 20 ms | < 50 ms |
| 1,000 | < 50 ms | < 50 ms |
| 6,517 | < 200 ms | < 50 ms |
| 10,000 | < 300 ms | < 50 ms |
| 100,000 | < 2 seconds | < 50 ms |

The computation column concerns cached collection interpretation for a simple program such as `s l,r s u`, without deliberately expensive physical observations. Discovery and completed preflight should be reported separately.

I would not establish an absolute completion target for SHA-256 or cold filesystem discovery. Those are fundamentally dependent on storage throughput.

Instead, measure:

- Files per second.
- Bytes per second.
- Redundant reads.
- Cancellation latency.
- Interface responsiveness during the operation.

## 2.3 Memory

I would start with these **provisional investigation thresholds**, adjusting them after the baseline:

| Metric | Initial target |
|---|---:|
| Incremental steady-state memory per source | ≤ 2 KiB |
| Incremental peak memory per source | ≤ 4 KiB |
| 100,000-source steady-state overhead | ≤ 200 MiB |
| 100,000-source peak overhead | ≤ 400 MiB |
| Growth after repeated equivalent evaluations | No sustained unbounded growth |
| Pending expensive evaluations | At most one active and one pending |

Memory per source should be reported alongside average and maximum path lengths. A dataset containing 500-byte paths is very different from one containing 20-byte paths.

These numbers are engineering budgets to investigate, not claims about the current implementation.

---

# 3. Measurement infrastructure

## 3.1 Benchmark collection sizes

We already have an excellent realistic filename corpus under `testdata/`.

I would supplement it with generated fixtures.

| Dataset | Purpose |
|---|---|
| 100 files | Small interactive use |
| 1,000 files | Standard responsiveness target |
| 6,517 tracked fixtures | Realistic naming and directory structure |
| 10,000 files | Medium stress |
| 100,000 files | Large collection stress |
| 100,000 deeply nested paths | Path storage and hierarchical sorting |
| Large individual files | SHA cancellation and throughput |
| Mixed image metadata | EXIF and date-source behavior |
| Unicode-heavy filenames | Grapheme handling and rendering |
| Collision-heavy collection | Preflight and conflict navigation |

Use two distinct fixture categories:

### In-memory fixtures

Generate source paths without touching the filesystem.

Useful for isolating:

- Parsing.
- Interpretation.
- Pattern matching.
- Style transformations.
- Natural sorting.
- Plan construction.
- Recorded trace evidence.
- Character differences.
- Memory allocation.

### Physical fixtures

Create temporary directories and files.

Useful for measuring:

- Directory traversal.
- Metadata lookups.
- EXIF.
- SHA-256.
- Snapshot validation.
- Preflight.
- History recording.
- Execution.

We should not create another 100,000 tracked empty files in the repository.

For SHA benchmarks, empty or sparse files alone would be misleading. Include a bounded volume of genuine file content with documented sizes.

---

## 3.2 Representative programs

We should maintain a small, fixed benchmark suite rather than relying on one synthetic transformation.

| Category | Program |
|---|---|
| Empty | `""` |
| Simple lowercase | `s l` |
| Simple replacement | `r s u` |
| Multiple text transformations | `s l,r s u` |
| Word tokenization | `s t s` |
| Extension replacement | `em 'jpg'` |
| Prefix insertion | `i 0 'NEW-'` |
| Deletion | `d 0 5` |
| Pattern matching | `p '{X}' '{1}'` |
| Sequential numbering | `p '{X}' '{sng,5}-{1}'` |
| Random generation | `p '{X}' '{rng1-99999}-{1}'` |
| Hash generation | `p '{X}' '{sha}'` |
| Repeated hash use | `p '{X}' '{sha}-{sha}'` |
| Path date inference | `tss p` |
| EXIF date inference | `tss e` |
| Filesystem date inference | `tss f` |
| Full date inference | `tss` |
| Conflict-heavy | `p '{X}' 'same'` |
| Mixed | `tss p,s l u,p '{X}' '{sng,4}-{1}'` |
| Invalid syntax | `s l,r` |

We should also include artificially long programs with 10, 50 and 100 instructions to investigate interpreter scaling.

Not because I expect people to routinely write 100-instruction programs, but because these make it easier to identify unnecessary copying and repeated work.

---

## 3.3 Interactive workloads

Isolated interpreter benchmarks are insufficient. We need to reproduce the way a person actually edits a program.

For example:

### Workload A — Normal typing

Type:

```text
s l,r s u
```

At intervals of:

- 200 ms.
- 100 ms.
- 50 ms.
- 20 ms.
- 5 ms.

Measure how many requests are generated, started, completed, superseded and published.

### Workload B — Rapid deletion

Start with:

```text
tss p,s l u,p '{X}' '{sng,4}-{1}'
```

Hold Backspace until the editor is empty.

This produces a mixture of valid programs, incomplete programs and syntax errors.

### Workload C — Superseded hash

Start:

```text
p '{X}' '{sha}'
```

While hashing is in progress, replace the program with:

```text
s l
```

The key question is:

> How quickly can the inexpensive replacement program become READY after the expensive program is abandoned?

### Workload D — Editing during discovery

Open a 100,000-file directory and immediately:

- Type a program.
- Modify the program.
- Open F1.
- Change sorting.
- Change the directory.
- Close the application.

### Workload E — Navigation under load

Continuously navigate files while:

- Evaluating an expensive program.
- Calculating differences.
- Loading EXIF metadata.
- Recording a previous operation's results, where applicable.

### Workload F — Persistent sessions

Perform repeated operations across multiple temporary directories without exiting the TUI.

Measure memory growth, retained snapshots, abandoned worker activity and accumulated state.

---

## 3.4 What to instrument

I would introduce narrowly scoped, benchmark-only instrumentation.

**Not a general logging framework. Not a new event system. Not a tracing subscriber.**

A benchmark run should be able to report something like:

```text
Dataset                 realistic-6517
Program                 s l,r s u
Build                   release
Iterations              50

Stage                     p50       p95       p99
--------------------------------------------------
Parse                       —         —         —
Discover                    —         —         —
Metadata                    —         —         —
Order                       —         —         —
Interpret                   —         —         —
Build plan                  —         —         —
Preflight                   —         —         —
Render                      —         —         —
Input echo                  —         —         —
Ready                       —         —         —
Differences                 —         —         —

Requests submitted          —
Evaluations started         —
Evaluations completed       —
Evaluations cancelled       —
Results discarded           —

Metadata reads              —
EXIF reads                  —
SHA files opened            —
SHA bytes read              —
Destination probes          —

Peak RSS                    —
Steady RSS                  —
```

These are illustrative fields, not measurements.

### Suggested tooling

| Tool | Purpose |
|---|---|
| `std::time::Instant` | Internal stage timings |
| Existing injectable `Effects` | Count metadata, hash and generator operations |
| Ratatui `TestBackend` | Rendering and deterministic interaction benchmarks |
| Python PTY harness | End-to-end terminal latency and restoration |
| `/usr/bin/time -l` | macOS peak memory |
| `time -v` | Linux peak memory where available |
| Instruments / Time Profiler | macOS CPU, allocation and blocking investigation |
| `cargo flamegraph` | Targeted CPU profiling if warranted |
| Criterion or Divan | Optional microbenchmarking if repeated measurements justify it |

I would initially avoid adding a benchmark dependency. A small dedicated harness should give us most of the information needed to decide where to invest.

I'd also keep performance measurements completely independent from the SQLite usage corpus. They serve different purposes, and synthetic benchmarks should never pollute personal rename history.

---

# 4. Cancellation of superseded evaluations

This is the area I expect to provide the largest improvement in perceived responsiveness, although we should verify that experimentally.

## 4.1 Current behavior

The existing preview worker drains queued requests and takes the newest one before beginning evaluation.

However, a request that has already started continues running.

```text
Time ─────────────────────────────────────────────►

Program A   [=========== expensive SHA ===========]
Program B           submitted
Program C                submitted
Program D                     submitted
Program D                                          [evaluate]
```

Programs B and C can be skipped, but D still waits for A to finish.

The current revision mechanism ensures correctness, but does not eliminate unnecessary work.

## 4.2 Proposed behavior

Introduce cooperative cancellation.

```text
Time ─────────────────────────────────────────────►

Program A   [===== SHA =====X
Program B           submitted
Program C                submitted
Program D                     submitted
Program D                     [evaluate]
```

A superseded request should stop at the next inexpensive cancellation checkpoint.

### Where to check for cancellation

| Operation | Checkpoint |
|---|---|
| Discovery | Between directory entries or small batches |
| Metadata collection | Between sources |
| Sorting | Before and after sorting; investigate interruptible sorting only if needed |
| Interpretation | Between instructions and sources |
| Pattern evaluation | Between sources |
| SHA-256 | Between buffered reads |
| EXIF | Before and after each physical read |
| Plan construction | Between sources |
| Preflight | Between bounded groups of checks |
| Differences | Existing cancellation, verify effectiveness |

I would not introduce thread termination. Cancellation should be cooperative, predictable and easy to test.

### Proposed implementation

A small generation token shared by the application and preview worker:

```rust
struct Revision {
    current: Arc<AtomicU64>,
    expected: u64,
}
```

Conceptually:

```rust
impl Revision {
    fn cancelled(&self) -> bool {
        self.current.load(Ordering::Relaxed) != self.expected
    }
}
```

This is illustrative, not a final API.

The token would only answer whether the work is obsolete. It would not publish data or synchronize access to the plan.

Cancellation should be represented separately from genuine interpreter errors:

```rust
enum Evaluation<T> {
    Complete(T),
    Cancelled,
}
```

A cancelled evaluation must not:

- Produce a diagnostic.
- Replace the last valid comparison.
- Publish a partial plan.
- Become executable.
- Record history.
- Consume unreviewed execution authorization.
- Leak incomplete trace evidence into the next revision.

### Important distinction: discovery cancellation

We should **not cancel a compatible collection scan every time a character is typed**.

Otherwise, a person typing while scanning 100,000 files could prevent discovery from ever completing.

I would separate cancellation domains:

| Change | Discovery | Evaluation | Differences |
|---|---|---|---|
| Program edit | Continue | Cancel | Cancel |
| Filename correction | Continue | Cancel | Cancel |
| Exclusion toggle | Continue | Cancel | Cancel |
| Sorting change | Reuse discovery | Cancel | Cancel |
| Directory change | Cancel | Cancel | Cancel |
| Filter change | Cancel | Cancel | Cancel |
| Recursive/depth change | Cancel | Cancel | Cancel |
| Explicit refresh | Cancel | Cancel | Cancel |
| Quit | Cancel | Cancel | Cancel |

We already distinguish `scan` and `revision` in the application. I would try to extend that distinction rather than introducing a separate scheduling subsystem.

---

# 5. Bound the preview request queue

The existing unbounded request channel is simple, but it allows unnecessary work to accumulate.

I would aim for:

```text
┌─────────────────────────────┐
│ Currently executing request │
└─────────────────────────────┘

┌─────────────────────────────┐
│ Latest pending request      │
└─────────────────────────────┘
```

When another request arrives, it replaces the pending request.

The terminal thread must never block waiting for queue capacity.

Possible implementations:

1. A latest-value mailbox using `Mutex<Option<Request>>` and `Condvar`.
2. A bounded channel with explicit replacement semantics.
3. Retaining the current channel if measurements show negligible queue pressure and cancellation eliminates practical accumulation.

I prefer the first if a replacement becomes necessary, using only the standard library.

I would **not** introduce Tokio, Rayon or a generalized task scheduler in this phase.

A single evaluation worker has useful properties: deterministic ordering, straightforward observation recording, simpler cancellation and bounded physical I/O.

---

# 6. Avoiding redundant filesystem reads

This deserves its own investigation before adding any new cache.

Consider the lifecycle of a file:

```text
Discovery
    │
    ├── Determine entry type
    │
Ordering
    │
    ├── Obtain file size
    ├── Obtain modification time
    └── Obtain creation information
    │
Snapshot construction
    │
    └── Obtain freshness metadata
    │
Interpretation
    │
    ├── Read EXIF
    ├── Read creation information
    └── Calculate SHA-256
    │
Preflight
    │
    └── Probe destinations
    │
Execution authorization
    │
    ├── Revalidate source metadata
    └── Revalidate destinations
```

Some of these reads are intentionally redundant because they serve different safety boundaries.

Others may be avoidable.

## 6.1 Classify physical observations

| Observation | Potentially reusable? | Scope |
|---|---|---|
| Original path | Yes | Collection snapshot |
| Original filename | Yes | Collection snapshot |
| File/directory classification | Yes | Collection snapshot |
| File size | Yes | Compatible observation |
| Modification timestamp | Yes | Compatible observation |
| Creation timestamp | Yes | Compatible observation |
| Physical EXIF date | Yes | Validated source identity |
| SHA-256 | Yes | Validated source identity |
| Natural sort key | Yes | Compatible ordering inputs |
| Working-path date | Generally no | Current interpreter state |
| Destination occupancy | Not across safety boundaries | Individual validation |
| Undo availability | No | Current authorization |
| Git execution outcome | No | Actual execution |

The highest-priority investigation should be sharing metadata **within the same discovery and evaluation cycle**, where there is no new long-lived cache to maintain.

For example, if file size and modification time have already been obtained when constructing a snapshot, sorting should not automatically require another metadata lookup.

But we should verify whether this actually occurs and whether it is material.

## 6.2 Reads we should preserve

Under no circumstances should performance optimization silently remove:

- Final source freshness validation.
- Destination occupancy validation.
- Directory safety checks.
- Undo-script availability checks.
- Revalidation after potentially slow history persistence.
- Conflict detection involving excluded files.

There is a fundamental distinction between observation reuse for preview efficiency and observation reuse for execution authorization.

The latter requires a much stricter standard.

---

# 7. SHA-256 caching

This is the most interesting caching problem, because SHA-256 can dominate the cost of an otherwise inexpensive program.

## 7.1 The use case

Suppose the user has 1,000 files of 50 MB each:

```text
p '{X}' '{sha}'
```

That represents approximately 50 GB of input.

The user subsequently edits the program:

```text
p '{X}' '{sha}',em 'bin'
```

Then:

```text
p '{X}' '{sha}',em 'dat'
```

Then:

```text
p '{X}' 'archive-{sha}',em 'dat'
```

The source contents have not intentionally changed. The desired filenames have.

Recalculating all 50 GB of hashes for each accepted intermediate program would be especially expensive.

The existing within-evaluation cache solves repeated `{sha}` references during one evaluation. It does not solve this cross-evaluation scenario.

## 7.2 Three possible policies

### Option A — No cross-evaluation cache

Always read the original file again when an evaluation requires its digest.

**Advantages**

- Simplest semantics.
- No additional retained memory.
- Straightforward correctness.

**Disadvantages**

- Potentially extreme repeated I/O.
- Poor interactive experience with large collections.

This should remain our measured baseline.

### Option B — Session-local, freshness-validated cache

Retain successful digests during the lifetime of a compatible collection.

Before reusing a digest, verify the physical source still matches its recorded identity and freshness metadata.

Conceptually:

```rust
struct CachedDigest {
    stamp: Stamp,
    digest: [u8; 32],
}
```

The cache belongs to the preview worker, not the `Program`, not the terminal renderer and not the SQLite history database.

```text
Request digest
      │
      ▼
Existing cached digest?
      │
      ├── No ────────────────────┐
      │                          │
      ▼                          │
Validate physical source         │
      │                          │
      ├── Changed ───────────────┤
      │                          │
      ▼                          ▼
Reuse digest                Read original file
                                 │
                                 ▼
                           Validate stability
                                 │
                                 ▼
                           Store complete digest
```

### Option C — Persistent digest cache

Persist hashes across invocations, potentially using SQLite.

I would reject this for Phase 6F.

It introduces substantially more complexity around filesystem identity, privacy, invalidation, inode reuse, removable storage and network filesystems.

The fact that we now have SQLite available does not make it the right caching mechanism.

**My recommendation is Option B, contingent on benchmark results.**

---

## 7.3 Freshness requirements

The existing `Stamp` mechanism provides a useful starting point.

A source fingerprint could include:

- Physical file identity where available.
- File length.
- Modification timestamp at the available precision.
- Change timestamp where available.
- File type.
- Symlink identity and target metadata, when applicable.

On Unix, device and inode numbers help distinguish replacement files from the original object.

However:

> Metadata equality is evidence of freshness, not proof of content equality.

A file can potentially change without producing a detectable change in the available metadata, particularly on filesystems with coarse timestamps or weaker identity guarantees.

Therefore, we need explicit policy decisions.

### Proposed initial policy

- Cache only successfully completed hashes.
- Never cache a partial digest.
- Never reuse a digest from a failed read.
- Verify the opened file's identity and metadata before and after hashing.
- Check that the source path still identifies the expected object.
- Refuse reuse when required freshness information is unavailable or insufficient.
- Invalidate the relevant entry when a change is detected.
- Treat a changed snapshot source as stale rather than silently replacing the reviewed input.
- Clear the cache on explicit refresh, scope replacement, completed execution and exit.
- Do not persist cached digests between invocations.

If the file changes during hashing, the application should not quietly accept the result of an unstable read.

It should report a source freshness problem and require a new review.

### Stronger alternative

For workflows where the digest itself must reflect the exact contents at authorization time, we could offer stricter rehashing semantics in a future phase.

That is a separate product decision. Unconditional rehashing on Enter would have a significant performance cost and still would not make filesystem execution atomic.

---

## 7.4 Cache memory

SHA-256 has a useful property: its binary output is small and fixed-size.

| Sources | Binary digests | Hexadecimal payload |
|---:|---:|---:|
| 1,000 | 31.25 KiB | 62.5 KiB |
| 10,000 | 312.5 KiB | 625 KiB |
| 100,000 | 3.05 MiB | 6.10 MiB |

These exclude stamps, indexes, container overhead and path storage.

I would investigate storing binary digests indexed by stable snapshot identity rather than allocating another map keyed by complete paths.

A digest's hexadecimal representation could be generated only when required by the interpreter.

But again, I would measure before changing the existing representation.

---

# 8. Responsiveness during large collection scans

Opening a directory with 100,000 files should not make the application feel frozen.

I would distinguish four states conceptually:

```text
Discovering → Ordering → Evaluating → Checking
```

We don't necessarily need four new user-visible statuses.

## 8.1 Minimal visual feedback

The current status line is deliberately compact. I would preserve that design.

During an expensive discovery:

```text
SCANNING   FILES: 12458   FILE FILTER: *.jpg
```

During ordering:

```text
SORTING    FILES: 100000  FILE FILTER: *.jpg
```

During evaluation:

```text
CHECKING   24510/100000   FILE FILTER: *.jpg
```

And once complete:

```text
READY      CHANGES: 9817  FILE FILTER: *.jpg
```

These are illustrative layouts; they would need to respect the existing fixed-width slots and minimum terminal width.

### Progress reporting rules

- Do not show percentage during discovery when total size is unknown.
- Do not send one terminal event per file.
- Throttle progress updates, perhaps to 10–20 updates per second.
- Do not allocate large progress messages.
- Do not allow stale progress reports to overwrite the current revision.
- Suppress short-lived progress states to avoid flickering.

I would implement this only if the measurements and manual testing justify it.

## 8.2 Should we display partially discovered collections?

There is a tempting design here:

```text
Discover 100 files → Display 100 files
Discover 200 files → Display 200 files
Discover 300 files → Display 300 files
```

I would initially avoid it.

MRN has deterministic ordering, natural sorting, hierarchical traversal, sequence generators and conflict detection.

Displaying partially collected sources could cause:

- Rows to continuously move.
- The selected source to jump.
- Sequence numbers to change repeatedly.
- Incorrect provisional conflict indicators.
- Additional allocation and rendering work.

My recommendation:

**Show discovery progress immediately, but publish the collection only after discovery and ordering are complete.**

Then, if necessary, consider showing an evaluated comparison before final preflight completes, retaining a strict non-executable pending state.

That is a separate optimization with a clearer correctness boundary.

---

# 9. Memory consumption at 100,000 files

I would conduct a focused memory audit before pursuing any significant structural optimization.

## 9.1 What to measure

At different stages, measure process RSS and, where practical, live allocations.

```text
A. Application startup
B. Empty editor
C. Discovery complete
D. Ordered snapshot
E. Ready identity program
F. Ready transforming program
G. Previous plan plus pending evaluation
H. Ready plan plus character differences
I. Generator-heavy evaluation
J. SHA-heavy evaluation
K. History recording
L. Execution complete
M. Another directory loaded
N. Repeated operations
```

The differences between stages are more useful than a single peak number.

For example:

```text
Snapshot overhead     = D - B
Plan overhead         = F - E
Diff overhead         = H - F
Hash overhead         = J - F
Transient overhead    = peak - steady state
```

We should distinguish memory retained by application objects from allocator-reserved memory. RSS not falling immediately after a collection is dropped does not necessarily indicate a leak.

## 9.2 Likely contributors

| Structure | Potential cost |
|---|---|
| Source paths | Heap allocation per `PathBuf` |
| Source stamps | Fixed metadata per source |
| Working files | Temporary interpreter state |
| Original-name corrections | Additional names and path keys |
| Exclusions | Additional path keys |
| Plan changes | Source and destination paths |
| Last good plan | Retained prior comparison |
| Date observations | Physical and working date evidence |
| Random observations | Per-source and per-occurrence values |
| Hash observations | Digest storage and formatting |
| Diff results | Multiple vectors of changed ranges |
| Conflict information | Path keys and repeated messages |
| History | Recorded inputs and SQLite transaction state |

The recent character-level diff feature is particularly worth measuring because every changed file now potentially has two vectors of ranges.

For example, even a filename containing a handful of substitutions can require several separate ranges, and each range carries allocation and indexing overhead.

## 9.3 Potential optimizations, only if justified

In rough order of preference:

1. Remove unnecessary temporary strings and clones.
2. Reserve collections using known sizes.
3. Share immutable source information.
4. Avoid retaining duplicate formatted representations.
5. Use stable source indexes instead of repeated path keys where safe.
6. Store compact physical observations.
7. Use compact inline storage for common small diff results.
8. Investigate string interning or arena allocation only if profiling demonstrates a compelling need.

I would not start by introducing arenas, generalized string interning or a comprehensive redesign around numeric source IDs.

These changes could complicate correctness considerably for limited practical benefit.

---

# 10. Input latency and event-loop behavior

One particularly important finding from the current code is that background evaluation does not automatically guarantee a responsive terminal.

Some operations still run directly on the terminal thread.

## 10.1 Current polling behavior

The event loop contains a polling interval of approximately 30 ms.

This does not necessarily impose a 30 ms delay on keyboard input, since terminal events can wake the poll early.

It can, however, delay the publication of a completed background result.

I would measure separately:

```text
Keyboard event arrival
        ↓
Event processing
        ↓
Editor modification
        ↓
Preview submission
        ↓
Terminal draw
        ↓
Worker completion
        ↓
Worker result received
        ↓
Terminal redraw
```

If worker completion-to-redraw latency is material, we can consider:

- Adaptive polling intervals while evaluations are pending.
- A unified notification mechanism for terminal and worker events.
- More aggressive polling only during active interaction.

I would not immediately introduce asynchronous terminal input or another runtime merely to remove a polling interval.

## 10.2 Synchronous operations

The operations I would initially scrutinize most closely are:

### Execution-option changes

Changing Git, undo or dry-run settings currently revalidates the existing plan.

For a large collection, rechecking every source and destination on the main terminal thread could cause a noticeable pause.

If confirmed, move that revalidation into the existing worker, while preserving exactly the same plan and generated values.

### Directory browser

Opening a directory containing thousands of child directories may involve synchronous filesystem traversal and sorting.

We should test the browser independently of the main collection scanner.

### History recording

History is currently recorded as part of the approved-run lifecycle.

For a 100,000-file collection, storing all file trajectories and observations in SQLite may become noticeable.

We should measure:

- Database initialization.
- Transaction duration.
- File-row insertion.
- Observation insertion.
- Final outcome updates.
- Lock contention.

Any improvements must preserve the distinction between intended and completed filesystem changes.

I would not simply detach history writes into a fire-and-forget task.

### Rendering

Measure the cost of:

- Drawing the selected row.
- Formatting long paths.
- Unicode width calculations.
- Generating styled spans.
- Scrolling F2.
- Redrawing during resize.
- Rendering with all differences available.
- Rendering progress during execution.

The current visible-row approach is sound. The objective is to ensure collection size does not unexpectedly affect render cost.

---

# 11. Terminal restoration and execution safety

I would treat this as a separate stabilization exercise, not merely another benchmark.

## 11.1 Terminal restoration

The application should restore the terminal after:

| Scenario | Expected behavior |
|---|---|
| Esc from main editor | Clean exit |
| Ctrl-C before execution | Clean exit |
| Dry-run acceptance | Restore before reporting |
| Successful execution | Restore for reporting, resume session cleanly |
| Discovery failure | Remain operational or exit cleanly |
| Preview worker failure | Report error without leaving raw mode |
| Rendering failure | Best-effort restoration |
| History failure | Warn without corrupting terminal state |
| Git failure | Restore before reporting |
| Partial execution | Restore and preserve recovery information |
| Terminal resize | Preserve editor contents and recover when supported |
| Terminal disconnection | Best-effort cleanup |

The existing `Restore` guard is a good foundation.

A PTY-based test harness should verify:

- Raw mode disabled on exit.
- Alternate screen exited.
- Cursor visibility restored.
- Bracketed paste disabled.
- Normal shell input works afterward.
- Errors are emitted after restoration where applicable.

We should also investigate panic unwinding and signal behavior.

There are limits: process termination through `SIGKILL`, power loss or abrupt terminal destruction cannot guarantee cleanup. We should document those limits rather than promise impossible behavior.

## 11.2 Execution safety invariants

These should be non-negotiable throughout Phase 6F.

1. **A pending preview is never executable.**
2. **A stale preview is never executable.**
3. **A partially evaluated plan is never executable.**
4. **An Enter pressed while pending is never queued for later execution.**
5. **Cancellation never authorizes execution.**
6. **A recalled history program always requires fresh evaluation and approval.**
7. **Cached observations never bypass source freshness checks.**
8. **Character differences never determine execution eligibility.**
9. **The exact reviewed plan must be executed.**
10. **The undo journal contains only completed filesystem effects.**
11. **A failed history write must not replace or suppress execution errors.**
12. **An excluded source must never participate in a generated plan, including numbering.**

## 11.3 Cancellation during execution

I would explicitly distinguish preview cancellation from execution cancellation.

They are fundamentally different operations.

Cancelling preview evaluation is safe because the preview does not perform filesystem mutations.

Cancelling real execution may leave the collection partially renamed.

For Phase 6F, I recommend preserving the existing policy:

- Allow cancellation before execution begins.
- Do not introduce interactive cancellation during filesystem mutation.
- Continue journaling completed operations.
- Preserve recovery information on failure.
- Do not introduce automatic rollback.

If we eventually want cooperative execution cancellation, that deserves a separate design covering partial execution, Git state, created directories, undo publishing and history outcomes.

---

# 12. Correctness testing for caching and cancellation

Performance improvements should be accompanied by deterministic regression tests.

Many of these should use controlled synchronization rather than fragile timing assumptions.

For example, a scripted effect could deliberately pause a hash computation:

```text
1. Submit program A.
2. Wait until hashing begins.
3. Submit program B.
4. Release the hashing checkpoint.
5. Assert program A is cancelled.
6. Assert program B becomes current.
7. Assert only B can execute.
```

This is far more reliable than sleeping for a fixed number of milliseconds and hoping to observe a race.

### Cancellation tests

- Superseded evaluation during hashing.
- Superseded evaluation during EXIF lookup.
- Superseded evaluation during pattern matching.
- Program changes during discovery.
- Directory changes during discovery.
- Rapid valid-invalid-valid transitions.
- Exclusion changes during generator evaluation.
- Sorting changes during hashing.
- Repeated refreshes.
- Quit while evaluation is active.
- Late worker results after cancellation.

### Freshness tests

- File modified between evaluations.
- File replaced with another file of the same size.
- File changed while being hashed.
- File deleted while being hashed.
- File permissions changed.
- Symlink retargeted.
- File renamed externally.
- Explicit refresh after metadata changes.
- Missing or unreliable timestamp information.
- Cached EXIF miss followed by a changed file.
- Stale observations after successful execution.
- Target appearing after preview but before authorization.

### Equivalence tests

For each relevant program, compare:

```text
Uncached evaluation
        =
Cached evaluation
        =
Approved TUI preview
        =
Batch evaluation
```

With controlled physical observations and generator values.

The objective is not merely to produce identical destination strings, but to preserve:

- Source order.
- Sequence ranks.
- Random-draw association.
- Date-source precedence.
- Failure behavior.
- Exclusions.
- Manual corrections.
- Conflict detection.
- Trace evidence.
- History observations.
- Undo ordering.

---

# 13. Proposed implementation breakdown

I would divide Phase 6F into seven independently reviewable sub-phases.

## 6F.1 — Measurement infrastructure and baseline

**No deliberate runtime optimization.**

- Define the reference machine and build configuration.
- Add deterministic fixture generators.
- Add interpreter and preview benchmarks.
- Add physical observation counters.
- Add PTY interaction measurements.
- Add memory measurement scripts.
- Measure the existing implementation.
- Document the results and identified bottlenecks.

**Deliverable:** a reproducible performance baseline and a ranked list of problems supported by evidence.

This is the first decision gate. Subsequent optimization work should be informed by these results.

## 6F.2 — Cancellation and scheduling

- Implement cooperative evaluation cancellation where justified.
- Distinguish collection and program supersession.
- Make SHA-256 interruptible between buffered reads.
- Bound pending requests if necessary.
- Preserve stable generator semantics.
- Add deterministic concurrency regression tests.
- Repeat the relevant benchmarks.

**Deliverable:** superseded work no longer materially delays the current program.

## 6F.3 — Filesystem observation efficiency

- Audit physical reads by stage.
- Eliminate accidental duplicate metadata reads.
- Reuse compatible observations within an evaluation.
- Investigate snapshot and ordering integration.
- Preserve all safety-boundary checks.
- Repeat filesystem benchmarks.

**Deliverable:** measured reduction in redundant filesystem operations.

## 6F.4 — Session-local physical caching

Conditional on 6F.1 and 6F.3 results.

- Introduce freshness-validated SHA-256 reuse.
- Consider EXIF and filesystem date reuse independently.
- Define invalidation rules.
- Validate stable reads.
- Measure cache hits, misses, memory and I/O savings.
- Add physical source mutation tests.

**Deliverable:** expensive physical work is reused safely when justified.

## 6F.5 — Interactive responsiveness

- Investigate terminal-thread stalls.
- Optimize result publication latency.
- Address synchronous revalidation if necessary.
- Address directory browser responsiveness.
- Measure history recording.
- Introduce restrained scan/evaluation progress if justified.
- Verify large-collection input latency.

**Deliverable:** usable editing during discovery, interpretation and expensive physical observations.

## 6F.6 — Memory and allocation optimization

- Measure retained and transient memory.
- Identify largest allocation contributors.
- Optimize measured allocation hotspots.
- Validate memory across repeated sessions.
- Revisit diff-range storage if necessary.
- Repeat 100,000-source benchmarks.

**Deliverable:** predictable memory consumption without unbounded retention.

## 6F.7 — Final stabilization

- Terminal restoration tests.
- Preview-versus-batch equivalence.
- Execution authorization safety.
- Partial execution and recovery tests.
- History integration under failure.
- Real-terminal stress testing.
- Full correctness, lint, coverage and performance comparison.
- Update README, `PLAN.md`, `TODO.md`, TUI documentation and PR description.

**Deliverable:** Phase 6 completion report and final review candidate.

---

# 14. Proposed documentation and tooling

I would add a separate performance document rather than putting benchmark methodology and measurement tables directly into the TUI reference.

```text
docs/
├── mrn-tui.md
├── mrn-history.md
└── mrn-performance.md

scripts/
├── empty-tree.sh
├── mrn-benchmark.py
└── mrn-terminal-test.py
```

The exact Rust benchmark organization can be chosen after inspecting what can be exercised directly through the current binary crate without restructuring it.

Potential Makefile targets:

```bash
make bench-mrn
make bench-mrn-large
make test-mrn-terminal
```

The large benchmark should be explicitly requested. It should not run during ordinary `cargo test`, `make check` or routine CI.

I would initially keep timing-based assertions out of shared GitHub runners. Their performance varies too much to make narrow latency thresholds dependable.

Deterministic correctness tests, cancellation checkpoints and operation-count regression tests should run in regular CI.

---

# 15. What I would explicitly leave out

To keep Phase 6F focused, I would not introduce:

- A general-purpose cache framework.
- Persistent SHA-256 or metadata caches.
- SQLite-backed preview caches.
- A generalized event bus.
- A new logging or tracing architecture.
- Tokio or another asynchronous runtime.
- A collection-wide parallel interpreter.
- Parallel filesystem mutation.
- Partial or speculative execution.
- Automatic rollback.
- Filesystem watchers.
- Automatic background rescanning.
- Incremental instruction dependency graphs.
- A new MRN optimizer or virtual machine.
- Usage analytics or program prediction.
- New editing features.

Some of these might eventually prove useful, but they are not prerequisites for a responsive rename utility.

---

## My recommendation

I would proceed with **6F.1 first and stop for a results review before implementing any optimization**.

In particular, I want the baseline to answer these seven questions:

1. How much time is spent interpreting filenames versus checking filesystem safety?
2. How much work is wasted on obsolete program revisions?
3. How often is the same physical source read more than once?
4. Which operations still block the terminal thread?
5. How much memory does each additional source actually cost?
6. How expensive are the recently introduced history, trace and difference features?
7. Which changes would produce the largest improvement in the user's experience?

I would keep this work on the existing Phase 6 branch and PR, with separate signed commits for each implementation item.

**The first milestone should be evidence, not optimization.** Once we have the measurements, we can eliminate unnecessary work from the proposed sub-phases just as readily as we can add work that the measurements reveal.

No code changes made yet.
