# Cindrix Publisher: consolidated source-level assessment

Date 2026-12-15. One focused assessment against the Foundation Establishment directive. Do not repeat it; update
rows in place when work changes a disposition. Evidence labels are defined in `GOVERNANCE.md` section 5:
**R** runtime-verified in this assessment, **S** source-confirmed, **D** documentation-only, **U** unmerged upstream
proposal, **I** inferred, **Q** unresolved question.

## 1. Baseline

| Item | Result |
|---|---|
| Repository / branch | `Stormchyld2/Cindrix-Publisher`, `main` |
| Upstream | `https://github.com/storytold/designcraft`, `main` |
| Baseline commit | `83795c59636076e88ea70eba75d8df3ded2487be` |
| Cindrix `main` at start | `83795c59...`, identical to the baseline (`git ls-remote`, clone at HEAD) |
| Upstream `main` today | `83795c59...`, so no newer upstream commits exist |
| Source changes | None. The baseline tree is unmodified; only `cindrix/` and one line in `CLAUDE.md` are added |
| Workspace | 16 library crates, 3 apps, `xtask`; version 0.22.0, edition 2024, MSRV 1.95 |
| Toolchain here | rustc 1.97.0, Linux x86_64. No Windows target, no MinGW |
| Dependencies | 861 locked packages. All git dependencies are `storytold/*` forks pinned by revision: craft-libs `586aec6` (88 packages), egui fork `6efc317` (14), winit fork `3fd7ae6`, indd-utils `7f3060e`, winprint.rs (two revisions), craft-ai-integrations `d94a359` |
| Fetch | `cargo fetch --locked` succeeded through the sandbox proxy |

## 2. Build and test results

| Check | Result | Notes |
|---|---|---|
| `cargo build --locked -p designcraft-cli` (debug, Linux) | **Pass**, 12 min 14 s, 375 crates compiled | Warnings not reviewed. This is the only build verified |
| `cargo test --locked -p designcraft-textimport` | **Pass**, 65 + 1 tests | Markdown, DOCX, RTF, Excel importers |
| `cargo test --locked -p designcraft-engine --lib -- book toc xref index load_styles place_text footnote` | **Pass**, 133 passed, 0 failed (1,619 other engine tests filtered out) | Filtered to the areas this assessment relies on |
| `cargo xtask layers` | **Pass**: 21 crates, no layering violations | |
| Desktop GUI build (`designcraft`, eframe/wgpu) | **Not run** | Needs a display stack and a long build; unaffected assessment continued |
| Windows build, MSI packaging, clean-machine install | **Not verifiable here** | `packaging/windows/` has WiX and PowerShell scripts (S). Needs a Windows runner (see PD-008) |
| WASM, clippy, full test suite | Not run | Out of scope for the baseline assessment; the CI workflow covers them upstream (D) |

Debug-build timings below are upper bounds. A release build was not made; release is typically many times faster.

## 3. Runtime evidence (reproducible)

Scripts and the synthetic manuscript were generated in `/home/claude/work/stress` (not committed: scratch, per
AGENTS.md rule 35). The recipe is in section 8 so any session can reproduce it.

| ID | Test | Result |
|---|---|---|
| R1 | 115k-word, 40-chapter Markdown manuscript (headings, tables, bullet lists) placed with `file.place {autoflow:true}` into a 6x9 in facing-pages document | 447 pages added, no overset, 64 s (debug). Styles imported: Heading 1, Heading 2, List Paragraph, Normal, one table style |
| R2 | Save (`.designcraft`), reopen, `preflight.run` | File 244 KB. Open plus preflight 31 s. Reports missing fonts **Aptos** and **Aptos Display** (Markdown import brings Word's default fonts) and one empty text frame |
| R3 | `toc.generate` on Heading 1 and 2 | 201 entries, 14 s. **Overset**: the contents story needs about 6,556 more characters than its one frame holds |
| R4 | `file.exportPdf` | 447 pages, 2.9 MB, 32 s. Export warns that the overset TOC characters "are not in the export"; the file is still written |
| R5 | Parent page applied, then autoflow adds pages (34-page test) | All 34 pages, including the added ones, inherit the parent. A running head placed on the parent renders on its page side (17 left pages) |
| R6 | Insert 8 paragraphs at the start of the autoflowed 447-page story, then preflight and export | **No repagination.** 15,695 characters go overset on the last page; preflight reports an error; PDF export drops them with a warning |
| R7 | Same edit with the story in a **Primary Text Frame** (Smart Text Reflow), 34-page test, then undo the insert | Page count 34, then 43 after the insert, then 34 after removal. Pages are added and removed automatically |
| R8 | `.dcbook`: `book.new`, `book.add` x2, `book.list`, `book.paginate`, `book.exportPdf` | Works. Second chapter numbered from page 35, chapters 1 and 2, 68-page merged PDF. `book.add` checks the path against the working directory but chapters resolve against the book file, so a relative chapter path fails unless the working directory is the book folder; absolute paths work but make the book non-portable (finding BK-04) |
| R9 | `designcraft-cli commands` | 589 commands exposed; none handles themes, templates, publication manifests, importing parents from another document, or book-wide TOC/index/cross-references |

## 4. Capability matrix

Disposition: RETAIN, EXTEND, REPAIR, CREATE, EXCLUDE. Priority: **P0** blocks an acceptance workflow, **P1**
needed for production use, **P2** later. "Verify" is how the row is closed. Crates are under `crates/`.

### 4.1 Engine and layout (all RETAIN unless stated)

| ID | Requirement | Disp | Existing implementation | Ev | Limits and required work | Pri / Verify |
|---|---|---|---|---|---|---|
| EN-01 | Native document model, spreads, parents, styles (5 kinds), swatches, layers, text variables | RETAIN | `doc`; `format` stores zip with `document.json` | S, R1-R5 | None needed | Closed |
| EN-02 | Page size, margins (inside/outside), columns, gutter, bleed, slug, facing pages | RETAIN | `file.new` parameters; `layout.*` | S, R1 | Bleed and slug not exercised here | P1 / print-spec test (H) |
| EN-03 | Mixed-column layouts, span across columns | RETAIN | `doc/src/attrs.rs` span attrs; `compose` notes/columns | S | Not runtime-checked; verify in acceptance C | P1 / C |
| EN-04 | Master pages, left/right alternation, items on parents, overrides | RETAIN | `layout.parents.*`, `layout.pages.applyParent`, `layout.overrideParentItems` | S, R5 | No command imports parents from another document (see TH-02) | Closed for use |
| EN-05 | Headers, footers, page numbers, running headers, chapter numbers | RETAIN | `doc/src/vars.rs` `RunningHeader`, `ChapterNumber`; page-number special character | S | Not runtime-checked | P1 / C |
| EN-06 | Drop caps, text wrap, anchored objects, layering, opacity, blend modes | RETAIN | `compose`, `doc/item/*` | S | Not runtime-checked | P1 / C |
| EN-07 | Tables, header and footer rows, repeated headers, controlled splitting | RETAIN | `compose/src/table.rs`, `doc/table/cell.rs` `repeat_header`; border tests | S | Multipage rendering with repeated headers not runtime-checked | P1 / C |
| EN-08 | Footnotes and endnotes | RETAIN | `engine/cmd/notes.rs`, `endnotes.rs` | S | Per document; chapter restart behaviour Q | P2 |
| EN-09 | Colour management, CMYK, spot, PDF/X-4 output intent | RETAIN | `color/cms`, `pdf` (PDF/X-4, PDF/X-1a, PDF/A-2b, `validate-pdf`) | S, D | Printer-specific validation absent (PB-02) | P1 / H |
| EN-10 | Command architecture, CLI scripts, MCP | RETAIN | `engine/cmd/*`, `designcraft-cli script/run/describe/commands/mcp` | R9 | MCP refuses to start without read and write roots (upstream rule 18) | Closed |
| EN-11 | Recovery, atomic writes, crash safety | RETAIN | `engine/recovery`, `atomic.rs`, `guard.rs` | S, D | Not fault-injected here | P1 / D stress |
| EN-12 | Smart Text Reflow (primary text frame adds and removes pages) | RETAIN (repair if Windows GUI fails) | `object.primaryTextFrame` | R7 | Upstream gap 0 reports pages the user "can't delete" in the GUI (#165, D). Headless add and remove work. GUI behaviour Q | P0 / GUI check on Windows |
| EN-13 | Copy and paste, context menus on Windows | REPAIR (conditional) | `ui-egui` | D | Upstream gap 1 lists failures on Windows and Linux (#351, #348, #312 ...). Unconfirmed for the current build | P1 / Windows GUI test |

### 4.2 Native book management

| ID | Requirement | Disp | Existing implementation | Ev | Limits and required work | Pri / Verify |
|---|---|---|---|---|---|---|
| BK-01 | Create, open, save a book project | RETAIN | `engine/cmd/book.rs`: `book.new/open/close`; `.dcbook` JSON {documents, styleSource} | S, R8 | Book panel UI not run | Closed |
| BK-02 | Chapter documents, add, remove, order | EXTEND | `book.add/remove` (insert `at`); no move command | S, R8 | No reorder command. Upstream PR #4248 adds chapter reordering (U) | P1 |
| BK-03 | Continuous page and chapter numbering | RETAIN | `book.paginate`, `layout.chapterNumbering` | S, R8 | Writes into each chapter file; refuses chapters outside the book folder unless `allowOutside` | Closed |
| BK-04 | Portable book files | REPAIR | `Book.documents` stores paths as given | R8 | Relative chapters resolve against the book but `book.add` validates against the working directory; absolute paths break portability. Fix: store paths relative to the `.dcbook` and validate against it | P1 / test |
| BK-05 | Book-wide style synchronisation | EXTEND | `book.syncStyles`: paragraph and character styles and swatches of the style source go into every chapter, by name | S | Parents (master pages), object, table and cell styles are not synchronised. Only needed if chapter documents are used (PD-002) | P1 |
| BK-06 | Shared master pages and assets across chapters | CREATE (conditional) | None | S | Only if chapters are separate documents. Single-document default avoids it | P2 |
| BK-07 | Combined export | EXTEND | `book.exportPdf` merges chapter PDFs (cap 4,096 chapters, each chapter's PDF held in memory) | S, R8 | PDF only. Options not shared with `file.exportPdf` (upstream PR #3739, U). No book EPUB or page images | P2 |
| BK-08 | Book-wide TOC | CREATE, or adopt upstream | TOC is per document: `Document::tocs`, `toc.generate` | S, D | Upstream PR #4248 (U): 36 files, 3,890 insertions, new `book/toc.rs`, three review rounds. Not merged | P1 if chapters are used |
| BK-09 | Book-wide index | CREATE (conditional) | `index.rs` per document | S | Gap list says missing (D) | P1 if chapters are used |
| BK-10 | Cross-document references | CREATE (conditional) | `CrossRef.target` is a `u64` inside one document | S | No cross-document target | P1 if chapters are used |
| BK-11 | Front and back matter | RETAIN | `layout.section`: roman and other numbering styles, prefixes | S | No typed matter roles; Cindrix manifest supplies roles | P1 |
| BK-12 | Chapter-level versus book-level editing | RETAIN | Chapters open as ordinary documents; the Book panel lists them | S | GUI performance on large books has open reports (#2386 "laggy in a 400 page book", #3980 the panel parses every chapter every frame) (D) | P1 / Windows GUI |

### 4.3 Themes and publication library

| ID | Requirement | Disp | Existing implementation | Ev | Limits and required work | Pri / Verify |
|---|---|---|---|---|---|---|
| TH-01 | Theme folder discovery, validation, selection | CREATE | None. "Theme" in the source means UI themes (`theme::Tokens`) and colour themes (`color.extractTheme`) | R9, S | New `theme` module: scan Themes directories, validate `theme.json`, list, select. No relation to UI themes | P0 / E |
| TH-02 | Reusable design: styles, masters, swatches, fonts | EXTEND | A `.designcraft` file already carries parents, all five style kinds, swatches, layers, variables and settings. Fonts in a `Document Fonts` folder beside it load with the document (D, S). `style.load` imports paragraph and character styles and the swatches and lists they name | S, D | No command imports parents, object, table or cell styles from another document. Not needed for "new publication from theme" (copy the template). Needed only to restyle an existing publication | P0 for create-from-theme; P1 for restyle |
| TH-03 | New publication from theme | CREATE | Composable from `file.open`, `file.saveAs`, `file.place` with `styleMap` | S | `publication.create {theme}`: copy `template.designcraft`, clear placeholder content, set metadata | P0 / A, E |
| TH-04 | Save a design as a theme | CREATE | None | S | `theme.saveFromDocument`: strip manuscript story content, keep parents, styles, swatches, variables, copy used fonts and artwork, write `theme.json` and preview | P0 / F |
| TH-05 | Reusable callouts and content blocks | EXTEND | Object Library `.dclib`: `library.*` snippets with items, stories, styles, swatches, images | S | Place by name from the theme's own library; link a theme to its `.dclib` | P1 / C |
| TH-06 | Style mapping of manuscript structure | EXTEND | `file.place {styleMap, styleConflicts}` (`place_text.rs`) | S, R1 | Theme supplies the default map in `theme.json` | P0 |
| TH-07 | Page decoration: backgrounds, borders, frames, full-page art, overrides | RETAIN | Items on parents; `layout.overrideParentItems`; `object.*` | S | Not runtime-checked | P1 / C |
| TH-08 | Visual theme editing | RETAIN + CREATE | The visual editor edits the template document | S | Needs the TH-04 save command and a menu entry | P1 / F |
| TH-09 | Font embedding restrictions | EXTEND | `fonts/src/fontdb/face.rs` reads OS/2 `fsType` (restricted, bitmap-only) | S | Preflight does not report it (no match in `preflight.rs`) | P1 |
| LB-01 | Publication library, collections, metadata | CREATE | None. The engine's "Library" is an object library (`.dclib`); do not reuse the name | S | Ordinary folders plus `publication.json` and a `collection.json` or folder convention; no database | P0 |
| LB-02 | Backups and recovery | EXTEND | Atomic saves, autosave recovery (S); `file.package` collects fonts and links | S | Add a snapshot-copy command for a publication folder | P1 |
| LB-03 | Portable storage | EXTEND | Package; relative document-font folders | S | Library root configurable, all paths relative | P1 / I |

### 4.4 Manuscript import and assembly

| ID | Requirement | Disp | Existing implementation | Ev | Limits and required work | Pri / Verify |
|---|---|---|---|---|---|---|
| MS-01 | Markdown, DOCX, RTF, plain text, Excel placement | RETAIN | `textimport` (craft-markdown, craft-docx, craft-rtf, craft-xlsx), `file.place` | S, R1, textimport tests | Markdown links dropped with a warning; table size limits with a warning (S) | Closed |
| MS-02 | Heading recognition, structural mapping | RETAIN | Headings become `Heading 1/2`, lists `List Paragraph`, quotes `Quote` | R1 | Fixed names; mapped through `styleMap` | Closed |
| MS-03 | Tables become native editable tables | RETAIN | Markdown and Word tables | S, R1 | Multipage behaviour not runtime-checked | P1 / C |
| MS-04 | Imported fonts | REPAIR | Markdown import yields Word-default fonts (Aptos) | R2 | Preflight error on every Markdown placement. Fix in assembly: styleMap onto theme styles that carry real fonts, and clear imported character fonts | P0 |
| MS-05 | Images and captions in manuscripts | Q | Markdown importer has no image handling (no `image` match in `markdown.rs`) | S | DOCX images unverified. Needs a manifest-level convention (figure entry with image path and caption) or Markdown image support | P1 |
| MS-06 | Manuscript folder, chapter order, front and back matter | CREATE | None | S | Publication manifest in the book-package style of Blackbox-Publisher's draft (design reused, no code) | P0 |
| MS-07 | Automatic pages, master application, column flow | RETAIN | Autoflow and primary-frame reflow | R1, R5, R7 | Assemble into a **primary text frame** so edits repaginate (R6 vs R7) | P0 |
| MS-08 | Chapter opening layouts | EXTEND | Paragraph start-on-page options (`StartParagraph`, S); parents; `layout.pages.applyParent` | S | No rule that applies a different parent where a style starts. Assembly step: find Heading 1 pages from `toc.entries`, apply the opener parent. Iterate because applying parents can change pagination | P0 / C |
| MS-09 | Revision and regeneration without losing manual work | CREATE | `story.updateLink` "its own edits are replaced"; `file.place` into a story replaces it | S | The principal design risk (section 7, U-01). Needs a paragraph-keyed update that keeps frames, anchored art and overrides | P0 / G |
| MS-10 | Reference generation, TOC, index, stale detection | EXTEND | `toc.generate/update`, `index.generate/update`, `xref.*` | S, R3 | TOC and index do not flow past one frame (R3). Upstream PR #4005 proposes flowing them (U). No stale-TOC check | P0 |

### 4.5 Publishing, preflight, automation

| ID | Requirement | Disp | Existing implementation | Ev | Limits and required work | Pri / Verify |
|---|---|---|---|---|---|---|
| PB-01 | Digital PDF, PDF/X-4, EPUB 3, PNG, JPEG, HTML, PPTX, IDML, XML | RETAIN | `file.export*` | S, R4 (PDF only) | Only plain PDF export was run. X-4, EPUB maturity not judged | P1 / H |
| PB-02 | Commercial print validation against a printer specification | CREATE | `designcraft-cli validate-pdf` checks standards conformance, not a printer's spec; export presets exist (`file.saveExportPreset`) | S | Needs a named printer spec (PD-007). Implement as data: a spec file of limits (trim, bleed, ink limit, image ppi, fonts embedded) checked by preflight | P1 / H |
| PB-03 | Preflight: missing fonts, links, overset, low resolution, RGB in print, empty frames | RETAIN | `preflight.rs` | R2, R6 | Reports page and item (R6) | Closed |
| PB-04 | Preflight additions: missing manuscript content, unresolved references, stale TOC/index, page numbering, font embedding, bleed and margins, export failures | EXTEND | `preflight.run` extension point | S | Add checks for the cases not covered. Surface export warnings as preflight errors | P1 |
| PB-05 | Export must not silently drop content | REPAIR | PDF export writes the file and warns (R4, R6) | R | Cindrix export wrapper: refuse, or require confirmation, when overset exists. Upstream behaviour kept | P0 |
| PB-06 | Automation of theme, import, assemble, preflight, export | EXTEND | Command architecture, `script`, MCP | R9 | New Cindrix commands register in the same registry, so CLI and MCP get them without a new framework | P0 |

### 4.6 Branding, distribution, offline

| ID | Requirement | Disp | Existing implementation | Ev | Limits and required work | Pri / Verify |
|---|---|---|---|---|---|---|
| BR-01 | Replace upstream application branding | REPAIR | ArtCraft logos in `docs/brand/`; app name "DesignCraft" in UI and packaging | S | ArtCraft Marks must be removed or replaced in a modified distribution (licence, `docs/brand/LICENSE-brand.txt`). The **app icon** is separately licensed MIT/Apache and may be reused (PD-001) | P1 |
| BR-02 | Online update checker | Q / REPAIR | `craft-update` linked into `apps/designcraft` and `ui-egui` (`updates_ui.rs`) | S | Network behaviour and default not verified. Offline-first requires it off or removed (PD-004) | P0 / I |
| DS-01 | Windows build and MSI | RETAIN (unverified) | `packaging/windows/*.wxs`, `package.ps1`, `sign.ps1` | S, D | Upstream signing, release and nightly workflows reference upstream services; Cindrix needs its own. Not runnable here | P0 / J |
| DS-02 | Reproducible build offline | EXTEND | Locked Cargo.lock | S | Build depends on GitHub availability of storytold forks (PD-005) | P1 |
| EX-01 | Out of scope upstream features | EXCLUDE | CJK/Arabic typography depth, IDML/INDD import, PPTX export, data merge, QR, web build, `designcraft-server` | S | Keep, do not extend, do not remove (restriction 13). Not in production scope | n/a |

## 5. Native book architecture findings

1. A real native book exists: a `.dcbook` JSON file listing chapter documents and a style source, with continuous
   pagination, chapter numbering, style synchronisation and a merged PDF (R8). It is about 820 lines of engine
   code. Upstream's own docs call it "shallow" (D); the source and run agree.
2. Book-wide TOC, index, cross-document references, shared master pages, chapter reordering and book export options
   do not exist at this baseline. TOC, index and cross-references live inside one document (S: `Document::tocs`,
   `CrossRef.target: u64`).
3. Upstream PR #4248 builds a book-wide TOC and chapter reordering and is under active review (U). PR #3739
   (book PDF options) and #4010 (right-side pagination) also open. None is merged, so none is adopted.
4. **Recommendation (PD-002):** make **one document per publication** the default assembly target. Everything in the
   approved workflow (TOC, index, cross-references, footnotes, running headers, page numbering, Smart Text Reflow,
   parents) already works inside a single document. R1 to R7 show a 447-page single document places in 64 s, saves
   to 244 KB, reopens in about 30 s and exports in 32 s on a debug build. Keep `.dcbook` unmodified for authors who
   split chapters, repair its path portability (BK-04), and revisit book-wide features only if a single document
   fails acceptance D on Windows (GUI responsiveness at 450 to 500 pages is Q).
5. Chapter-based books remain the right model for separately-owned volumes in a collection; a collection is a
   library concept, not a book.

## 6. Theme implementation recommendation

Use what exists. Do not add a serialisation format, a CSS interpreter or a styling language.

A theme is a folder:

```
Themes/<theme-id>/
  theme.json            id, name, version, description, author, licence notes,
                        pageSizes (names and points), styleMap (manuscript style -> theme style),
                        requiredFonts, library (relative .dclib), previews
  template.designcraft  native template document: parents (masters), five style kinds, swatches,
                        layers, text variables, page settings, placeholder pages
  Document Fonts/       font files the template uses (loaded by the existing mechanism)
  artwork/              linked images the template needs
  library.dclib         optional callouts and content blocks
  preview.png
```

Behaviour, all through registered commands (so GUI, CLI and MCP share it):

- `theme.list` scans the application's `Themes` directory and the library's own `Themes` folder; `theme.validate`
  checks `theme.json`, opens the template read-only, confirms the styles named in `styleMap` exist, fonts are present
  and artwork resolves, and reports problems with the affected object. Installing a theme is copying a folder.
- `publication.create {theme, ...}` copies the template into the publication folder; the theme folder stays
  untouched and the publication records `themeId` and `themeVersion` in its manifest.
- `theme.saveFromDocument` writes a theme folder from the open document (acceptance F).
- Applying a theme to an existing publication needs style, parent and swatch import beyond `style.load`
  (TH-02). Defer until acceptance workflows A to G need it.

Collections organise publications; themes decide appearance. They share no code path.

## 7. Required Cindrix modules, and risks

New code stays in new files. Proposed layout: a new crate `crates/publisher` (pure logic: manifest parsing, theme
discovery and validation, assembly planning, path safety), plus `crates/engine/src/cmd/cindrix/` for command
registration, plus UI additions later. Touch upstream files only to register the module and the layer entry.

| Module | Purpose | Reuses |
|---|---|---|
| `theme` | List, validate, create-from, save-as | `.designcraft` format, `style.load`, document fonts, Object Library |
| `publication` | Library root, collections, publication manifest (`publication.json`: id, title, themeId, ordered sections with roles, assets), create, open, snapshot | Plain files; design from Blackbox-Publisher's draft book package spec (path confinement, no executable content) |
| `assemble` | Manifest to document: place each section into the primary text frame with `styleMap`, apply front/back matter sections, chapter-opener parents, generate TOC and index until pagination is stable, preflight | `file.place`, `object.primaryTextFrame`, `layout.*`, `toc.*`, `index.*` |
| `revise` | Update a section's text from a changed manuscript without discarding frames, art, overrides | Paragraph identity and the story edit commands; this is new engine logic (U-01) |
| `preflight` additions | Rows PB-04, PB-05, and a printer-spec check (PB-02) | `preflight.run` |
| UI | Publication Library, Theme picker and Book Assembly as panels or dialogs that call commands | Existing dock and dialog architecture |

### Principal technical uncertainties

- **U-01 Revision-safe regeneration (acceptance G).** `story.updateLink` replaces local edits (S). A safe design
  must key paragraphs between manuscript versions and apply insert, delete and change operations to the live story
  through the existing edit commands (R6 and R7 show the story edit path works), leaving frame geometry, anchored
  objects, parent overrides and character overrides alone. Hard cases: heavily edited paragraphs, moved
  paragraphs, local formatting inside changed paragraphs. Estimate 2 to 3 focused days and a real chance it needs a
  reduced guarantee (manuscript changes must be in the manuscript, with overrides kept at paragraph level).
- **U-02 TOC and index overflow (R3).** Both stay in one frame. Options: reserve front-matter frames and thread
  them, or adopt upstream PR #4005 once merged. Page-count changes from a longer TOC shift every page number, so
  assembly must iterate. Estimate 0.5 to 1 day without upstream help.
- **U-03 Windows GUI behaviour.** Smart Text Reflow bug (#165), copy and paste (#351 and others), GUI performance on
  400-page books (#2386, #3980) are upstream defects reported against Windows and Linux builds. None was run here.
  If they reproduce, repair cost is open-ended and is the single biggest threat to the schedule.
- **U-04 Print specification (acceptance H).** No printer has been named. Validation is data-driven, but the
  correct limits come from the printer.
- **U-05 Dependency availability.** The build needs GitHub access to storytold repositories (PD-005).

## 8. Reproducing the stress evidence

```sh
# Manuscript: 40 chapters of seeded synthetic text, 115k words, with tables and lists (any generator will do).
designcraft-cli script s2.dcs --save stress.designcraft   # file.new (6x9 in, facing, primaryTextFrame) + file.place {autoflow:true}
designcraft-cli script s4.dcs                             # file.open, preflight.run
designcraft-cli script s5.dcs --save stress-toc.designcraft   # toc.generate {styles:["Heading 1","Heading 2"]}
designcraft-cli script s6.dcs                             # file.exportPdf
```

For R7 use `file.place {frame: <primary frame id>}` (no autoflow) and `story.replaceRange`, then `document.inspect` for
`pageCount`. These scripts belong in the Cindrix test corpus once the corpus is established (WP10).

## 9. Upstream developments considered

Open upstream work checked on 2026-12-15 (titles from search; PR contents sampled only for #4248 and #4005 through a
read-only fetch). None is merged, so none is adopted. Recommend re-checking when the upstream sync happens.

| Upstream | Subject | Bearing | Recommendation |
|---|---|---|---|
| PR #4248 | Book TOC across every chapter, chapter reordering | Fills BK-02, BK-08 | Adopt after it merges and passes our book tests, only if chapter books are used |
| PR #4005 | TOC and index flow onto more pages instead of overset | Fills U-02, MS-10 | Highest value. Adopt after merge; its branch is based on a different main, so no direct diff is meaningful here |
| PR #3739, #4010 | Book PDF options; right-side book pagination | BK-07 | Adopt after merge if chapter books are used |
| PR #4013 | PDF TOC lines link to headings | PB-01 | Nice to have |
| Issue #3847 | Smart document templates with named editable fields | TH-xx | Future upstream template concept. Watch; do not wait for it |
| Issues #2386, #3980 | Large-book GUI performance | BK-12, U-03 | Test on Windows before relying on chapter books |

## 10. Roadmap, effort and sequence

Planning target from the directive: about 5 to 7 focused days. Realistic estimate below; the packages are the
directive's ten, consolidated because single-document assembly removes most book-wide work.

| # | Package (consolidates) | Content | Effort (focused days) | Depends on |
|---|---|---|---|---|
| 1 | Foundation and governance | This work | Done | none |
| 2 | Upstream verification on Windows | Windows CI build and CLI test run, GUI smoke test (U-03), `cargo xtask` gates | 0.5 to 1 | PD-008 |
| 3 | Theme and publication core (directive 4, 5) | `theme.*`, `publication.*`, manifests, create-from-theme, save-as-theme, BK-04 repair, snapshot | 2 to 3 | PD-002, PD-003 |
| 4 | Assembly (directive 6, 7 in part) | Manifest to document: primary frame, styleMap, fonts (MS-04), matter, chapter openers, TOC and index iteration, reflow | 2 to 3 | 3, U-02 |
| 5 | Revision-safe regeneration | `revise` (U-01) | 2 to 3 | 4 |
| 6 | Preflight and export safety (8, 9 in part) | PB-02, PB-04, PB-05 | 1 to 1.5 | PD-007 for print |
| 7 | Branding, offline, Windows distribution (3, 9) | BR-01, BR-02, DS-01, DS-02 | 1 to 1.5 | PD-001, PD-004, PD-005, PD-008 |
| 8 | Integrated acceptance A to J (10) | Test publications, stress 500 pages, Windows clean-machine run | 1.5 to 2 | all |

Total about 10 to 15 focused days. The 5 to 7 day target is achievable for acceptance A, B, E, F and I if packages
3 and 4 go smoothly and Windows behaves; G, H and J are the realistic risks (U-01, PD-007, U-03).

## 11. Genuine blockers

- No Windows environment in this sandbox: Windows build, GUI and clean-machine installation (J) cannot be verified
  here. Windows CI is the workaround (PD-008).
- No named commercial printer specification (PD-007), so acceptance H cannot start.
- No other blocker for packages 3 and 4. Section 2 has the build, test and layer-check results.
