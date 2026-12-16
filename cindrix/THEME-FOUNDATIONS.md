# Publication theme foundations (assessment only, nothing implemented)

Evidence labels as in `GOVERNANCE.md` §5: **S** source-confirmed (read in the pinned craft-libs `586aec6`), **D**
documentation-only, **I** inferred. Established 2026-12-15 under the Engine Stabilization directive §10.

## 1. What `theme-store` and `theme-editor` are (S)

| Crate | What it holds | Covers publication styles? |
|---|---|---|
| `craft-theme` (the model both build on) | The suite theme: `seeds` (neutral, accent, status colours), semantic tokens (`surface.*`, `text.*`, `line.*`, `state.*`, accent, status, data), shape/size/space/motion/type tokens for the **user interface**, light/dark variants, contrast, size, `icon_pack`, per-app pins (`apps.<id>`), the `craft-design-theme` v1 file format | No. A grep of the three crates for paragraph styles, margins, page size, parent/master pages and stylesheets finds only a test dump. Its "type roles" are interface type roles. |
| `craft-theme-store` | The machine-local folder `ArtCraft/themes` (`selection.json`, `library/<id>.json`), the lock/revision protocol so several apps change it safely, `SuiteClient`/`SuiteWatch`, the Preferences appearance page | No. It stores *which UI theme the suite shows* and the user's library of UI themes. |
| `craft-theme-editor` | Panels that explain a theme: token browser, token detail, contrast problems, per-app layer editor | No. It edits UI tokens. |

**Answer to the directive's question.** All three cover **application appearance only**. None covers publication styles, document
templates, reusable page designs or asset collections. DesignCraft already uses `craft-theme` for its own chrome
(`crates/ui-egui`, via `theme::Tokens`); that stays as it is and is a separate thing from a publication theme.

What is reusable from them is the *pattern*, not the schema: a versioned, self-describing JSON file with `schema` and
`schema_version`, tolerant reading (unknown keys kept), one file per theme in a library folder, a lock/revision write
protocol, and a watcher so an installed theme appears without a restart (acceptance workflow E).

## 2. What DesignCraft already has that a publication theme would be made of (S)

The document model already carries every ingredient; a publication theme is a **bundle of references to them**, not a new model:

| Ingredient | Where it lives now |
|---|---|
| Paragraph and character styles, nested/GREP styles, style groups, loading styles from another document | `crates/doc` styles; commands `style.*`; "Load Styles" |
| Object styles (frames, tables, callouts as styled frames) and table/cell styles | `crates/doc/src/table/*`, `object.style*` |
| Page size, margins, columns, baseline grid, bleed | the document setup (`file.new`, `layout.*`) |
| Parent (master) pages with inheritance through autoflow | `SpreadRef::Parent`, `layout.*` parent commands |
| Headers and footers, running text, page numbers | text variables and parent-page items |
| Swatches, gradients, colour settings | `swatch.*`, `crates/color` |
| Fonts | the font system and `craft-fonts` |
| Sections, numbering, TOC styles, books | `section.*`, `toc.*`, `book.*` (the book manifest already carries "style source") |
| Stat blocks, sidebars, callouts | ordinary styled frames and anchored objects today; no first-class "component" |
| Background art and chapter openers | placed graphics on parent pages or layers |

Two existing mechanisms matter most: **Load Styles** (copy styles from a source document) and the **book's style source** (R4):
a book already names one document its chapters take their styles from. A publication theme is that idea made portable.

## 3. Recommended architecture (not implemented)

**One principle:** a publication theme is a *document*. It is a `.designcraft` file (or a folder holding one with its assets) that
contains styles, parent pages, swatches, object styles, table styles and sample content, and nothing else. Applying a theme is
"load styles + parent pages + swatches from that document into this one" under the existing rules. This gives DesignCraft's own
engine, undo, save format and clean-room provenance for free, needs no second model and no custom CSS (restriction 6), and keeps
themes genre-neutral (restriction 7): a rulebook theme and a cookbook theme differ only in what they contain.

### 3.1 Package

```
<themes root>/publication/<theme-id>/
  theme.json            manifest: schema "cindrix-publication-theme", schema_version 1, id, name, version,
                        description, page sizes offered, provenance and licence of every asset
  theme.designcraft     the style source: styles, parent pages, swatches, object/table styles, sample frames
  assets/               fonts (via craft-fonts rules), backgrounds, ornaments, chapter-opener art, each with provenance
  preview/              thumbnails for the picker
```

`theme.json` follows the `craft-design-theme` conventions (self-describing, versioned, unknown keys kept) but is a **separate schema**:
the two must never be confused, because a UI theme restyles the application and a publication theme restyles a document.

### 3.2 Contents, mapped to the directive's list

| Directive item | Held as |
|---|---|
| Typography | paragraph + character styles, a font list with fallbacks, baseline grid |
| Paragraph and character styles | styles in `theme.designcraft` (named by *role*, see 3.3) |
| Page size, margins, columns | a document setup preset plus the manifest's allowed sizes |
| Parent pages | parent spreads, one per layout role (chapter opener, body 1-col, body 2-col, full-art, appendix) |
| Headers / footers | text variables and items on those parents |
| Chapter openers | a parent page plus a paragraph style marked as "chapter title" |
| Table styles | table and cell styles, with the placement default (`TablePlacement`, added here) and header-row rule |
| Stat blocks, sidebars, callouts | **object styles** (frame fill, stroke, inset, wrap) plus a paragraph-style family; each is a *component* the manifest lists with a role id |
| Backgrounds / artwork | graphics on parents or a background layer, with `ImageAdjust` and fade settings saved with them |

### 3.3 Roles, not names

The manifest maps **semantic roles** to the theme's own style names, so a manuscript can be imported once and bound to any theme:
`role.body`, `role.heading.1…6`, `role.table.header`, `role.table.cell`, `role.callout.note`, `role.statblock`, `role.caption`, …
Importers (Markdown, Word, RTF) already produce a small set of structural roles (heading levels, lists, tables, emphasis); a binding
step maps each to a style by role. A role a theme lacks falls back to a named default and is **reported** (rule 15: no silent
partial success), never dropped.

### 3.4 Applying and saving (acceptance E and F, and the G risk)

* **Add**: copy a folder into the themes root; a watcher (the `SuiteWatch` pattern) lists it; no recompilation (E).
* **Apply**: one command, `publication.applyTheme {theme, document}`, that loads styles, parents and swatches by role and records
  the theme id and version in the document. Registered, undoable, scriptable from CLI and MCP.
* **Save a design as a theme (F)**: `publication.saveTheme` writes the *styles, parents, swatches, object and table styles* of the open
  document to a package, **never its text**. A preview and the provenance manifest are written alongside.
* **Re-apply without destroying manual design (G)**: styles are applied by *name and role*; local overrides are listed before a re-apply
  and kept unless the author chooses to clear them. This is the same boundary as the open linked-story risk (`ASSESSMENT.md`): it must be
  solved before theme re-application is offered.

### 3.5 Reuse and licensing

* Reuse the `craft-theme-store` *protocol* by depending on it only if its API fits a second record type; otherwise copy the pattern in a
  new Cindrix crate. Decide at implementation time with evidence, not now.
* Fonts must come from `craft-fonts` (AGENTS rule 25) with their licences on `standards/licences.md` (rule 26). A theme with a font that is
  not on that list cannot ship.
* Every asset has recorded provenance in the manifest (rule 24). Themes are clean-room work (rule 23).

## 4. Findings

| ID | Finding | Evidence | Status |
|---|---|---|---|
| TH-01 | `craft-theme`, `craft-theme-store` and `craft-theme-editor` are application-appearance only | S | Closed (assessed) |
| TH-02 | A publication theme should be a document-plus-manifest bundle built from existing styles, parents, swatches, object and table styles | I | Recommended, not implemented |
| TH-03 | Roles (not style names) are the binding layer between imported manuscripts and a theme | I | Recommended, not implemented |
| TH-04 | Re-applying a theme must preserve local overrides: depends on the linked-story/override boundary (G) | S | Open, prerequisite |
| TH-05 | The theme manifest schema is separate from `craft-design-theme` | I | Recommended |
