# Cindrix Publisher: development roadmap and work-package register

The one authoritative roadmap. It is a working document: update status and evidence in place as work lands, never
as a separate report. Decisions are in `REGISTERS.md` (AD-nnn); capability findings and IDs (BK-, MS-, PB- ...) are
in `ASSESSMENT.md`. Every package traces to a demonstrated deficiency (D-nn) or an approved requirement (AD-nnn).

Status: `done` verified and committed; `in progress`; `next`; `waiting` (dependency); `blocked` (genuine blocker).
Effort is focused days for one developer, estimated 2026-12-15.

## 1. Known deficiencies (from the assessment)

| ID | Deficiency | Evidence | Package |
|---|---|---|---|
| D-01 | Production exports write the file and drop overset text with only a warning | R4, R6 | R1 |
| D-02 | Text inserted into an autoflowed story does not repaginate; only a primary text frame does | R6, R7 | R2 |
| D-03 | TOC and index stay in one frame and overflow | R3 | R2 |
| D-04 | Markdown and Word import brings Word-default fonts (Aptos) that are not installed | R2 | R3 |
| D-05 | `.dcbook` chapter paths are validated against the working directory and stored as given | R8 | R4 |
| D-06 | Linked-text update and re-placement replace local edits | S | A4 |
| D-07 | No check that references are current after content changes | S | R5 |
| D-08 | Upstream-reported Windows defects: copy and paste, context menus, Smart Text Reflow leaving undeletable pages (gaps 0 and 1) | D | R6 |
| D-09 | Book export has no overset check, and batch export is warn-only | S | R1 |

## 2. Work packages, dependency order

### Phase one: repair

| WP | Package | Depends on | Effort | Status | Acceptance |
|---|---|---|---|---|---|
| R1 | Export safeguards (D-01, D-09) | none | 1 | **done**: `onOverset: "refuse"` on PDF, PowerPoint, image, batch and book exports, with tests. Making refuse the default of export profiles moves to A6 | A refused export writes nothing and names the pages; the default still warns; book and batch exports honour the policy |
| R2 | Pagination reliability and TOC/index overflow (D-02, D-03) | R1 | 1.5 | **done** (book-level TOC/index across chapter files is A3/A5) | An autoflowed story can be repaginated by one command; TOC and index flow onto added pages; a 447-page stress document passes with no overset |
| R3 | Imported font and style mapping (D-04) | none | 0.5 | next | Placing Markdown or Word text into a themed document produces no missing-font preflight error |
| R4 | `.dcbook` portability (D-05) | none | 0.5 | **done** (UI test run pending, see evidence) | A book stores chapter paths relative to itself; moving the folder keeps it working; test added |
| R5 | Reference integrity (D-07) | R2 | 1 | waiting | Preflight reports stale TOC and index and unresolved cross-references with page or object; update commands fix them |
| R6 | Windows defects that affect publishing (D-08) | author tests W1 to W4 | open | waiting | Only the defects the author's Windows tests reproduce are repaired |

### Phase two: Cindrix functionality

| WP | Package | Depends on | Effort | Status | Acceptance |
|---|---|---|---|---|---|
| A1 | Theme folders: discover, validate, install, duplicate, create from document, save as theme | R3 | 2 | waiting | Acceptance A, E, F |
| A2 | Publication management: library, collections, metadata, manuscript chapter organisation, assets, export management, snapshots | A1 | 1.5 | waiting | Publications created, listed, opened and backed up from the CLI and the GUI |
| A3 | Automatic assembly: ordered chapters into a primary text frame with theme styles and parents, front and back matter, chapter openers, columns, tables, figures, callouts, TOC and index, continuous numbering | R2, R3, A1, A2 | 3 | waiting | Acceptance B, C |
| A4 | Manuscript revision: detect changed content, apply to the live story, keep frames, art and overrides, report conflicts before replacing hand-edited text, repaginate | A3 | 3 | waiting | Acceptance G; no silent loss |
| A5 | References: figure and table numbering, cross-reference integrity, footnote and endnote behaviour, running headers | R5, A3 | 1.5 | waiting | Acceptance C |
| A6 | Export profiles default to `onOverset: refuse`; preflight additions and configurable export profiles: commercial print, digital PDF, proofing, EPUB; printer specification data files; publication-wide validation | R1, R5 | 2 | waiting | Acceptance H once a specification is named (PD-007) |

### Phase three: interface and branding

| WP | Package | Depends on | Effort | Status | Acceptance |
|---|---|---|---|---|---|
| I1 | Book views: continuous facing-page scrolling (default), continuous single page, single page, thumbnail overview, chapter navigation, visible-page render priority | A2 | 3 | waiting | A 450-page publication scrolls and navigates smoothly (author's Windows test W4) |
| I2 | Panel system: collapsible sliding trays, resizable and dockable panels, persistent arrangements, existing floating panels kept | none (independent) | 2 | waiting | Arrangement survives restart |
| I3 | Publication menu consolidating library, theme, assembly, revision, preflight, export | A1 to A6 | 0.5 | waiting | Every Publication command reachable from the menu and by command id |
| I4 | Branding: product name, logo, icon, installer text, upstream attribution | PD-010 | 0.5 | waiting | No ArtCraft marks in builds; attribution preserved |

### Phase four: production readiness

| WP | Package | Depends on | Effort | Status | Acceptance |
|---|---|---|---|---|---|
| P1 | Windows CI, release build, portable installation, packaging | none | 1.5 | next (parallel) | A tagged build produces a portable Windows archive and installer on a runner; CLI tests run there |
| P2 | Offline operation: remove automatic update checks (AD-013), verify no network use | none | 0.5 | next | No update prompts or network calls in a normal session |
| P3 | Reproducible dependencies (PD-005) | none | 0.5 to 1 | waiting | A build from a clean checkout succeeds without GitHub access to the forks |
| P4 | Publication recovery and backups | A2 | 1 | waiting | Crash and snapshot restore demonstrated on a 500-page publication |
| P5 | Integrated acceptance A to J | all | 2 | waiting | `GOVERNANCE.md` section 6 table fully evidenced |

Remaining effort: about 29 focused days if every package goes to plan. The first usable end-to-end path
(R1 to R4, A1 to A3) is about 10 days and covers acceptance A, B and E.

## 3. Verification evidence

| WP | Evidence |
|---|---|
| R1 | 2026-12-15: three new integration tests (`crates/engine/tests/it/export_overset_policy.rs`) pass; the 148 integration tests and 168 engine library tests filtered on export, preflight, overset and warn pass. Real-document run (debug CLI, Linux): the 447-page stress document with 15,695 characters overset, `file.exportPdf {onOverset:"refuse"}` fails naming page 447 and the frame, and no file is written. `cargo clippy --locked -p designcraft-engine --all-targets -- -D warnings` clean. Book and batch refusal covered by `batch_and_book_exports_honour_the_policy`; 149 integration tests pass. Not run: `cargo xtask assets`, wasm and Windows builds |
| R2 (first pass, superseded by the correction below) | 2026-12-15: new command `text.repaginate` (grows and shrinks a flowed story); `toc.generate`, `toc.update`, `index.generate` and `index.update` continue onto pages added after the table and give pages back, refilling until page numbers settle. Tests in `crates/engine/tests/it/repaginate.rs` (3). Engine: 1750 lib and 152 integration tests pass, clippy `-D warnings` clean, `cargo xtask layers` OK. Real document (debug CLI, Linux): the 447-page stress manuscript with a 201-entry TOC went to 452 pages, no overset, PDF exported under `onOverset: refuse` with no warnings (before: 6,556 characters of the TOC dropped). Not run: GUI behaviour of the new pages on Windows, a 500-page index |
| R2 correction | 2026-12-15: `toc.generate` and `index.generate` no longer place a new frame over content. A page that holds anything gets a new page inserted in front of it (content shifts, result has `pageInserted`); a chosen `rect` over content is refused with the reason and nothing changes; an empty page is used as is. Reproduced first: generating a TOC on page 1 of the stress manuscript overprinted the first body page (the earlier 'no regression' check compared against a baseline PDF that already had that overlay). Tests: `a_table_of_contents_never_lands_over_the_manuscript` and `an_index_never_lands_over_the_manuscript_either` fail with the fix disabled and pass with it; `a_chosen_rect_over_content_is_refused...`; repeated generate and update leave pages, frames and TOC count unchanged. Engine: 1750 lib and 155 integration tests pass, clippy `-D warnings` clean, layers OK. Stress manuscript (447 pages, debug CLI, Linux): 453 pages; 201 entries, 6 dedicated TOC pages (33, 35, 35, 35, 35, 28 lines), TOC text equals `toc.entries` exactly; every heading is found once and on its listed page (0 mismatches); all 447 body pages are text-identical to a clean baseline export shifted by 6; no blank or adjacent duplicate pages; export under `onOverset: refuse` has no warnings; generate, update, update again keeps 453 pages and identical text; pages 1, 6, 7, 8 and 453 rendered and inspected. Not verified: GUI, Windows, PDF bookmarks and links (out of scope), table of contents on a facing-page or sectioned document, an index on the stress manuscript, setups where a page holds only parent-page items |
| R4 | 2026-12-15: `book.add` resolves a relative path against the book, validates there, and stores chapters under the book's folder relative with `/`; `book.list` also returns `file`; the Book panel opens `file`; chapter-to-book lookup resolves stored paths. New test `a_book_with_its_chapters_can_be_moved_to_another_folder` (moves the folder, book still lists and opens chapters). One existing expectation changed deliberately: an absolute chapter added from the book's folder is now stored as `inserted.designcraft` (`adding_a_chapter_keeps_the_existing_style_source`). Engine lib book tests 20/20, 152 integration tests, clippy clean for engine and ui-egui. Existing books with absolute paths still work and are not rewritten. Windows path separators untested |

## 4. Author's Windows tests (record results here; work continues meanwhile)

| ID | Test | Why |
|---|---|---|
| W1 | Copy and paste an object and a text selection between pages | Upstream gap 1 |
| W2 | Right-click context menus open on canvas, panels and text | Upstream gap 1 |
| W3 | Primary text frame: add text to force extra pages, then delete the text; check that pages go away and can be deleted | Upstream gap 0, issue #165 |
| W4 | Open a 450-page publication; scroll, jump between chapters, edit and save; note lag | Issues #2386, #3980 |
| W5 | Run the portable build with the network disabled; check there are no update prompts | AD-013, acceptance I |

## 5. Genuine blockers

None for packages R1 to R4 and A1 to A3. Waiting on the author: Windows test results (W1 to W5), logo and icon
files (PD-010), a named print specification (PD-007).
