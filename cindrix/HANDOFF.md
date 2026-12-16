# Handoff (overwritten each session)

Branch `integration/stabilization` (not merged; `main` untouched). Windows CI builds the portable zip on every push to this branch
(workflow "Cindrix Windows", artifact `CindrixPublisher-win-x64-portable`). Check `gh run list -R Stormchyld2/Cindrix-Publisher`.

## Done this round (R = Linux debug, headless)
- Manuscript revision: assembly records what each chapter came from and a fingerprint of the chapter (new `Document.manuscript`, saved in the
  file). `publication.manuscript` reports state; `publication.revise` replaces only untouched chapters whose file changed, reports a conflict
  for a chapter edited in the book whose file also changed and leaves it as it is, keeps edited chapters whose file did not change, appends
  new files as chapters, supports `dryRun` and an explicit `overwrite` (one undo step), and restores the book if anything fails mid-way.
  Anchored artwork, tables and style overrides inside a chapter count as manual work. UI: Assembly, Manuscript Revisions card.
- Artwork placement: column snapping is optional (`snap`), `size` = column | free | textWidth | halfPage | fullPage; explicit width honoured exactly.
  Tray has a Place choice and an Anchor to text checkbox. Real pointer drag from tray to canvas verified in the GUI harness.
- Artwork anchoring: `publication.anchorArtwork` (above line or inline; refuses a picture wider than a column, nothing changes); Properties
  Anchor to text, and an Anchored section with Release.
- Blocks: `publication.insertBlock` (editable callout, data table), tray buttons. Properties Table section: placement, header rows, repeat header,
  add/delete rows and columns, equal columns, make header.
- AD-018 acceptance run on 4 Markdown + 1 Word manuscript: `AD-018-ACCEPTANCE.md` (results and recorded Standard Mode deficiencies SM-1..SM-8).

## Not verified
- Windows and real-display behaviour; GUI table selection and cell editing; the author's own manuscripts.

## Next
- Close SM-1..SM-3 (index, cross-references, find/replace in Standard Mode), SM-5/6 checks, theme items in the asset tray, printer profiles after PD-007.
