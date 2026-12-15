# Cindrix Publisher: current handoff

Overwrite this file each session. Last updated 2026-12-15 after the Foundation Establishment assignment.

## State

- `main` = DesignCraft baseline `83795c5` plus the `cindrix/` documents and one line in `CLAUDE.md`. No application
  source has changed. Upstream `main` is also `83795c5`.
- Governance, registers and the capability matrix are in place. Acceptance criteria A to J are open
  (`GOVERNANCE.md` section 6).
- Linux debug build of `designcraft-cli` passes. Windows, GUI and packaging are unverified.

## Start here

1. Read `GOVERNANCE.md`, then the pending decisions in `REGISTERS.md` section 1 (PD-001 to PD-008).
2. Build: `cargo build --locked -p designcraft-cli` (about 12 minutes on two cores, debug). Rust 1.95 or newer.
3. Discover commands with `target/debug/designcraft-cli commands` and `describe <id>`; scripts run with
   `designcraft-cli script file.dcs` (syntax in `docs/agents.md`).
4. Never edit `AGENTS.md`. Put Cindrix code in new files; list any upstream file touched in `REGISTERS.md` section 3.

## Next execution step (recommended directive)

Work package 3 plus the unblocked part of 4, as one package:

1. Add `crates/publisher` with manifest, theme discovery and validation, and path confinement.
2. Register `theme.list`, `theme.validate`, `publication.create`, `theme.saveFromDocument`, `publication.assemble`
   in the engine command registry so the GUI, CLI and MCP all get them.
3. Assemble a manifest into one document: sections placed into a primary text frame with the theme's `styleMap`,
   Aptos font fix (MS-04), front and back matter sections, chapter-opener parents, TOC and index regenerated
   until pagination is stable, preflight at the end.
4. Prove acceptance A, B and E on a test theme; record R-level evidence in `ASSESSMENT.md`.
5. In parallel and independent: repair BK-04 (book path portability), and put a Windows build and CLI test run on
   GitHub Actions (needs PD-008).

Authority needed before step 1: PD-002 (single document per publication) and PD-003 (theme and library
locations). If they are not answered, proceed on the recommendations in `REGISTERS.md` and say so in the report.

Do not start: regeneration (WP5) before WP4 exists; branding (WP7) before PD-001; print validation before PD-007.

## Cautions

- Export wrote a PDF with overset text dropped and only a warning (R4, R6). Cindrix flows must treat overset as
  an error.
- Text inserted into an autoflowed story does not repaginate (R6). Use a primary text frame (R7).
- `story.updateLink` replaces local edits. Do not build regeneration on it.
- Markdown placement brings Word-default fonts that are not installed (R2).
- Upstream gaps 0 and 1 (`docs/gaps.md`) concern Smart Text Reflow and Windows copy and paste; check them on Windows
  before declaring the GUI usable.
- Scratch files from this assessment (stress scripts, manuscripts, PDFs) were kept out of the repository.
