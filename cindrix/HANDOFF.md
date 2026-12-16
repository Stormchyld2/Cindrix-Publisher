# Handoff (overwritten each session)

Branch `integration/stabilization`, pushed (head d12a0af at time of writing). Not merged; `main` untouched.
Windows CI ("Cindrix Windows") built and smoke-exported a PDF on the previous head (run 49900912323, artifact
`CindrixPublisher-win-x64-portable`). A run for d12a0af was in progress when this was written; it is not yet verified.

## Done this session (evidence: R = Linux debug, headless, unless noted)
- TOC defect: root cause was chapter headings glued onto the previous chapter's last paragraph during assembly
  (they lost their style and dropped out of the Contents). Fixed in `publication.assemble`; regression test
  mutation-checked. Preflight now warns (`staleToc`) when a Contents no longer matches the headings. TOC pagination
  itself works (14-chapter, 235-page book, 3 contents pages, page numbers verified).
- Preflight categories in Publishing report real results; Page layout and References/links show "Not checked".
- Export option "Include table of contents (refresh before export)", Tagged PDF kept.
- Assembly and Publishing previews have no selection handles or chrome (`ui.preview_only`).
- Real page thumbnails and real layer thumbnails for pictures (screenshot-verified). Text and group rows keep the
  library's kind tile.
- Design Properties panel rebuilt (image, placement/wrap, transform, crop, mask/gradient fade, adjustments, blend).
- Asset drag-and-drop and click-to-place via `publication.placeArtwork` (column-width snap, bounding-box wrap,
  repagination, no text lost; tested). Preflight error `tableOverlapsArtwork`.

## Not verified
- The drag gesture itself (engine command is tested, the pointer drag is not).
- Anything on Windows or a real display; GUI responsiveness at 350 pages.

## Known gaps / next steps
- Manuscript revision: a linked-story update still replaces local edits (the main design risk, acceptance G).
- Theme items in the asset tray and drag-to-page; tables, stat blocks and callouts UI; artwork anchoring
  ("move with text"); index UI; printer profiles (PD-007 blocked).
- Cross-reference and margin/overlap preflight checks do not exist yet (shown as "Not checked").
- AD-018 acceptance tests (routine task needing Expert Mode = Standard Mode deficiency) not yet written.
- Native title bar, provisional logo and hero crops; Properties layout is PhotoCraft-style, not pixel-identical.
- TTRPG acceptance run and refreshed side-by-side screenshots.
