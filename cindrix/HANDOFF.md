# Cindrix Publisher: handoff (2026-12-20)

Branch `integration/stabilization` (with `main` merged in, so the 2026-12-20 owner-decisions record is present). Evidence labels as in GOVERNANCE section 5. All runs were on Linux (unit tests, engine tests, the headless GUI harness). Nothing was run on Windows.

## State
- Owner-reported defects re-checked against the code and run in the harness (details and evidence in `REGISTERS.md` section 6):
  - Fixed this session: chapter recognition for manuscripts without heading styles (AS-004); Open Book / library card / drop leaving the author on the Dashboard when the file opens on a worker thread, which is how Windows opens files (DB-006); `.dcbook` opening into an Expert-only panel without saying so; DesignCraft wording in the Quit item, Expert Mode text and file-dialog filters (BR-1).
  - Verified working, no change needed: import and Book Structure display, select, move up/down, remove, the centre preview (manuscript text before assembly, pages after), Assemble Book, Validate, Publishing preview and preflight, Open Library, library card open, Expert Mode to Standard Mode button (DB-004, MD-1, AS-002 to AS-007).
- Not yet checked on Windows: everything above that depends on the native file dialog, OS drag-and-drop and background file reads. The DB-006 fix is covered by a unit test of the background-open path, not by a Windows run.

## Remaining, in order
1. AS-010: chapters of one file cannot be interleaved with chapters of another (`Structure::plan` refuses). Needs `publication.assemble` to accept parts (file plus chapter list).
2. Design workspace through the Standard Mode GUI (DS-1): drag-and-drop artwork, Free Transform / Ctrl+T, layers, anchoring, wrap and reflow after a move, tables and callouts, undo/redo. Engine tests cover wrap, repagination and transforms; the GUI path was not re-run.
3. Persistence across reopen: manual edits, artwork, layers, callouts, revision baselines. Outstanding revision conflicts are not persisted (recompute via `publication.manuscript`). A reopened book opens in Design; its Book Structure comes back from the book record when Assembly is opened.
4. Dashboard: library card title is the file name, not the book title; collections and metadata across restarts.
5. Six starter themes on assembled books (only fantasy and sci-fi rendered earlier); theme persistence across reopen.
6. Unsupported-content table (charts, Mermaid, comments, headers/footers) against the master manuscripts.
7. Branding: window and app icons are still the old mark; logo and icon files are needed from the owner (PD-010).
8. Publishing leaves the document "Unsaved changes"; Tables preflight warnings untriaged; TOC extent not verified.
9. Run `cargo xtask wasm` and `parity`; wait for the Windows CI artifact; do not publish a release.

## Harness
`cargo build -p designcraft-ui-egui --examples`, then `target/debug/examples/ui_shot script.jsonl` with `VK_ICD_FILENAMES=/opt/lavapipe/lvp_icd.json DESIGNCRAFT_CONFIG_DIR=<empty dir> DESIGNCRAFT_NO_PREFS=1 UI_SHOT_PPP=1 UI_SHOT_SIZE=1600x900 DESIGNCRAFT_SYNC_RENDER=1` (set all of them in the same shell command as the run; without them the window size and scale differ and clicks miss). Clicks are `{"method":"ui.click","params":{"x":..,"y":..}}`; commands are `{"method":"engine.execute","params":{"command":..,"params":{..}}}`. At 1600x900: nav Dashboard (580,76), Assembly (746,76), Design (880,76), Publishing (1030,76); Assembly buttons Validate (1211,157), Assemble Book (1481,157); structure Up (443,257), Down (483,257), Remove (523,257); Expert Mode's Standard Mode button (1229,24). Scripts are not kept in the repository.
