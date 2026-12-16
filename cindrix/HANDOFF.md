# Handoff (overwritten each session)

Branch `integration/stabilization` (not pushed, not merged; `main` 7d55697 untouched).
Done this phase: craft-layers/craft-color-transform deps, Standard Mode, Swedish fix, table placement/preflight, image adjustments (`object.imageAdjust`), Crop (`image.crop`, Crop tool), Standard Layers, mode persistence, reflow tests, theme assessment (THEME-FOUNDATIONS.md).
Late fixes: spanning tables overprinted their own continuation (compose/table.rs, test in table_placement.rs); preflight table issues de-duplicated; hu label for Crop Tool.
Evidence: Linux debug, headless only. No Windows or real-display GUI verification (Windows target not installable here).
Gaps: layer thumbnails, current-spread-only Layers list, adjustments/curves UI, radial fade and clipping-mask UI, table placement UI control, hazard-style narrow tables still need Span chosen by the author (preflight warns), table widths are estimates.
Next: review integration branch, then Standard adjustments/mask UI and table placement control.
