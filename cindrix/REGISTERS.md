# Cindrix Publisher: registers

One file, five registers. Each fact has one home; other documents link here. Dates are 2026-12-15 unless stated.

## 1. Author decision register

Approved decisions are not reopened without new substantive evidence. Pending decisions carry a recommendation and
do not block independent work.

### Approved

| ID | Decision | Source |
|---|---|---|
| AD-001 | DesignCraft is the approved application foundation and native publishing engine. Extend it; no competing engine or document model | Directive section 1 and 3 |
| AD-002 | Standalone, offline-first, universal Windows desktop publisher for in-house production; first target is the Blackbox Protocol Core Player's Handbook (about 350 pages) without making Blackbox an application dependency | Directive section 2 |
| AD-003 | Themes are self-contained folders using JSON configuration and native DesignCraft template documents. Homebrewery is a benchmark only. No CSS interpreter without separate approval. Collections organise publications; themes decide appearance | Directive section 6 |
| AD-004 | Prefer extending the native `.dcbook` architecture over a Cindrix book format | Directive section 7 |
| AD-005 | The 15 architectural restrictions in `GOVERNANCE.md` section 3 | Directive section 4 |
| AD-006 | Initial assignment is governance, baseline verification and assessment only; application source changes are not authorised | Directive section 19 |

### Pending (recommendation first)

| ID | Decision needed | Recommendation | Blocks |
|---|---|---|---|
| PD-001 | Product name, icon and branding. Modified distributions must remove or replace the ArtCraft Marks (`docs/brand/LICENSE-brand.txt`); plain-text "based on DesignCraft by the ArtCraft team" is allowed. The app icon files are licensed MIT/Apache and may be reused or replaced | Confirm "Cindrix Publisher"; supply or approve new icon and wordmark; remove `docs/brand/` marks from builds | WP7 branding |
| PD-002 | Assembly model: one document per publication, or chapter documents in a `.dcbook` | One document per publication by default; `.dcbook` kept unmodified; reconsider only if acceptance D fails on Windows | WP3, WP4 |
| PD-003 | Where themes and the library live: a `Themes` folder beside the executable (portable), a per-user folder, and a configurable library root | Both locations plus per-library `Themes`; all paths stored relative | WP3 |
| PD-004 | Online update checker (`craft-update`) in the desktop app | Compile out or default off and remove prompts in Cindrix builds | WP7, acceptance I |
| PD-005 | Build dependency availability: the build needs GitHub access to `storytold/*` forks (craft-libs, egui, winit, indd-utils, winprint.rs, craft-ai-integrations) | Mirror those revisions into Stormchyld2 forks or keep a `cargo vendor` archive so builds survive upstream changes | WP7 |
| PD-006 | Upstream tracking: add `upstream` remote, periodic merge of storytold/designcraft `main` | Merge on a schedule you approve; Cindrix code lives in new files so merges stay clean | WP3 onward |
| PD-007 | Commercial print target: which printer and which product specification (trim sizes, bleed, ink limit, paper, binding) | Name one printer for the Blackbox handbook; encode its limits as a preflight spec file | Acceptance H |
| PD-008 | Windows verification: a Windows machine or GitHub Actions `windows` runners to build, test and package | Use GitHub Actions for build, CLI tests and MSI packaging; a human or VM runs the clean-machine GUI check. Cindrix workflow edits go in their own commit | WP2, acceptance J |

## 2. Master project register

One row per work package. Findings live in `ASSESSMENT.md`; this register points to them and records status only.

| WP | Package | Status | Findings | Next step |
|---|---|---|---|---|
| 1 | Foundation and governance | **Complete** 2026-12-15 | all | Maintain these documents |
| 2 | Upstream build verification | Partial: Linux debug CLI build and importer tests pass. Windows, GUI and packaging unverified | Section 2 | Windows CI per PD-008 |
| 3 | Theme and publication core | Not started | TH-01 to TH-09, LB-01 to LB-03, BK-04 | Needs PD-002, PD-003 |
| 4 | Manuscript import and assembly | Not started | MS-01 to MS-10 | After WP3; resolve U-02 |
| 5 | Revision-safe regeneration | Not started | MS-09, U-01 | After WP4 |
| 6 | Preflight and export safety | Not started | PB-02, PB-04, PB-05 | PB-02 needs PD-007 |
| 7 | Branding, offline, Windows distribution | Not started | BR-01, BR-02, DS-01, DS-02 | Needs PD-001, PD-004, PD-005 |
| 8 | Integrated acceptance A to J | Not started | `GOVERNANCE.md` section 6 | After WP3 to WP7 |

Consolidation from the directive's ten packages: branding and interface (3), theme management (4) and library and
native book integration (5) became WP3 and WP7; long-document remediation (7) collapsed into assembly (WP4) and
regeneration (WP5) because the single-document default avoids book-wide work; references, preflight, export and
automation (8, 9) became WP6.

## 3. Upstream baseline and integration register

| Item | Value |
|---|---|
| Upstream | `https://github.com/storytold/designcraft` |
| Imported baseline | `83795c59636076e88ea70eba75d8df3ded2487be` (upstream `main` on 2026-12-15; Cindrix `main` identical) |
| Version at baseline | 0.22.0 |
| Cindrix changes to date | None to application source. Added `cindrix/` (four documents). `CLAUDE.md` gains one line, `@cindrix/GOVERNANCE.md`, so agents load these rules; `AGENTS.md` (marked "do not edit this copy") is untouched |
| Upstream remote in the working clone | Not configured (PD-006) |
| Unmerged upstream proposals tracked | PR #4248 book TOC and reordering; #4005 TOC and index flowing onto more pages; #3739 book PDF options; #4010 book right-side pagination; #4013 PDF TOC links. All open at 2026-12-15, none adopted |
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
