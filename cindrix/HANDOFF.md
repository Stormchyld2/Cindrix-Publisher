# Cindrix Publisher: handoff (controlled stop, 2026-12-17)

Branch `integration/stabilization`, never merged to `main`. Evidence labels as in GOVERNANCE section 5. Linux headless GUI harness only; nothing here was run on Windows.

## State at stop
- Verified (Linux): save/close/reopen in a fresh process restores the Assembly book record (`Document.book`, command `publication.book`, `crates/ui-egui/src/standard/book_record.rs`); Open Library opens the library page; New Book → Import → Assemble → Design → Publishing → real Publish click gives a PDF for master.md (125 pp) and master.docx (111 pp), 48/48 completion markers and 4/4 appendices in both PDFs, 30/30 tables in the md PDF, Preflight 0 errors.
- Fixed this session: missing Word/code fonts mapped to bundled ones at assemble (`bundle_fallback_fonts`, publication.rs); PDF named from the book title; ASSETS.md entries for three theme backgrounds (the earlier "assets passed" was wrong).
- Checks run on 30f48a7: 34 test binaries pass (engine, doc, render, idml, ui-egui, textimport); clippy -D warnings, `cargo xtask layers`, `cargo xtask assets` pass. After f34b581 only clippy and the publication tests were re-run.

## Remaining, in order
1. Persistence: manual edits, artwork, layers, callouts and revision baselines across reopen (untested); outstanding revision conflicts are not persisted (recompute via `publication.manuscript`).
2. Dashboard: collections and metadata persisting across restarts, library listing and reopen of saved books (`standard/library.rs`, `dashboard.rs`).
3. Design workspace through the Standard Mode GUI: theme assets tray, drag-drop artwork, Free Transform/Ctrl+T, layers, anchoring, wrap, tables/callouts, undo/redo, trays.
4. Mode switching Standard/Expert (title-bar "Standard Mode" button unverified).
5. Six starter themes on assembled books (only fantasy and sci-fi rendered); reopen persistence of the theme.
6. Unsupported-content table (charts, Mermaid, images, comments, headers/footers, link targets); `textimport::word_losses` messages exist, untested against the masters.
7. Branding: window/app icons still the old mark; master logo and icon files needed from Jay.
8. Known: Tables preflight warns (39 md, 26 docx) and was not triaged; Publishing leaves the document "Unsaved changes"; TOC extent in the Contents page not verified; Linux used for all checks.
9. Update REGISTERS.md section 6, AD-018-ACCEPTANCE.md, ASSESSMENT.md; run `cargo xtask wasm`/`parity`; wait for the Windows CI artifact; do not publish a release.

## Harness
`cargo build -p designcraft-ui-egui --examples`; script runner `target/debug/examples/ui_shot script.jsonl` with `VK_ICD_FILENAMES=/opt/lavapipe/lvp_icd.json DESIGNCRAFT_CONFIG_DIR=<dir> DESIGNCRAFT_NO_PREFS=1 UI_SHOT_PPP=1 UI_SHOT_SIZE=1600x900 DESIGNCRAFT_SYNC_RENDER=1`. Click lines use `{"method":"ui.click","params":{"x":..,"y":..}}`. Coordinates at 1600x900: Assemble (1481,157), Validate (1211,157), Design nav (880,76), Publishing nav (1030,76), Publish (1370,825), New Book card (230,380), Create (624,499). Harness scripts and evidence were in /home/claude/work (not in the repo).
