# Cindrix Publisher: registers

One file, five registers. Each fact has one home; other documents link here. Dates are 2026-12-15 unless stated.

## 1. Author decision register

Approved decisions are not reopened without new substantive evidence.

### Approved

| ID | Decision | Source |
|---|---|---|
| AD-001 | DesignCraft is the approved application foundation and native publishing engine. Extend it; no competing engine or document model | Foundation directive s1, s3 |
| AD-002 | Standalone, offline-first, universal Windows desktop publisher for in-house production; first target is the Blackbox Protocol Core Player's Handbook (about 350 pages) without making Blackbox an application dependency | Foundation directive s2 |
| AD-003 | Themes are self-contained folders using JSON configuration and native DesignCraft template documents. Homebrewery is a benchmark only. No CSS interpreter without separate approval. Collections organise publications; themes decide appearance | Foundation directive s6 |
| AD-004 | Prefer extending the native `.dcbook` architecture over a Cindrix book format | Foundation directive s7 |
| AD-005 | The 15 architectural restrictions in `GOVERNANCE.md` section 3 | Foundation directive s4 |
| AD-006 | Foundational assessment accepted as the basis for development. **Application source modification is authorised.** No further foundational assessment, discovery or qualification cycle. Supersedes the source-change limit of the first directive | Implementation directive s1 |
| AD-007 | One native document per publication by default (resolves PD-002) | Implementation directive s2 |
| AD-008 | Existing multi-document `.dcbook` support is retained | s2 |
| AD-009 | Manuscript chapters are individually organised files. The manuscript is the authoritative written content; the native publication is the editable designed edition. No bidirectional synchronisation | s2, s4 |
| AD-010 | Theme folders: discovered under `Themes`, described by `theme.json` plus a native `template.designcraft`, with artwork, fonts and reusable objects. Creation, editing, installation, duplication and reuse are supported. A new compatible theme or genre needs no source change | s4 |
| AD-011 | Interface: keep the DesignCraft interface and tools. Add continuous facing-page scrolling as the default book view, continuous single-page scrolling, individual page view, thumbnail overview, seamless chapter navigation, visible-page render priority, collapsible sliding side trays, resizable and dockable panels, existing floating panels, persistent arrangements and a consolidated Publication menu | s5 |
| AD-012 | Branding: the product is Cindrix Publisher. Use the approved logo and program icon when supplied. Remove or replace upstream product branding where required, keeping licensing and attribution (resolves the name part of PD-001; assets pending) | s5 |
| AD-013 | Disable automatic online update checks (resolves PD-004) | s6 |
| AD-014 | Upstream is adopted selectively after review, with provenance and licence recorded. Evaluate upstream fixes before writing equivalents. No automatic merges (resolves PD-006) | s3, s6 |
| AD-015 | Printer-specific requirements are configurable profiles, never hardcoded. Production export must not silently omit manuscript content | s4 |
| AD-016 | Windows CI, release builds, portable installation, reproducible dependency management, recovery and backups are in scope (resolves PD-008 in favour of Windows CI). Windows GUI checks that need the author's computer are recorded as specific tests and independent work continues | s6, s9 |
| AD-017 | Anti-Hamster Protocol applies; every work package traces to a demonstrated deficiency or an approved product requirement | s8, s9 |
| AD-018 | Standard Mode completeness (permanent; [rule in AGENTS.md](../AGENTS.md#cindrix-publisher-standard-mode-completeness-ad-018); approved 2026-12-16): a routine publishing task that needs Expert Mode is a Standard Mode deficiency, recorded with a reproducible acceptance test and not accepted as a workaround. It authorizes no deferred feature | AD-018-ACCEPTANCE.md |
| AD-019 | Column snapping is an optional placement convenience. Artwork may be any size and position: multi-column, half-page and full-page are placement choices, and preflight reports overlaps instead of the program preventing them | author message 2026-12-16 17:25 |
| AD-020 | Manuscript revision never overwrites manual work silently: an edited chapter whose file also changed is reported as a conflict and left as it is; replacing it is an explicit, named, undoable step | author message 2026-12-16 17:25 |

### Pending (work proceeds on the stated recommendation)

| ID | Decision needed | Recommendation in force |
|---|---|---|
| PD-003 | Exact locations of the `Themes` folder and publication library root | A `Themes` folder beside the executable (portable) plus a per-library `Themes` folder; library root configurable; all stored paths relative |
| PD-005 | How to make dependencies reproducible: the build needs GitHub access to `storytold/*` forks | Keep a verified `cargo vendor` archive outside the source tree or mirror the pinned revisions into Stormchyld2 forks; method decided in WP-P3 |
| PD-007 | The first commercial print specification. Implementation does not wait: profiles are data. Acceptance H does | Name the printer and product for the Blackbox handbook when available |
| PD-009 | Licence for Cindrix additions | MIT OR Apache-2.0, matching upstream, unless told otherwise |
| PD-010 | The logo and program icon files | Awaited from the author; branding work uses a neutral placeholder until supplied |

## 2. Master project register

The work packages, their status, dependencies, acceptance criteria, effort and verification evidence are kept in
one place: [`ROADMAP.md`](ROADMAP.md). This register does not repeat them.

## 3. Upstream baseline and integration register

| Item | Value |
|---|---|
| Upstream | `https://github.com/storytold/designcraft` |
| Imported baseline | `83795c59636076e88ea70eba75d8df3ded2487be` (upstream `main` on 2026-12-15; Cindrix `main` identical) |
| Version at baseline | 0.22.0 |
| Initial Cindrix governance changes | Added `cindrix/` (four documents). `CLAUDE.md` gains one line, `@cindrix/GOVERNANCE.md`, so agents load these rules. The managed upstream standards in `AGENTS.md` remain unchanged; the author-approved AD-018 rule was appended outside that block on 2026-12-16 |
| Upstream remote in the working clone | Not configured (PD-006) |
| Unmerged upstream proposals tracked | PR #4248 book TOC and reordering; #4005 TOC and index flowing onto more pages; #3739 book PDF options; #4010 book right-side pagination; #4013 PDF TOC links. All open at 2026-12-15, none adopted. #4005 was not taken: the Cindrix change (R2) reuses the engine's own `autoflow` and Smart Text Reflow trim, is about 150 lines and was written without reading the PR's code, so there is nothing to attribute; revisit if upstream merges #4005 and the two overlap |
| Integration policy | No automatic merge. Adopt an upstream change only after it merges upstream, its benefit is shown against a registered finding, it is compatible with Cindrix changes and our tests pass |

Upstream files touched by Cindrix work will be listed here at the time of the change, with the reason.

## 4. Code reuse and provenance register

| Source | Use | What was taken | Status |
|---|---|---|---|
| storytold/designcraft @ 83795c5 | Application foundation | Entire repository and reachable history | Imported by the author. MIT OR Apache-2.0 |
| storytold/craft-libs, egui, winit, indd-utils, winprint.rs, craft-ai-integrations (pinned) | Build dependencies | Fetched by Cargo from the locked revisions | Not vendored (PD-005) |
| Stormchyld2/Blackbox-Publisher | Read-only reference | Design ideas only: declarative book folder with an ordered manifest, path confinement, no executable content, derived outputs kept apart from sources (`docs/BOOK-PACKAGE-SPECIFICATION.md`, draft v0). **No code, no CSS, no Vivliostyle or Tauri pipeline.** Its README states no build or PDF export was ever verified. Branches `docs/publisher-foundation`, `feature/publisher-workspace`, `prototype/vivliostyle` were listed but not inspected, since the architecture they extend is excluded | Reviewed 2026-12-15 |
| Stormchyld2/ttrpg-foundations | Governance reference | Anti-Hamster Protocol and the register discipline, adapted for software. No tabletop rules imported | Reviewed 2026-12-15 |
| Homebrewery (naturalcrit) | Visual benchmark | Nothing. Not read, not a dependency | n/a |
| Stormchyld2/Blackbox-Protocol-Tabletop | Future test manuscripts | Nothing. No application files go into it | Untouched |

New code or assets added later must be listed here with origin and licence in the same change (upstream rules 23 and 24).

## 5. Licensing and attribution register

| Item | Terms | Obligation |
|---|---|---|
| DesignCraft code | MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`), copyright 2026 ArtCraft Team and DesignCraft contributors | Keep both licence files, `NOTICE` and per-file headers. Cindrix additions are licensed the same way unless the author decides otherwise (decision needed before first release) |
| `NOTICE`, `ASSETS.md` | Third-party list with author, source and licence per file | Keep current; `cargo xtask assets` checks it |
| ArtCraft Marks (`docs/brand/`) | Trademarks, **not** open source. Permitted only inside DesignCraft and its official builds | Remove or replace in any modified distribution; do not call the product ArtCraft; plain-text credit "based on DesignCraft by the ArtCraft team" is allowed (PD-001) |
| App icon (`assets/app-icon/`) | Original artwork by the project owner, MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) | Reusable; replace anyway if branding changes |
| Fonts in `assets/fonts/` | SIL Open Font Licence 1.1 (Source Sans 3, Source Serif 4, Inter, JetBrains Mono) | Ship the OFL texts already included. Fonts for Cindrix themes need provenance and a licence check, and upstream says font files belong in storytold/craft-fonts (rule 25) rather than here: a Cindrix theme font policy is needed |
| Hyphenation data | English list public domain (Moby); patterns CC0-1.0; Estonian patterns taken under MIT | In `NOTICE` |
| Dependencies | About 861 locked packages | **No whole-tree licence audit was run.** Upstream requires a dependency's licence to be on its approved list (rule 26). The repository has no `deny.toml`; the only automated check found is the PDF-backend one (`xtask/src/pdf_deps.rs`, `licenses/pdf-backend`). Open verification item for WP2 |
| Commercial fonts and artwork in publications | Not part of the application | Preflight font embedding restrictions (TH-09) protect them |

No licence, attribution or `NOTICE` text was changed in this assignment.

## 6. Windows GUI remediation register (directive 2026-12-16 23:11 ET)

Evidence labels as in GOVERNANCE section 5. **R-L** = run here in the Linux headless GUI harness (real pointer clicks, typed text) on a debug
build. Nothing below is Windows GUI acceptance: no Windows run, native file dialog or OS drag-and-drop was exercised.

| ID | Finding | Resolution | Evidence | Status |
|---|---|---|---|---|
| DB-001 | New Book only reset Assembly | New Book dialog (title, theme) and command `assembly.newBook`; Create opens Assembly with the title and theme | R-L: click, typed title, Create | Fixed. Open: a book has no file until assembled and saved, and reopening does not rebuild the Book Structure from the file (Q) |
| DB-002 | New Collection | Existing: name, persisted in `Library.json`. Added Collection submenu on each card | S for persistence and the menu; not click-tested | Partly verified |
| DB-003 | Open Book rejected a Word file as an invalid document | Open Book has its own filter (publications, manuscripts, all). A manuscript opened in Standard Mode is imported into Assembly with a message | R-L: `.docx` through Open Book gave 21 recognised segments | Fixed |
| DB-004 | Open Library | The card opens the library page alone, with a way back to the start cards | R-L 2026-12-20: card click shows the Publication Library page with the saved book; a click on its card opened it in Design | Fixed (Linux harness) |
| DB-006 | A book opened from the Dashboard (Open Book, a library card, a drop, the operating system) stayed on the Dashboard on Windows, which reads files on a worker thread, so the document did not yet exist when the workspace was chosen. A `.dcbook` opened into the Expert-only Book panel and showed nothing | `open_named_file` now moves Standard Mode from the Dashboard to Design when any open completes, including the background completion; a `.dcbook` says in the status line that its chapter list is in Expert Mode's Book panel | R: unit test `a_publication_opened_in_the_background_leaves_the_dashboard_when_it_arrives` (poll path); R-L library-card open | Fixed (not run on Windows). A multi-file `.dcbook` has no Standard Mode view: recorded below as AS-010 |
| DB-005 | Library fields | Existing: title, cover, collection, status, pages, modified, reopen | S; restart persistence not run | Not verified |
| AS-001 | Import | Import Manuscript (multi-select), Import Folder, drop handler; `.docx`, `.md`, `.markdown`, `.txt`, `.rtf` | R-L through `assembly.importPaths` (what dialog and drop call) | Native dialog and OS drop not exercised |
| AS-002 | Remove entries | Remove sends the entry to Left out with Restore; files untouched | R-L: trash click | Fixed |
| AS-003 | Reorder | Up/Down, drag, context menu; assembled order equals displayed order | R-L: Up click; PDF order of a swapped pair checked; engine test | Fixed. Drag not click-tested |
| AS-004 | Chapter recognition | `publication.scan`: front matter, Chapter N, appendices and back matter; per-file complete or one chapter; reviewable. 2026-12-20: a manuscript with no heading styles (plain text, or Word text typed as "CHAPTER ONE" in Normal) was read as one chapter; `designcraft_textimport::headings` now gives plainly titled paragraphs (Chapter/Part/Book N, Prologue, Epilogue, Preface, Introduction, Appendix X ...) the Heading 1 style in the scan and in Assemble Book (`file.place detectHeadings`). Never applied when the file has heading styles; body sentences that merely begin with such a word are not promoted | R: both master files give 1 front, 16 chapters, 4 back, 30 tables. R 2026-12-20: tests `a_plain_text_manuscript_without_heading_styles_still_splits_into_chapters_and_follows_their_order` (fails without the change: 1 segment instead of 6) and `a_manuscript_that_uses_heading_styles_is_not_second_guessed`; 3 unit tests. R-L: `novel.txt` imports as 2 front, 3 chapters, 1 back | Fixed. Titles typed in other forms (a bare number, "1. The Gate", an all-caps title with no keyword) are not recognised: the author reads the file as one chapter or fixes the heading style |
| AS-005 | Preview | Manuscript preview before assembly, composed pages after | R-L screenshots | Fixed |
| AS-006 | Preview button | Switches to the selected chapter | S; not click-tested | Fixed (unverified click) |
| AS-007 | Validate | Real checks; errors, warnings and not-checked kept apart; cross-references and margins listed as not checked | R-L: Validate click | Fixed |
| AS-008 | 12-step workflow | Steps 1 to 9 shown in the GUI for `.md` and `.docx` (133 pages, 110 and 75 in other themes). Design and Publishing open on the assembled book | R-L screenshots | Not complete: PDF export by clicking Publish, save and reopen were not run in the GUI |
| TR-1 | Collapsible trays | Assembly (3) and Publishing (2) use the tray component with a collapse chevron and a reopen rail | R-L: tray header click | Design's existing trays not click-tested |
| MD-1 | No way back to Standard | Expert Mode title bar has a Standard Mode button | R-L 2026-12-20: Expert Mode screenshot shows the button; one click returns to Standard Mode on the same book with its Book Structure and pages | Fixed (Linux harness) |
| BR-1 | DesignCraft and ArtCraft promo | Welcome text, community box, About promo, Discord and Help links, Quit text removed. Upstream licence text kept. 2026-12-20: the Quit menu item, the Expert Mode description and the file-dialog filter names no longer say DesignCraft (data folder names and the `.designcraft` extension are unchanged on purpose, so existing settings and files keep working) | R-L for the window title and the Dashboard | Partly done: window and app icons, installer and portable branding still the old mark (PD-010) |
| TH-1 | Only two themes | Six starter theme folders in `themes/`, installed once into the user's themes folder; Refresh, Add theme folder and Themes folder in Assembly | R: engine test; R-L: a folder added without a rebuild is listed | Fixed. Colour is not themeable (character fills must name a document swatch) |
| GL-1 | Symbols printed as empty boxes | Assemble turns on fallback-font drawing | R: PDF re-render with no warning | Fixed. A font with the glyph must exist on the machine |
| AS-010 | Chapters of one manuscript file cannot be interleaved with chapters of another file: Assemble refuses with a message, because the book is flowed one file at a time and `order` is per file | Not changed | S: `Structure::plan` | Open. Needs `publication.assemble` to take parts (file plus chapter list) so one file can appear more than once |
| DS-1 | Design checks (image drag, Free Transform, fades, wrap, tables, thumbnails) | Not re-verified this round | not run | Open |

Dependency: `zip` is now a normal dependency of `designcraft-textimport` (already a workspace dependency, licence listed). Upstream files touched
so far: `crates/engine/src/cmd.rs`, `publication.rs`, `crates/ui-egui` Standard Mode and menu files, `chrome/start_screen.rs`, `about.rs`,
`chrome/app_bar.rs`, `menus/tables.rs`, `menus/tree.rs`; 2026-12-20: `app/files.rs`, `app/file_dialogs.rs`, `app/opening.rs` (test), `menus/ui_commands.rs`, `engine/src/cmd/outline.rs`, `place_text.rs`, `file/registry.rs`, and the new `crates/textimport/src/headings.rs`. Decision: the Help menu and start screen no longer link to the ArtCraft community
(per the directive); the `help.discord` and related commands stay registered. Starter-theme backgrounds are generated for this project (original).
