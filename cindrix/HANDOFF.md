# Handoff (overwritten each session)

Branch `integration/stabilization` (not merged; `main` untouched). Windows CI builds the portable zip on every push to this branch
(workflow "Cindrix Windows", artifact `CindrixPublisher-win-x64-portable`). Check `gh run list -R Stormchyld2/Cindrix-Publisher`.

## Done this round (R-L = Linux headless GUI harness, debug build)
See `REGISTERS.md` section 6 for each finding, resolution and evidence. Summary: manuscript import and chapter recognition, a reorderable Book
Structure, real Validate, collapsible side trays, New Book and Open Book fixes, six starter themes with theme management, branding cleanup,
fallback glyphs in assembled books. clippy, `cargo xtask layers`, `cargo xtask assets` and the engine, textimport and ui-egui tests pass.

## Not verified
Windows GUI, native file dialogs, OS drag-and-drop, Publish click to PDF in the GUI, save and reopen in the GUI, Design workspace checks (DS-1),
Open Library and library restart persistence, the Standard Mode button in Expert Mode, icons and installer branding.

## Next
Close the open rows in REGISTERS.md section 6; a Windows run by the author after the next artifact.
