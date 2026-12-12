# dlurl plan

This file replaces the earlier `PLAN.md`, `PLAN2.md` and `PLAN3.md`. Git history keeps the
originals. Where the three files disagreed, the newest decision (PLAN3) applies.

## 1. Goal

`dlurl` turns one URL into a durable local Markdown archive:

```text
<title-slug>-<url-hash>/
  <title-slug>.md      frontmatter + article
  NNN-<image-name>     downloaded images
```

Priorities, in order:

1. Clean, article-focused Markdown.
2. No loss of authored information.
3. Correct local image links.
4. Robust, bounded network and storage behavior.
5. Scriptable CLI.

## 2. Decisions that stay fixed

- Rust is the only runtime. No Node, browser or external extractor is mandatory.
- `rumdl fmt` is mandatory. There is no `--no-rumdl` option.
- There is no `--save-original-html` option.
- Existing archive folders are never reused or overwritten. There is no `--force` option.
- A page failure is fatal. An image fetch failure is a warning. A local storage failure is fatal.
- Extraction is conservative. When the choice is uncertain, keep the content and warn.
- A node is removed because of its structure and role, never because its text looks unimportant.
- No word-count threshold decides whether extraction succeeded.
- Metadata is never invented. Dates stay as source strings.
- Frontmatter uses fixed keys and JSON-encoded values. No template engine writes it.
- Ideas from MarkDownload, Joplin, Obsidian Clipper and Defuddle are reimplemented, not ported line by line.

## 3. Pipeline

```text
fetch bounded HTML                      fetch.rs
  -> parse DOM, resolve base URL        content.rs
  -> extract metadata                   metadata.rs
  -> recover lazy/noscript/srcset imgs  images.rs
  -> strip non-content, unsafe markup   content.rs
  -> select article root                extraction.rs
  -> remove redundant UI                cleanup.rs
  -> download retained images           download.rs
  -> rewrite img src in the DOM         content.rs
  -> convert to Markdown                markdown.rs
  -> prepend frontmatter, atomic save   lib.rs, storage.rs
  -> rumdl on a staging copy            format.rs
```

## 4. Information-preservation contract

Default cleanup must keep:

- All authored sections, in order.
- Paragraphs, lists, quotations and outbound references.
- Meaningful images, captions and alt text, including a cover image.
- Code, tables, equations, footnotes and citations.
- Title, author, source URL, article dates and article tags when available.
- Footnote and reference sections that lie outside the selected root.

A smaller output is not evidence of success. Fixture comparisons are.

## 5. Status

### Done

Fetching and storage:

- [x] Per-request timeout (`--timeout`), redirect limit of 10, custom `--user-agent`.
- [x] Three attempts with backoff. `Retry-After` is honored up to 30 seconds.
- [x] Byte limits on decompressed bodies (`--max-page-bytes`, `--max-image-bytes`).
- [x] Non-HTML pages and non-image resources are rejected by `Content-Type`.
- [x] Declared charset decoding.
- [x] Atomic writes. Storage failure stops new downloads and drains in-flight writes.
- [x] `--output` parent directory. Folder name is title slug plus URL hash, with `-2`, `-3` on collision.
- [x] `rumdl fmt` runs on a staging copy with `--rumdl-timeout`.
- [x] Image downloads run 8 at a time (fixed).

Metadata and frontmatter:

- [x] Title precedence: OpenGraph, Twitter, article H1, H1, `<title>`, hostname.
- [x] Author, published, modified, canonical URL, tags, social image.
- [x] JSON-LD Article/BlogPosting/NewsArticle, including arrays and `@graph`.
- [x] YAML-compatible frontmatter with `source`, `final_url`, `downloaded_at_unix`.

Preparation and extraction:

- [x] Head, scripts, styles, comments, event handlers and unsafe URI attributes are removed.
- [x] Relative links become absolute. `<base href>` is honored.
- [x] `iframe`/`object`/`embed` become titled links.
- [x] `--extract auto|full` and `--content-selector <CSS>`.
- [x] Auto mode picks one article, article-body container or main. Otherwise it keeps the body and warns.
- [x] Referenced footnotes outside the root are adopted.
- [x] Redundant TOC, duplicate H1, date labels and tag blocks are removed only when proven redundant.
- [x] A metadata cover is added when the selected root has no image.

Images:

- [x] `img[src]`, `srcset`, `data-src`, `data-original`, `data-lazy-src`, `data-srcset`.
- [x] `picture > source[srcset]` fallback and `noscript` image recovery.
- [x] DOM attribute rewriting (no string replacement). URL-level deduplication.
- [x] Failed downloads keep the absolute remote URL.
- [x] Extension inferred from `Content-Type` when the URL has none.

Markdown:

- [x] Open ATX headings and `-` bullets.
- [x] Fenced code with language hints. Fences grow for backtick runs. `<pre><br>` breaks are kept.
- [x] Simple tables become GFM. Complex tables stay HTML.
- [x] MathJax `math/tex` scripts and KaTeX annotations become `$...$` or `$$...$$`.
- [x] `audio`/`video` become source links.

Structure, tests, docs:

- [x] Content modules `metadata`, `content`, `extraction`, `cleanup`, `images`, `markdown`, `dom`.
- [x] I/O modules `fetch`, `download`, `storage`, `format`. `lib.rs` holds the options and the pipeline; the CLI is `ocd pkb dlurl` in `crates/ocd`.
- [x] 75 unit tests and 17 local-HTTP integration tests (1 more is opt-in, with real rumdl).
- [x] SQL Antipatterns regression fixture: 31 headings and full prose retained.
- [x] Golden fixture for the converter: every protected element kind.
- [x] README documents options, pipeline, policies and failure behavior.
- [x] Edition 2024, pinned toolchain 1.100.1.
- [x] Complexity limits enforced: cognitive complexity 10, nesting 4. `cargo lint` passes (section 6).
- [x] Raw HTML kept in the archive has a stable attribute order.
- [x] Stricter lints from txakurra-hero: `pedantic`, `nursery`, arithmetic, slicing and conversion lints.

### Pending

Code health:

- [ ] CI: `cargo fmt --check`, `cargo lint`, `cargo test`.
- [ ] Compile constant selectors once. Only `markdown.rs` does this.
- [ ] Commit `Cargo.lock`. `.gitignore` excludes it, and `--locked` depends on it.
- [ ] Remove the tracked `test.html` (1.4 MB), `test.md` and `rumdl.txt`. Ignore `.rumdl_cache/` and `.DS_Store`.
- [ ] `downloaded_at` in RFC 3339, next to or instead of `downloaded_at_unix`.
- [ ] `sanitize` visits the children of nodes it already removed. This costs time on large pages only.
- [ ] A present but unusable `data-srcset` hides `srcset`.

CLI:

- [ ] `--name <SLUG>`, `--no-images`, `--concurrency <N>`, `--strict-resources`.
- [ ] `--quiet` and `--verbose`.
- [ ] `--html <PATH|->` input and `--stdout` output.
- [ ] Optional `dlurl.toml` defaults.

Resources:

- [ ] `resources/images/` subdirectory.
- [ ] Deduplication by content hash, and hash-based filenames.
- [ ] Total archive size limit.
- [ ] `resources.json` manifest (URL, final URL, path, type, size, hash, status, error).
- [ ] `dlurl repair <folder>` driven by the manifest.
- [ ] Optional favicons, media, linked documents and CSS `url(...)` assets.

Extraction and conversion:

- [ ] Fixtures for multi-author metadata, percent-encoded fragments and collapsible `details`.
- [ ] Markdown `[^id]` footnote syntax.
- [ ] MathJax v3 generated nodes (today they stay HTML).
- [ ] Verify `sub`, `sup`, `del`, `ins`, strikethrough and task lists through html2md.
- [ ] Evaluate a scoring extractor (Rust-native, or an optional pinned Defuddle bridge) only if
      deterministic selection fails on new fixtures.
- [ ] Evaluate a converter replacement only if html2md needs extensive workarounds.
- [ ] `--image-style markdown|referenced|obsidian|original|none`. No base64 style.
- [ ] Strip-links mode.

Metadata:

- [ ] Description, site name, language, word count, favicon.
- [ ] JSON-LD `@id` resolution, schema title and image.

Deferred until a concrete need exists:

- [ ] Template system (`--template`, `--template-dir`, filters, selector/meta/schema variables, triggers, typed properties).
- [ ] Headless browser mode (`--browser chromium`).
- [ ] Obsidian URI and Joplin integrations.
- [ ] `robots.txt` handling.
- [ ] Release binaries for macOS, Linux and Windows.

Dropped:

- `--no-rumdl`, `--save-original-html`, `--force`, base64 images.
- A seven-module rearrangement done only for its own sake.

## 6. Refactor record: complexity, reliability, readability

Complete. This section records what was done and the rules that now apply.

### 6.1 Rules

- Workspace `Cargo.toml` (`[workspace.lints]`, inherited by every crate): `cognitive_complexity = "deny"`, `excessive_nesting = "deny"`.
- `clippy.toml`: `cognitive-complexity-threshold = 10`, `excessive-nesting-threshold = 4`.
- rustc lints: `unsafe_code` is denied and `missing_docs` warns, which `cargo lint` turns into an error.
- `pedantic` and `nursery` are denied, plus `arithmetic_side_effects`, `indexing_slicing`, `string_slice`, `as_conversions`, `panic_in_result_fn`, `exit` and `unchecked_time_subtraction`.
- Panics are denied outside tests: `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `unreachable`.
- `cargo lint` runs `clippy --workspace --all-targets --all-features --locked -- -D warnings`.
- `make complexity` ranks functions by score.
- `excessive_nesting` counts closures and `async` blocks. Prefer named functions to nested closures.
- Do not add `#[allow]` for either lint.

The configuration follows `~/src/txakurra-hero`, with a nesting limit of 4 where that project uses 5.

### 6.2 Result

| Location | Before | After |
| --- | --- | --- |
| `select_content` | 38 | 2, in `extraction.rs` and `cleanup.rs` |
| `markdown::convert` closure | 19 | removed. Highest in file: 4 |
| `content::prepare` | 18 | 1. Highest in file: 5 |
| `metadata::visit_articles` | 15 | 3 |
| `metadata::extract` | 14 | 1 |
| `main.rs` | 875 lines | 169 lines |
| Lint findings | 33 | 0 |
| Tests | 38 | 92 |

The highest score in non-test code is 6. The highest in test code is 10.

### 6.3 Steps taken

1. `dom.rs`: shared DOM helpers.
2. Edition 2024 and let-chains. Pinned toolchain.
3. `extraction.rs` split into root selection and reference adoption. Redundant-UI rules moved to `cleanup.rs`.
4. `markdown.rs`: one renderer per element kind. Selectors compiled once per page.
5. `content.rs`: `classify` decides and `apply` mutates. The URL rule is the pure function `normalized_url`.
6. `metadata.rs`: `extract` split by source. `visit_articles` split into walk, test and apply.
7. `images.rs`: `recover` split into three passes.
8. `main.rs` split into `fetch.rs`, `download.rs`, `storage.rs` and `format.rs`. One Content-Type parser. `Retry-After` travels inside the fetch failure. Named image types and limits.
9. Fixture server flattened. Oversized tests split by topic.

Each step was checked by comparing the CLI Markdown for the fixtures before and after, byte for byte.

### 6.4 Behavior changes made on purpose

Each has its own commit.

- Audio alone does not count as content. A page with only an audio element and no text is an error.
- Raw HTML kept in the archive keeps attribute source order (`scraper` feature `deterministic`).
- Text beside an image inside a `noscript` is kept.
- A `noscript` without an image is removed.
- Fetch errors and warnings name the URL once. A redirect adds `redirected to <final URL>`.

## 7. Research record

Sample comparison (same article, dlurl before extraction work versus Obsidian Web Clipper):

- dlurl output was 32,529 bytes. Obsidian output was 15,515 bytes.
- Both kept the same 31 headings and the same prose.
- The difference was site chrome, JSON-LD, scripts, a generated TOC and body-level metadata.
- Obsidian dropped the cover image and the article tags. dlurl keeps both on purpose.

Upstream sources reviewed (both MIT):

- Obsidian Clipper `6d56d618b00bd970aa738d6a7a61edee27783e81` (1.7.1): `src/content.ts`,
  `src/utils/content-extractor.ts`, `src/managers/template-manager.ts`.
- Defuddle `6152604f54593bd05fc4dc401810069882658340` (0.19.2): `src/defuddle.ts`, `src/metadata.ts`,
  `src/constants.ts`, `src/removals/selectors.ts`, `src/removals/content-patterns.ts`, `src/markdown.ts`.

Limits of that research: Defuddle was not rerun, and browser-dependent behavior was not measured.

See `docs/complexity.md` for background on the complexity metrics.
