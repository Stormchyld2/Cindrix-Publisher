# AD-018 acceptance: routine publishing tasks in Standard Mode

Rule (AD-018): a routine publishing task that needs Expert Mode is a **Standard Mode deficiency**. It is recorded here with a
reproducible test and is not accepted as a workaround. Evidence labels as in GOVERNANCE.md section 5 (R = run here, S = source-confirmed,
Q = unresolved). Everything below was run on Linux, debug build, headless; no Windows or real-display GUI behaviour is claimed.

## Manuscripts used

Generated for this run (no source repository touched), in `/home/claude/work/ad018/` (not in source control):
four Markdown chapters (headings, sections, a table, block quotes) and one Word file (`.docx`: two Heading 1 chapters, Heading 2,
bullet list, a table, bold and italic runs). Regenerate with the python snippet in the session log, or substitute the author's own
files: the steps below take any `.md` or `.docx` list. The author's own Word and Markdown manuscripts were not available in this
workspace, so this run is **not** the acceptance on the author's real manuscripts; that test is listed under "Author must run".

## Reproduce (headless, same commands the Standard Mode controls run)

```
designcraft-cli run \
 --cmd 'publication.assemble={"files":[...md and .docx...],"theme":"field-manual","title":"AD-018 Acceptance Book","toc":true}' \
 --cmd 'publication.placeArtwork={"path":"hero.png","spread":2,"x":100,"y":200}' \
 --cmd 'publication.placeArtwork={"path":"hero.png","spread":4,"size":"halfPage"}' \
 --cmd 'publication.placeArtwork={"path":"hero.png","spread":6,"size":"fullPage"}' \
 --cmd 'publication.placeArtwork={"path":"hero.png","spread":8,"size":"free","width":150,"x":300,"y":300}' \
 --cmd 'publication.insertBlock={"kind":"callout","spread":10,"x":100,"y":200}' \
 --cmd 'publication.insertBlock={"kind":"dataTable","spread":12,"x":100,"y":200}' \
 --cmd 'file.saveAs={"path":"book.designcraft"}'
# edit a manuscript file, edit the book by hand (find.change), then:
designcraft-cli run --in book.designcraft --cmd 'publication.revise={"files":[...],"dryRun":true}' --cmd 'publication.revise={"files":[...]}' \
 --cmd 'toc.update={}' --cmd 'preflight.run={}' --pdf-options '{"tagged":true,"bookmarksPanel":true}' --export book.pdf
```

## Result matrix

| # | Routine task | Standard Mode control | Result |
|---|---|---|---|
| 1 | Import Markdown and Word chapters, order them | Assembly: Add files, structure list | R pass (5 files, 30 pages, no warnings) |
| 2 | Choose theme, page size, columns, automatic composition options | Assembly settings | R pass (commands); S UI |
| 3 | Assemble with a Contents | Assemble Book | R pass; Contents lists all chapters and sections |
| 4 | Drop artwork anywhere, any size (column, across columns, half page, full page, exact size) | Design assets tray: Place choice + drag; Properties | R pass: real pointer drag verified in the GUI harness (page count 18 to 19, text wrapped); sizes verified by engine tests |
| 5 | Resize, rotate, flip, crop, fade a picture | Design Properties | R pass (earlier phase) |
| 6 | Anchor a picture to its text so it moves with the paragraph | Properties: Anchor to text; tray checkbox | R pass (engine test); anchored picture counts as manual work in a revision |
| 7 | Add a callout or data table block; table placement, header rows, add or delete rows and columns | Design tray buttons; Properties Table section | R pass (engine test runs every control's command); GUI table selection not exercised |
| 8 | Revise manuscripts without losing manual work | Assembly: Manuscript Revisions | R pass: untouched chapter updated, edited chapter reported as conflict and left as it was, new file added as a chapter, PDF checked |
| 9 | Validate, refresh Contents, export tagged PDF with bookmarks | Publishing | R pass |

## Deficiencies recorded (Standard Mode cannot do these; each needs Expert Mode today)

Each has the acceptance test "do the task from the Standard Mode workspaces only; passes when no Expert Mode switch is needed".

| ID | Routine task | Status |
|---|---|---|
| SM-1 | Build an index (mark entries, generate) | Open. Publishing can refresh an existing index; creating one has no Standard control (S: no `index.*` use in `standard/` apart from the refresh) |
| SM-2 | Insert a cross-reference ("see page N") | Open (S: no `xref` use in `standard/`) |
| SM-3 | Find and replace text across the book | Open (S: no Find in `standard/`; engine `find.change` exists and works) |
| SM-4 | Choose a commercial print specification (PDF/X, bleed and marks from a named profile) | Blocked on PD-007 (no printer named) |
| SM-5 | Edit the content of a table cell and apply a paragraph style to selected text on the canvas | Q: Design workspace uses the canvas text tools, not exercised by a test here |
| SM-6 | Delete or reorder pages | Q: the page strip offers Add page; delete and reorder not exercised |
| SM-7 | Edit a master page (running heads, folios) after assembly | Open: theme-driven only (S) |
| SM-8 | Table, picture or block overlapping on a page is reported by preflight but composition does not move the table clear of the picture | Open; reported honestly (`tableOverlapsArtwork`), the author resolves it by moving or resizing |

These are findings, not completed work. None was fixed in this round; the user directed other priorities. They are not accepted as workarounds.

## Author must run (real display, Windows, own manuscripts)

1. Assemble the author's own Word and Markdown manuscripts; confirm the Contents and chapter openers.
2. Drag artwork from the tray in each Place choice; confirm the result matches intent on screen.
3. Hand-edit a chapter, revise a manuscript file, confirm the conflict list, then use "Use the manuscript version" and press Undo.
4. Tables: change placement and header rows; add and remove rows and columns.
