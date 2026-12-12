# dlurl

Library crate behind `ocd pkb dlurl`. The command line lives in
`crates/ocd/src/ocd/pkb/dlurl.rs`.

Download a webpage as portable Markdown and local images in a title-slug/URL-hash folder.
Article selection and DOM cleanup happen before resource downloads. `rumdl fmt`
is mandatory and runs on a staging copy after Markdown/frontmatter generation.

```sh
cargo run -- pkb dlurl https://example.com/article --output ./archive
cargo run -- pkb dlurl https://example.com/article --extract full
cargo run -- pkb dlurl https://example.com/article --content-selector '.entry-content'
```

## CLI options

| Option | Default | Meaning |
| --- | --- | --- |
| `--output <DIR>` / `-o` | `.` | Parent directory for the archive |
| `--extract auto\|full` | `auto` | Conservative article selection or cleaned full body |
| `--content-selector <CSS>` | none | Exactly one body element; conflicts with explicit `--extract` |
| `--timeout <SECONDS>` | `30` | Timeout per HTTP attempt, including response body |
| `--user-agent <UA>` | `dlurl/0.1 (+https://github.com/) reqwest` | Header for page/image requests |
| `--max-page-bytes <BYTES>` | `10485760` (10 MiB) | Maximum decompressed webpage body |
| `--max-image-bytes <BYTES>` | `26214400` (25 MiB) | Maximum decompressed body per image |
| `--rumdl-timeout <SECONDS>` | `30` | Formatter subprocess timeout |

Numeric limits must be positive. `--content-selector` cannot be combined with
`--extract`, even `--extract auto`. Invalid CSS, zero/multiple matches and non-body
roots are errors **before creating an archive directory**. No `--no-rumdl` or
`--save-original-html` option exists.

## Processing order and module boundaries

1. Fetch with bounded retries, timeout and decompressed-body limits; decode the
   declared charset (`src/fetch.rs`).
2. Parse into an owned scraper DOM and resolve the first valid HTTP(S) base href
   against the final URL. Extract original metadata before scripts/head disappear
   (`src/metadata.rs`).
3. Recover static lazy/noscript/responsive image sources (`src/images.rs`). No
   page code executes and no CSS loads.
4. Strip non-content/unsafe markup and normalize URLs (`src/content.rs`).
5. Select content and adopt referenced external definitions
   (`src/extraction.rs`), then remove confirmed redundant TOCs/title/tag blocks
   (`src/cleanup.rs`).
6. Discover/download normalized distinct img sources in retained content only
   (`src/download.rs`).
7. Rewrite successful image attributes to relative local paths in the DOM.
8. Convert HTML with code/math/table protection and normalized presentation
   (`src/markdown.rs`); prepend escaped YAML frontmatter.
9. Atomically save (`src/storage.rs`); format a sibling copy with mandatory rumdl
   and publish by rename (`src/format.rs`).

`PreparedPage` owns original metadata, base/final URLs, diagnostics and the DOM.
Preparation/selection/conversion are synchronous and perform no network I/O.
Networking/storage policies live in `fetch`, `download`, `storage` and `format`,
and `main` holds only the CLI and the pipeline; content heuristics cannot suppress a
local storage error. No Node, browser or external extraction engine is required.

## Article selection and preservation

### Auto (default)

Prefer one article/role=article. Keep its complete contents, not just its largest
paragraph block; this preserves figures and sibling sections. If there is no
article, try one `.entry-content`, `[itemprop=articleBody]`, or `.article-content`.
Otherwise choose a unique main/role=main container. With multiple articles, keep
main or fall back to the body: never pick an arbitrary first card. Empty or
uncertain candidates cause a warning and cleaned-body fallback. There is no
minimum word count; short, code-only, list and image articles are valid.

Outside a selected root, referenced same-document definitions are adopted,
including their containing list item/aside. References remain absolute source
URLs rather than guessing renderer-specific local anchor slugs. Percent-encoded
fragment IDs and complex cross-document citation relationships are not inferred.

A recognized TOC container (`#ez-toc-container`, `.toc`, `#toc`, or a TOC-labelled
nav) is removed only if its links are same-page heading links, it contains no
protected figures/code/tables/quotations, and no unique prose remains after its
labels are accounted for. Substantive outlines stay. A matching document H1 is
suppressed because the title is in frontmatter; other headings remain.

Tag blocks are removed only when their visible values are retained in metadata.
Numeric time labels are removed only when their datetime exactly matches a
retained metadata timestamp; annotated or uncertain times remain. A redundant
Published/Updated wrapper is removed only when it contains nothing else.
Unknown byline/date/category/attribution blocks remain rather than risk losing
information. Broad class-name blacklists, blanket aside/footer/hidden-element
removal, and prose summarization are deliberately avoided. This conservative
policy can leave some site UI in unusually broad article containers.

A metadata cover is added once when an automatically selected root has no images.
An existing body cover/figure is never removed just because it matches metadata.
Explicit selectors do not receive invented cover content.

### Full and explicit selectors

Full retains all prepared body content, including comments/navigation/sidebars,
without TOC/title/tag removal or cover injection. It is an escape hatch for
non-article pages, not original HTML archival: scripts/styles remain stripped.
Explicit selection must match one body element; it never silently chooses a
fallback root. Both modes still perform safety cleanup and URL normalization.
A body with no usable text or supported content structures is an error, not a
successful empty clipping. Images, code blocks, tables, math and
video count as content without text. Audio alone does not.

## Frontmatter and filenames

Filename title priority: OpenGraph, Twitter, article H1, other H1, HTML title,
then the final URL hostname (ultimately `page` if no hostname exists).
No speculative splitting of hyphenated titles is performed.

Archives use `<title-slug>-<hash>/`, for example
`understanding-rust-lifetimes-0f115db062b7/`. The slug contains lowercase ASCII
letters/digits separated by hyphens, is limited to 70 characters (at a word
boundary when possible), and falls back to the final URL hostname if the title
has no usable ASCII characters. The Markdown filename retains its existing
unbounded title slug.

The hash is the first 12 lowercase hexadecimal characters of SHA-256 over the
serialized final response URL after redirects. Query parameters, their order,
and any fragment in that URL are retained. The requested URL, HTML canonical
URL, title and content do not determine the hash. This 48-bit suffix is a
naming aid, not an integrity check or a guarantee of uniqueness.

Existing entries are never reused: subsequent downloads reserve `<name>-2/`,
`<name>-3/`, etc., using the first available name. Directory creation is atomic,
so concurrent downloads cannot select the same folder. Files and symlinks also
occupy a name. A changed title may produce a different base name for the same
URL. Existing UUID folders and partial downloads are left untouched; failures
can leave a partial folder that future downloads skip.

```yaml
---
title: "Article: SQL & Rust"
source: "https://example.com/requested"
final_url: "https://example.com/article"
downloaded_at_unix: 1791504000
author: ["Horia"]
published: "2022-09-06"
modified: "2022-09-09"
canonical_url: "https://example.com/article"
tags: ["sql", "book summary"]
---
```

`source` is the requested URL; `final_url` records redirects. Canonical/social
image URLs are page assertions, not evidence of additional fetches.
`downloaded_at_unix` is generation time in UTC Unix seconds. Unknown optional
fields are omitted; dates remain source strings, with no locale guessing.

OpenGraph/Twitter/meta values take precedence for implemented fields. JSON-LD
arrays and @graph support Article/BlogPosting/NewsArticle author/date/keyword
fallbacks; unrelated WebSite objects are ignored. Article bylines, machine-readable
time attributes, and article rel=tag links provide additional fallbacks. General
schema @id resolution and schema title/image extraction are not implemented.
Malformed optional JSON-LD warns without discarding the body. No article abstract,
author, or date is fabricated, and site-wide tag clouds are not harvested.

Fixed keys and JSON-serialized strings/lists form a YAML-compatible subset.
Quotes, newlines, control characters, colons and non-ASCII text cannot inject
keys. There is no template execution, raw JSON-LD dump, or application-specific
wikilink syntax. Source header/byline blocks may remain where duplication cannot
be proven safely.

## Images and URLs

HTTP(S) href/src/poster attributes become absolute using the effective base URL.
Mailto/tel links and inline data:image img sources remain. Unsupported URI schemes
are removed with warnings that do not echo potentially sensitive attribute data.
Same-document fragments remain absolute source links; local anchor rewriting is
not attempted. Failed image downloads retain absolute remote src values.

Image discovery includes:

- Ordinary img[src], including unquoted/encoded attributes.
- data-src, data-original, data-lazy-src and data-srcset.
- img srcset, choosing the largest declared width/density candidate.
- Picture/source srcset when the fallback img lacks its own usable source.
- Parsed noscript image fallbacks, sanitized like the rest of the DOM.
  Text beside the image inside the noscript is kept.
  A noscript block without an image is removed.

Commas inside data-URL tokens are preserved by srcset parsing. This is a static
choice, not responsive browser layout: media queries, viewport, MIME support,
and mixed invalid descriptor lists are not emulated. Candidates remain subject
to URL validation, image Content-Type checks and byte limits. Inline data images
are not downloaded. URL deduplication strips image fragments; content hashes and
visual duplicate detection are not implemented. Multiple references can share a
local image file without being removed from the article.

## Markdown fidelity and cleanup boundaries

Output uses open ATX headings, `-` bullets and fenced code with recognized
language hints. Code payloads are protected before html2md's global whitespace
cleanup and restored afterward, retaining blank lines, indentation and literal
backticks. Fences grow when the source contains backtick runs. No global escape
removal or arbitrary code/prose rewriting is performed.

Simple tables are emitted as rectangular GFM, padding ragged rows instead of
losing trailing cells. Tables with captions, code/math, merged cells or nesting
remain prepared HTML.
Known math scripts and KaTeX annotations retain LaTeX; unknown MathML/MathJax
remains prepared HTML rather than a guessed formula. Figures/captions and ordinary
blockquote/list content pass through conversion. Audio/video source links are
retained when available; media streams are not downloaded. Footnote text is
preserved, but normalized Markdown `[^id]` footnote syntax is not generated.

Head, scripts, styles, comments, base/meta/link, frame/frameset and applet elements
are removed. Recognized math scripts become inert payloads first. Event-handler,
style, srcdoc, action and formaction attributes are stripped. Escaped script
examples inside pre/code remain literal text. Iframe/object/embed becomes a titled
HTTP(S) source link when possible; unsupported sources are dropped. Hidden authored
content is not automatically discarded. This is **not a browser-grade sanitizer**
for displaying arbitrary HTML as a trusted interactive document.

## Failure behavior

- Main page failures are fatal; explicitly non-HTML page responses are rejected
  before archive creation. HTML/XHTML or absent Content-Type are allowed.
- At most three attempts for transient connection/timeouts/body transport errors,
  HTTP 429 and 500/502/503/504. Backoff is 250 then 500 ms. Retry-After seconds or
  HTTP dates are honored up to 30 seconds; longer waits fail rather than retry
  early. Total time can exceed the per-attempt timeout.
- Byte limits apply while reading chunked/decompressed bodies, not just headers.
  Permanent HTTP/content/size/storage failures are not retried.
- Image fetch failures warn and continue. Non-image headers are rejected; absent
  headers are allowed. This checks headers, not actual image decodability.
  Download/failed/skipped counts and incomplete-archive warnings go to stderr.
- Local creation/write/sync/rename failures are fatal and stop new downloads;
  in-flight operations drain for cleanup. Completed files remain for diagnosis.
- Atomic temporary-sibling writes prevent partial final files. Handled failures
  clean temporary files; a hard kill may leave hidden `.dlurl-*` siblings.
- Missing, nonzero or timed-out rumdl is fatal. The unformatted Markdown remains
  intact and its path is reported. Successful formatting publishes atomically.

## Documentation and checks

Rustdoc documents ownership, selection decisions, safety/fallback rules, resource
contracts and converter limitations. Generate it, including internal modules:

```sh
cargo doc --no-deps --document-private-items
cargo fmt --all --check
cargo test --workspace
cargo lint
# Optional acceptance test using the installed real formatter:
cargo test -p ocd-cli --test dlurl_requests supplied_article_survives_real_rumdl -- --ignored
```

Tests use bounded local HTTP fixtures, isolated formatter stubs and process
watchdogs. No network access or installed rumdl is required; shell-based stub
tests run on Unix. The tracked SQL Antipatterns fixture was derived from the
user-supplied older Monolith capture, with its image replaced by a fixture URL.
A separate prose reference verifies all 31 section headings and article text;
normalization allows Markdown notation/soft wrapping only. Other tests explicitly
protect code whitespace, math payloads, merged/ragged tables, short articles,
listings, footnotes, selection errors, responsive images, metadata and failure
behavior. The old untracked test.html and output directories are not test inputs.

Browser rendering, a Defuddle bridge, a general template system, resource manifests
and repair remain out of scope. PLAN.md describes the status, evidence and broader goals.
