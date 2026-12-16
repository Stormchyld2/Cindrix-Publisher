//! Preflight for tables: a technically valid PDF can still carry a table that runs past its column,
//! over other text, off the page or out of its own cells.
//!
//! The checks read the composed result, which is what is drawn and exported, rather than the table's
//! settings: a table whose columns were set wider than the measure is only a problem if the
//! composer let it overflow. What is flagged is accidental collision; a table that sits over art or
//! a text frame the author put there on purpose is not (only text lines count as collisions).

use designcraft_compose::{Cache, FrameText};
use designcraft_doc::{Content, Document, ItemId, TablePlacement};
use designcraft_geom::{Affine, Rect};

use super::preflight::Issue;

/// Points of slack before a table counts as past an edge: rounding, and a border's half weight.
const SLACK: f64 = 0.75;

struct Frame {
    item: ItemId,
    page: usize,
    xf: Affine,
    story: designcraft_doc::StoryId,
    text: std::sync::Arc<designcraft_compose::ComposedStory>,
}

impl Frame {
    fn ft(&self) -> Option<&FrameText> {
        self.text.frame(self.item)
    }
}

fn overlap(a: Rect, b: Rect) -> Option<Rect> {
    let r = Rect::new(a.x0.max(b.x0), a.y0.max(b.y0), a.x1.min(b.x1), a.y1.min(b.y1));
    (r.x1 > r.x0 && r.y1 > r.y0).then_some(r)
}

/// The table problems of the document, in reading order of spreads.
pub(super) fn table_issues(d: &Document, cache: &Cache) -> Vec<Issue> {
    let mut out = Vec::new();
    for (si, sp) in d.spreads.iter().enumerate() {
        let mut frames: Vec<Frame> = Vec::new();
        // Pictures and shapes that push text away (text wrap on): a table over one is an accident, not a design.
        let mut wrapping: Vec<(ItemId, Rect)> = Vec::new();
        let mut pending: Vec<_> = sp.items.iter().rev().map(|it| (it.as_ref(), Affine::IDENTITY)).collect();
        while let Some((it, parent)) = pending.pop() {
            pending.extend(it.children().iter().rev().map(|c| (c.as_ref(), parent * it.xf)));
            if !matches!(it.content, Content::Text(_)) && it.wrap.mode != designcraft_doc::WrapMode::None && !it.hidden {
                wrapping.push((it.id, (parent * it.xf).transform_rect_bbox(it.bounds())));
            }
            if let Content::Text(tf) = &it.content {
                let text = cache.get(d, tf.story, None);
                let bounds = (parent * it.xf).transform_rect_bbox(it.bounds());
                let first = d.first_page_of_spread(si);
                let page = first + sp.page_at_x(bounds.center().x).unwrap_or(0);
                frames.push(Frame { item: it.id, page, xf: parent * d.text_xf(it), story: tf.story, text });
            }
        }
        for f in &frames {
            let Some(ft) = f.ft() else { continue };
            for frag in &ft.tables {
                let to_spread = |r: Rect| f.xf.transform_rect_bbox(r);
                let rect = to_spread(frag.rect);
                let page = Some(f.page);
                let item = Some(f.item.0);
                let table = d.story(f.story).and_then(|s| s.tables.get(&frag.table).map(|t| &**t)).or_else(|| find_table(d, frag.table));
                let whole_frame = table.is_some_and(|t| matches!(t.options.placement, TablePlacement::SpanColumns | TablePlacement::OwnPage));
                // The column the table is set in (or all the frame's columns, for one set across them).
                let room = if whole_frame {
                    ft.columns.iter().copied().reduce(|a, b| Rect::new(a.x0.min(b.x0), a.y0.min(b.y0), a.x1.max(b.x1), a.y1.max(b.y1)))
                } else {
                    ft.columns.get(frag.column as usize).copied()
                };
                if let Some(room) = room {
                    let over = (frag.rect.x1 - room.x1).max(room.x0 - frag.rect.x0);
                    if over > SLACK {
                        out.push(Issue {
                            severity: "error",
                            kind: "tableOverflowsColumn",
                            message: format!(
                                "Table {} runs {over:.0} pt past its {}: it is {:.0} pt wide in {:.0} pt. Set its placement to fit the column, span the columns, or give it a page of its own",
                                frag.table,
                                if whole_frame { "frame" } else { "column" },
                                frag.rect.width(),
                                room.width()
                            ),
                            item,
                            page,
                        });
                    }
                }
                // Text of any frame on the spread that the table lands on.
                let mut hits = 0usize;
                for other in &frames {
                    let Some(oft) = other.ft() else { continue };
                    for line in oft.lines.iter().filter(|l| !l.glyphs.is_empty()) {
                        // A table fragment's own glyph-less line carries no text; cell text is inside the table.
                        let lr = other.xf.transform_rect_bbox(Rect::new(line.x0, line.baseline - line.ascent, line.end_x.max(line.x0), line.baseline + line.descent));
                        // A line box is as tall as its font's ascent and descent: a table's edge that grazes it
                        // (a border, the space after) is not an overprint, so a real one covers a good part of it.
                        if overlap(rect, lr).is_some_and(|o| o.width() > SLACK && o.height() > 0.3 * lr.height()) {
                            hits += 1;
                        }
                    }
                }
                if hits > 0 {
                    out.push(Issue {
                        severity: "error",
                        kind: "tableOverlapsText",
                        message: format!("Table {} overprints {hits} line(s) of body text", frag.table),
                        item,
                        page,
                    });
                }
                let covered = wrapping.iter().filter(|(_, w)| overlap(rect, *w).is_some_and(|o| o.width() > SLACK && o.height() > SLACK)).count();
                if covered > 0 {
                    out.push(Issue {
                        severity: "error",
                        kind: "tableOverlapsArtwork",
                        message: format!("Table {} is covered by {covered} picture(s) or shape(s) that wrap text. Move the artwork or make it narrower", frag.table),
                        item,
                        page,
                    });
                }
                // The page the table is on: anything past its edge is lost or clipped at trim.
                if let Some(pg) = sp.pages.get(f.page - d.first_page_of_spread(si)) {
                    let sheet = Rect::new(pg.x, 0.0, pg.x + pg.width, pg.height);
                    let past = (rect.x1 - sheet.x1).max(sheet.x0 - rect.x0).max(rect.y1 - sheet.y1).max(sheet.y0 - rect.y0);
                    if past > SLACK {
                        out.push(Issue {
                            severity: "error",
                            kind: "tableOffPage",
                            message: format!("Table {} extends {past:.0} pt beyond the page", frag.table),
                            item,
                            page,
                        });
                    }
                }
                // A cell that holds more than its row can show.
                let clipped = frag.cells.iter().filter(|c| c.overset && !c.repeated).count();
                if clipped > 0 {
                    out.push(Issue {
                        severity: "error",
                        kind: "tableCellClipped",
                        message: format!("Table {}: {clipped} cell(s) hold more text than they show", frag.table),
                        item,
                        page,
                    });
                }
                // Columns too narrow for their longest word break it mid-word: legible only by accident.
                if let Some(t) = table
                    && !t.columns_fit_words(frag.rect.width())
                {
                    out.push(Issue {
                        severity: "warning",
                        kind: "tableTooNarrow",
                        message: format!(
                            "Table {} is too narrow to keep words whole ({:.0} pt): span the columns or give it a page of its own rather than shrinking the type",
                            frag.table,
                            frag.rect.width()
                        ),
                        item,
                        page,
                    });
                }
            }
        }
    }
    // A table the composer could not place at all stays overset in its story, which `overset` reports.
    // A table that continues within a page (a second column, a second fragment) reports each problem once for that page.
    let mut seen = std::collections::HashSet::new();
    out.retain(|i| seen.insert((i.kind, i.item, i.page, i.message.clone())));
    out
}

fn find_table(d: &Document, id: u64) -> Option<&designcraft_doc::Table> {
    d.stories.values().find_map(|s| s.tables.get(&id).map(|t| &**t))
}
