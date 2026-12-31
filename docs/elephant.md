# Elephant — have I seen this before, and where would I put it?

**Status: design draft.** No commands or storage formats below are implemented contracts.

An elephant never forgets. I download whatever catches my interest, but I file it carefully. The folders in my library describe how I think about the material. Elephant should remember what I have seen and learn from where I put things, without taking ownership of the library.

The two questions require different kinds of evidence. **Use the bytes to recognize a repeat. Use the contents and my filing history to suggest a destination.** Being about the same subject is never enough to declare two files duplicates.

## A day with Elephant

Point a per-user daemon at `~/Downloads` and one or more library roots. It inventories the library in place. Existing downloads become a baseline, not a flood of notifications. A client shows indexing progress, incomplete coverage and files that could not be read.

- `paper (3).pdf` finishes downloading. Elephant says **Already in library** and shows `Library/Computing/Databases/Indexes/B-trees.pdf`. Neither the name nor the download URL had to match.
- A second PDF matches something seen in Downloads last year but no longer on disk. Elephant says **Seen before**, gives the date and last known location, and offers filing suggestions because there is no known live library copy.
- `camera-ready.pdf` is new. Elephant suggests `Computing/Databases/Indexes` ahead of `Algorithms/Trees`. The first folder contains two papers on write amplification and LSM trees; the second contains a more general survey. The client shows these examples, not just a score. I can choose another folder or file it myself later.
- A course folder arrives in pieces. After it settles, one notification says **8 already filed, 3 new, 1 unreadable**. I can expand the results. Elephant does not tell me to discard the folder.

Initially Elephant only reads files. Choosing a destination records intent; it does not move a file. The library remains usable with Elephant stopped or uninstalled. This is not a managed archive, a backup, a sync service or a tool for automatically deleting duplicates.

## Existing programs and what to borrow

These are documented behaviors and project claims, not results of hands-on testing. The links point to the relevant manuals, project descriptions or support discussions. The last column is a proposal for Elephant, not a claim about another product's internals.

| Program | Relevant features and published techniques | Implication for Elephant |
| --- | --- | --- |
| [DEVONthink — Classify and See Also](https://discourse.devontechnologies.com/t/how-to-use-the-ai-features-to-file-documents-into-databases/58287) | Suggests groups based on content and location; users can file directly from the suggestions. See Also surfaces related documents. | Closest interaction model. Show both the proposed folder and the documents that support it. Use ordinary directories as groups. |
| [Tidy Sloth](https://github.com/mohamedaminehamdi/tidy-sloth) | Treats already-filed items as labeled examples. Uses TabPFN on metadata such as extension, size, capture date, GPS, download site and filename features to predict folders. | Closest learning setup. Test a metadata-only baseline, but check whether it can distinguish two subjects published by the same site as PDFs. |
| [tidyup](https://github.com/erovelli/tidyup) | Watches a directory, uses local embeddings, stores operational state in SQLite and proposes an organization for review. | Try local semantic retrieval, but rank the user's existing folders rather than inventing a new structure. |
| [Paperless-ngx — ingestion](https://docs.paperless-ngx.com/usage/) and [matching](https://docs.paperless-ngx.com/matching/) | OCRs documents without text, can produce PDF/A, and assigns tags, correspondents, types and storage paths using text rules or learned matching. | Extract text before paying for OCR. Keep topic, document type and actual storage path separate. No need to rewrite originals. |
| [Hydrus Network — import options](https://hydrusnetwork.github.io/hydrus/getting_started_import_options.html) | Importers can recognize previously deleted files and exclude them from re-import. Scheduled import folders use configurable import policies. | Remember a content identifier after its last path disappears. Distinguish history from availability; never suppress the user's download. |
| [Hazel — actions](https://www.noodlesoft.com/manual/hazel/attributes-actions/action-reference/) | Applies rules to monitored files and folders, with actions such as moving files and explicit handling of destination name conflicts. | Allow simple exclusions and pinned routing rules. A filename collision is a separate question from content identity. |
| [Recoll — monitoring](https://www.recoll.org/usermanual/webhelp/docs/RCL.INDEXING.MONITOR.html) and [manual](https://recoll.org/usermanual/usermanual.html) | Incremental full-text indexing, external format handlers, diagnostics for missing helpers and retries for failed files. | Keep a searchable catalog even when some extractors are unavailable. Expose those gaps to the client. |
| [Syncthing — scanning](https://docs.syncthing.net/users/syncing) | Combines filesystem notifications with periodic scans and hashes changed files. | Watch for responsiveness; reconcile for correctness. Do not implement synchronization. |
| [Czkawka — core algorithms](https://github.com/qarmin/czkawka/blob/master/instructions/INSTRUCTION_CORE.md) | Separates duplicate files from similar media. For similar images it caches perceptual hashes and uses a BK-tree to search by Hamming distance. | Reuse derived features and offer a separate “looks similar” result for resized or recompressed images. |
| [Immich — search](https://docs.immich.app/features/searching/) and [duplicates](https://docs.immich.app/features/duplicates-utility/) | CLIP supports natural-language image search and visual similarity grouping for review. | Visual subject matter can help route images even without filenames or tags. Similarity remains advisory. |

**What to validate before building much:** try Classify on a representative document collection and compare a folder predictor such as Tidy Sloth with the baseline below. The reason to build Elephant is the combination of historical recognition, an unmanaged filesystem library, and recommendations learned from that library. A useful prototype should demonstrate that combination before adding a large model or a rich UI.

## Proposed architecture

```text
library roots ─┐
               ├─ watch + reconcile → durable work queue → stable file → hash + history lookup
Downloads ─────┘                                                │                 │
                                                     extract / reuse text     repeat notice
                                                                ↓                 │
                                             topics + folder ranking → review inbox
                                                                            ↕
                                         client ← local IPC → daemon + SQLite → desktop alerts
```

Run one daemon per user, initially in the foreground for debugging, later under the OS user service manager. The daemon owns database migrations, writes, workers and notifications. The client uses a versioned local protocol (e.g. JSON over a user-only Unix socket); it never needs to open a live database. No network listener or hosted inference by default.

Start with SQLite on local disk, [FTS5](https://www.sqlite.org/fts5.html) for text search and ranked retrieval, and a bounded pool of workers. Serialize short write transactions; never hold one while reading a video or running OCR. Prioritize new downloads over background enrichment. Cap concurrent reads per volume and CPU-heavy work separately.

### What the database remembers

| Record | Purpose |
| --- | --- |
| Root and folder | Role (library or inbox), configured path, volume identity, availability, last successful scan generation; folder hierarchy and eligibility for recommendations. |
| Content | Full-file SHA-256 and byte count, detected format, first and last observation. One content record can have many locations. |
| Location history | Root, losslessly stored relative path, file identity where available, size, modification time, content ID and observation interval. Replacing bytes at the same path ends one interval and starts another. |
| Arrival and batch | A distinct download occurrence, optional containing folder, timestamps, outcome, prior matches and review status. A unique occurrence ID distinguishes retries from genuine repeat downloads. |
| Derived data | Extracted text, metadata, language, weighted topic phrases, optional vectors, extractor/model versions, status and failure reason, keyed by content and version. |
| Classification and feedback | Observed library folder, explicit topic labels, user choice or rejection, candidate folders, supporting examples and ranker version. Preserve which values were observed, inferred or supplied. |
| Jobs and inbox | Pending work, retry time, worker lease, notification key and delivery/read status. Restart expired jobs without creating a second review item. |

The filesystem is authoritative for current placement. A missing path is not proof of deliberate deletion. Keep the digest and observation history when the last copy disappears; make retention of extracted text separately configurable. A rebuild from files can restore current placements but **not** historical sightings or corrections. Provide a consistent database backup and restore path, and a way to deliberately forget a record and its derived data.

### Watching and recognizing downloads

1. Configure disjoint roots, exclusions and temporary suffixes. Do not follow symlinks by default. Subscribe before the initial walk and replay dirty paths afterward. Use native events through a library such as [notify](https://docs.rs/notify/) with polling where necessary. Rescan on overflow, restart, remount and periodically. Never retire paths from an incomplete or failed walk.
2. Treat events as hints. Coalesce writes and renames, ignore `.part`, `.crdownload` and similar intermediates, and wait for unchanged size and modification time across a quiet interval. A pause is not proof of completion. Prefer a final rename or completion signal when available. Check identity and metadata before and after streaming the file; retry if changed or replaced. Reopen an arrival if writing resumes.
3. Hash all stable files, including unsupported formats. In one serialized transaction look up **prior** observations, record this occurrence and enqueue its result. Exclude the occurrence itself, replays and known renames. Two independent copies with identical bytes are two arrivals, not two extraction jobs. Never rely on filenames, URLs, size alone or partial hashes for an exact match.
4. Report **in library**, **previously seen in Downloads**, or **historical/offline** with dates and paths. Verify a claimed live path still exists and refresh stale observations. A match in a seeded library proves possession, not that Elephant witnessed a download. During initial indexing or an outage, label misses **no known match — coverage incomplete** and recheck after catch-up.
5. Persist the review item before attempting an OS notification. Use one notification key per arrival or batch, update it as enrichment finishes, and retain the inbox if desktop alerts fail. A later real download should notify again. A restart or a rescan alone should not.

For a **downloaded directory**, recursively enumerate regular files and group arrivals by the new top-level directory. Reset the batch quiet timer as children change. Compare children against history before the batch; report repetitions within the batch separately. For exact tree repeats, compare sorted manifests of relative paths and content IDs, ignoring the outer folder name. Equal content sets with different layouts are overlap, not identical trees. Do not declare a complete match with unreadable or pending children. Update the same review item for late arrivals. Suggest one destination for the folder only when its new members agree; otherwise show separate recommendations. An archive is one opaque file initially, not an instruction to unpack it.

## Understanding the contents

“Remember the contents” means searchable extracted information plus a fingerprint, **not** another copy of the original. Always retain an extraction status. A locked PDF should still trigger an exact-repeat alert.

| Input | First useful representation | Later enrichment |
| --- | --- | --- |
| PDF | Title, author, headings and embedded text via Poppler `pdftotext`; keep page boundaries. | Render low-text pages and OCR with [Tesseract](https://tesseract-ocr.github.io/); select configured languages and record page coverage. |
| Text, HTML, office documents, ebooks | Decode text, strip markup, use a format-aware helper such as [Apache Tika](https://tika.apache.org/) for richer formats. | Section-aware retrieval, language-specific tokenization and metadata cleanup. |
| Image | Dimensions, EXIF/IPTC captions and keywords, OCR for screenshots or scans. | Perceptual hashes for near copies; local image/text embeddings for subject recommendations. |
| Video | Container metadata and subtitle tracks via `ffprobe`/FFmpeg. | Sample representative frames and optionally transcribe audio locally; aggregate per video so long clips don't dominate. |
| Unknown, corrupt or encrypted | Filename, detected type, size and digest when readable. | Retry on helper updates or explicit request; abstain when evidence is inadequate. |

Run parsers as restricted subprocesses without network access where supported. Limit time, memory, pages, decoded pixels, output size and temporary storage. Never run downloaded code or macros. Partial extraction must be visible. Cache by digest and extractor version so a rename is cheap and an upgrade can reprocess only affected items.

## Learning where things belong

**Predict a folder, not a generic category.** A paper on tree indexes might be about algorithms and databases. The user's decisions determine which distinction matters. Topics are searchable descriptors; the directory is the filing decision.

### First ranker: retrieve examples and vote

1. Use each currently filed library item as a labeled example. Exclude Downloads, temporary folders and user-designated catch-alls. Collapse repeated copies within a folder; split a content item's vote across multiple legitimate placements. Never train on an unconfirmed suggestion.
2. Extract distinctive terms and phrases using corpus frequency. Weight titles and headings above body text; downweight repeated headers, publisher boilerplate and references. Store the best phrases as provisional topics. Keep manual labels separate. Do not include the example's destination path in its document text.
3. Query FTS5 with a bounded set of informative terms. Retrieve, for example, the best 30 distinct related items by BM25. Show the strongest matching phrases and example filenames. Use filename and metadata as weaker evidence when text is sparse.
4. For each candidate folder, sum reciprocal ranks `1 / (rank + 1)` for its best three examples, starting at rank 1, adjusted for multiple placements. Capping contributions limits the advantage of huge folders. Use overlap with folder-name tokens as a tie-breaker. These are starting parameters, not probabilities.
5. Return up to three existing destinations. If neighboring subfolders disagree, offer their meaningful common parent if allowed. If matches are weak, the only common parent is the root, or there are no examples, say **not enough evidence**. Let the user browse instead. Empty folders can be pinned or selected manually.
6. Record choices, dismissals and corrections. When the same bytes appear in the library, refresh the observed label even if filed outside the client. Do not infer intent from a disappearance alone. Revalidate suggested paths after a folder rename or removal.

For a second experiment, embed document sections locally, retrieve by cosine similarity and combine lexical and semantic result lists using reciprocal rank fusion. Deduplicate sections by document before voting. This could help when the vocabulary or language differs. Compare against the lexical baseline before accepting model downloads, memory cost or a vector index. For media, compare vectors only in compatible model spaces. Keep “related”, “possible alternate edition” and “same bytes” distinct in every view.

## Client sketch

Illustrative spelling only; whether this lives under `ocd pkb`, a top-level command or a separate binary is open.

```text
elephant status                      # roots, coverage, queue, failed helpers, last scan
elephant inbox                       # unread arrivals and folder batches
elephant show 42                     # matches, timeline, topics, ranked paths and why
elephant check ./paper.pdf           # read-only lookup; do not count as an arrival
elephant search 'write amplification' # text, topics, paths and historical hits
elephant choose 42 --folder 'Computing/Databases/Indexes'
elephant dismiss 42
elephant scan --root Library
elephant retry --failed
elephant pause                       # suspend work; reconcile on resume
elephant resume
```

Support machine-readable responses and stable IDs. Show when the daemon is unavailable rather than reporting an empty library. Desktop notifications should open the corresponding review item; offer a private mode that hides names and topics on screen. Protect database, logs, backups, socket and temporary files with user-only permissions. Avoid logging document text or download URLs.

If filing is added later, make it a separate reviewed operation: show the complete target, recheck source identity and destination availability, reject collisions and journal completed changes for undo. A recommendation is never consent.

## How we'll know it works

- **Recognition:** replay renamed copies, same-name replacements, deleted files downloaded again, simultaneous identical downloads and changed PDF editions. Check the prior location and availability, not just the match flag. A similar document must never produce an exact-repeat alert.
- **Reliability:** simulate slow writes, temporary renames, a folder copied in waves, dropped events, a disconnected drive, parser timeouts and a crash between persistence and notification. Require one durable review item per occurrence or batch, eventual catch-up and no changes to source files.
- **Recommendation quality:** hide a sample of known placements, remove all copies of each held-out digest from the examples and rebuild corpus statistics without them. Keep related editions or course bundles together. Use only information available before filing, not the final path or a user-renamed filename. Prefer a chronological replay once arrival history exists.
- **Compare:** most frequent folder, filename/metadata only, lexical neighbors, then hybrid retrieval. Report top-1 and top-3 folder accuracy, fraction receiving suggestions, accuracy among those suggestions and wrong high-confidence suggestions. Break out small folders, scans and media. Track manual corrections on real downloads; a dismissal is not necessarily a wrong prediction.
- **Cost:** measure initial scan throughput, idle CPU, database growth, time from stable file to repeat alert and time to suggestion separately. A large OCR backlog should not delay recognition.

## Suggested implementation order

1. **Memory first:** read-only inventory, digest/history database, watched arrivals including folders, reconciliation, notifications and client inspection. Prove the distinction between “seen” and “still here.”
2. **PDF filing experiment:** extract text, search, derive topics, rank existing folders and collect corrections. Run the held-out evaluation before expanding the ranker.
3. **Broaden coverage:** OCR, office formats, image and video metadata, then optional local semantic models where evaluation shows a benefit.
4. **Optional actions:** only after review of the recommendation workflow, consider assisted moves and undo.

## Questions for the next design pass

- Which OS, library size, languages and removable or network volumes should the first prototype support?
- Should a repeat mean identical bytes only, or should alternate editions and re-encoded media also generate a separate, quieter alert?
- Which folders are reliable examples, which are staging areas, and should whole course folders stay together even when their topics differ?
- After deletion, should Elephant retain searchable text, just the digest and dates, or also the last path? What should “forget” do if the file still exists on disk?
- Is the desired client primarily a terminal inbox, a desktop notification with actions, or both? Should choosing a folder ever move the item?
