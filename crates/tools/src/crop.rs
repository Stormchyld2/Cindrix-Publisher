//! Crop tool (C): crops the selected placed image without touching its pixels.
//!
//! The frame is the crop window and the picture sits behind it. With one image selected the tool shows the
//! window's eight handles and the whole picture as a dashed outline: dragging a handle moves that edge (Shift keeps
//! the window's proportions), dragging inside the window slides the picture behind it, and clicking another image
//! selects it. Every change is one `image.crop` command, previewed while the pointer moves and committed on release, so
//! it is one undo step; Escape drops a gesture in progress. Reset, aspect presets and numeric entry go through the same
//! command (`image.crop`), which is also what the CLI and MCP use.

use designcraft_doc::{Content, ItemId};
use designcraft_geom::{Affine, Point, Rect, Shape};
use serde_json::json;

use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

/// Screen-pixel half-size of a handle's hit square.
const HANDLE_PX: f64 = 6.5;
/// Smallest window a drag leaves, in screen pixels.
const MIN_PX: f64 = 8.0;

#[derive(Clone, Debug)]
enum Drag {
    /// Moving one edge or corner of the window; `from` is the window on the canvas at pointer down.
    Handle { id: ItemId, handle: usize, start: Point, from: Rect, to_spread: Affine },
    /// Sliding the picture behind the window.
    Slide { id: ItemId, start: Point, to_spread: Affine },
}

#[derive(Default)]
pub struct CropTool {
    drag: Option<Drag>,
    /// The pointer has moved since it went down (a plain click changes nothing).
    moved: bool,
}

/// The image being cropped: its id, its window and its whole picture on the canvas, and the canvas → spread map.
struct Target {
    id: ItemId,
    window: Rect,
    picture: Rect,
    to_spread: Affine,
}

fn target(cx: &ToolContext) -> Option<Target> {
    let [id] = cx.selection.items.as_slice() else { return None };
    let it = cx.doc.item(*id)?;
    let Content::Graphic(g) = &it.content else { return None };
    if it.locked {
        return None;
    }
    let m = cx.item_canvas_xf(*id)? * it.xf;
    let window = m.transform_rect_bbox(it.inner_bounds());
    let picture = (m * g.xf).transform_rect_bbox(Rect::new(0.0, 0.0, g.size.0, g.size.1));
    let to_spread = cx.item_canvas_xf(*id)?;
    (to_spread.determinant().abs() > 1e-12).then(|| Target { id: *id, window, picture, to_spread: to_spread.inverse() })
}

/// The handle positions: 0 TL, 1 T, 2 TR, 3 R, 4 BR, 5 B, 6 BL, 7 L.
fn handles(r: Rect) -> [Point; 8] {
    let c = r.center();
    [
        Point::new(r.x0, r.y0),
        Point::new(c.x, r.y0),
        Point::new(r.x1, r.y0),
        Point::new(r.x1, c.y),
        Point::new(r.x1, r.y1),
        Point::new(c.x, r.y1),
        Point::new(r.x0, r.y1),
        Point::new(r.x0, c.y),
    ]
}

fn handle_at(r: Rect, p: Point, tol: f64) -> Option<usize> {
    handles(r)
        .iter()
        .enumerate()
        .filter(|(_, h)| (h.x - p.x).abs() <= tol && (h.y - p.y).abs() <= tol)
        .min_by(|(_, a), (_, b)| ((a.x - p.x).powi(2) + (a.y - p.y).powi(2)).total_cmp(&((b.x - p.x).powi(2) + (b.y - p.y).powi(2))))
        .map(|(i, _)| i)
}

/// `from` with the edges `handle` owns moved by the pointer's travel `(dx, dy)`. With `keep_shape` the window keeps its
/// proportions (the corner handles set the size; an edge handle sets one side and the other follows about the middle).
fn dragged(from: Rect, handle: usize, dx: f64, dy: f64, keep_shape: bool, min: f64) -> Rect {
    let (mut x0, mut y0, mut x1, mut y1) = (from.x0, from.y0, from.x1, from.y1);
    if [0, 6, 7].contains(&handle) {
        x0 += dx;
    }
    if [2, 3, 4].contains(&handle) {
        x1 += dx;
    }
    if [0, 1, 2].contains(&handle) {
        y0 += dy;
    }
    if [4, 5, 6].contains(&handle) {
        y1 += dy;
    }
    if keep_shape && from.width() > 0.0 && from.height() > 0.0 {
        let aspect = from.width() / from.height();
        let (w, h) = ((x1 - x0).abs().max(min), (y1 - y0).abs().max(min));
        let (w, h) = match handle {
            1 | 5 => (h * aspect, h),
            3 | 7 => (w, w / aspect),
            _ => if w / h > aspect { (h * aspect, h) } else { (w, w / aspect) },
        };
        // The corner or edge opposite the handle stays where it was.
        let (ax, ay) = (if [0, 6, 7].contains(&handle) { from.x1 } else { from.x0 }, if [0, 1, 2].contains(&handle) { from.y1 } else { from.y0 });
        let cx = (from.x0 + from.x1) / 2.0;
        let cy = (from.y0 + from.y1) / 2.0;
        let (nx0, nx1) = if matches!(handle, 1 | 5) { (cx - w / 2.0, cx + w / 2.0) } else if [0, 6, 7].contains(&handle) { (ax - w, ax) } else { (ax, ax + w) };
        let (ny0, ny1) = if matches!(handle, 3 | 7) { (cy - h / 2.0, cy + h / 2.0) } else if [0, 1, 2].contains(&handle) { (ay - h, ay) } else { (ay, ay + h) };
        (x0, y0, x1, y1) = (nx0, ny0, nx1, ny1);
    }
    let (lx, hx) = (x0.min(x1), x0.max(x1));
    let (ly, hy) = (y0.min(y1), y0.max(y1));
    Rect::new(lx, ly, hx.max(lx + min), hy.max(ly + min))
}

impl Tool for CropTool {
    fn id(&self) -> &'static str {
        "crop"
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        match ev.kind {
            PointerKind::Down => {
                self.moved = false;
                if let Some(t) = target(cx) {
                    if let Some(handle) = handle_at(t.window, ev.pos, cx.tol(HANDLE_PX)) {
                        self.drag = Some(Drag::Handle { id: t.id, handle, start: ev.pos, from: t.window, to_spread: t.to_spread });
                        return vec![];
                    }
                    if t.window.contains(ev.pos) {
                        self.drag = Some(Drag::Slide { id: t.id, start: ev.pos, to_spread: t.to_spread });
                        return vec![];
                    }
                }
                // Another image: select it, so its window and picture show.
                match cx.hit(ev.pos).map(|(_, id)| cx.doc.top_level_of(id).unwrap_or(id)) {
                    Some(id) if cx.doc.item(id).is_some_and(|it| matches!(it.content, Content::Graphic(_))) => {
                        vec![Action::Exec("selection.set".into(), json!({"ids": [id.0], "content": false}))]
                    }
                    _ => vec![],
                }
            }
            PointerKind::Drag => {
                let Some(drag) = self.drag.clone() else { return vec![] };
                let mut out = vec![];
                let (start, travel) = match &drag {
                    Drag::Handle { start, .. } | Drag::Slide { start, .. } => (*start, ev.pos - *start),
                };
                if !self.moved {
                    if travel.hypot() < cx.tol(2.0) {
                        return vec![];
                    }
                    self.moved = true;
                    out.push(Action::Begin("Crop Image".into()));
                }
                let _ = start;
                match drag {
                    Drag::Handle { id, handle, from, to_spread, .. } => {
                        let window = dragged(from, handle, travel.x, travel.y, ev.mods.shift, cx.tol(MIN_PX));
                        let r = to_spread.transform_rect_bbox(window);
                        out.push(Action::Preview("image.crop".into(), json!({"ids": [id.0], "rect": [r.x0, r.y0, r.x1, r.y1]})));
                    }
                    Drag::Slide { id, start, to_spread } => {
                        let d = (to_spread * ev.pos) - (to_spread * start);
                        out.push(Action::Preview("image.crop".into(), json!({"ids": [id.0], "move": [d.x, d.y]})));
                    }
                }
                out
            }
            PointerKind::Up => {
                let was = self.drag.take().is_some();
                let moved = std::mem::take(&mut self.moved);
                match (was, moved) {
                    (true, true) => vec![Action::Commit],
                    (true, false) => vec![Action::Handled],
                    _ => vec![],
                }
            }
            _ => vec![],
        }
    }

    fn key(&mut self, _cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        if key == ToolKey::Escape && self.drag.take().is_some() {
            return if std::mem::take(&mut self.moved) { vec![Action::Cancel] } else { vec![Action::Handled] };
        }
        vec![]
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        let Some(t) = target(cx) else { return vec![] };
        let tol = cx.tol(HANDLE_PX / 2.0);
        let mut out = vec![
            Overlay::Path { path: Shape::to_path(&t.picture, 0.1), color: [150, 150, 150], dashed: true },
            Overlay::Path { path: Shape::to_path(&t.window, 0.1), color: [0, 0, 0], dashed: false },
        ];
        out.extend(handles(t.window).iter().map(|h| Overlay::Path { path: Shape::to_path(&Rect::new(h.x - tol, h.y - tol, h.x + tol, h.y + tol), 0.1), color: [0, 0, 0], dashed: false }));
        out
    }

    fn cursor(&self, cx: &ToolContext, p: Point, _m: Mods) -> Cursor {
        let Some(t) = target(cx) else { return Cursor::Arrow };
        match handle_at(t.window, p, cx.tol(HANDLE_PX)) {
            Some(0 | 4) => Cursor::ResizeNwSe,
            Some(2 | 6) => Cursor::ResizeNeSw,
            Some(1 | 5) => Cursor::ResizeV,
            Some(_) => Cursor::ResizeH,
            None if t.window.contains(p) => Cursor::Move,
            None => Cursor::Arrow,
        }
    }

    fn busy(&self) -> bool {
        self.drag.is_some()
    }

    fn clear_document_gesture(&mut self) -> bool {
        self.drag = None;
        self.moved = false;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edge_handle_moves_only_its_edge() {
        let from = Rect::new(10.0, 10.0, 110.0, 60.0);
        let r = dragged(from, 3, -30.0, 99.0, false, 1.0);
        assert_eq!((r.x0, r.y0, r.x1, r.y1), (10.0, 10.0, 80.0, 60.0), "the right edge only: {r:?}");
        let r = dragged(from, 0, 20.0, 5.0, false, 1.0);
        assert_eq!((r.x0, r.y0, r.x1, r.y1), (30.0, 15.0, 110.0, 60.0), "a corner moves its two edges");
    }

    #[test]
    fn dragging_past_the_opposite_edge_flips_the_window_but_never_collapses_it() {
        let from = Rect::new(10.0, 10.0, 110.0, 60.0);
        let r = dragged(from, 7, 200.0, 0.0, false, 4.0);
        assert!(r.width() >= 4.0 && r.x0 >= 110.0 - 0.01, "{r:?}");
        let r = dragged(from, 5, 0.0, -500.0, false, 4.0);
        assert!(r.height() >= 4.0, "{r:?}");
    }

    #[test]
    fn shift_keeps_the_proportions_about_the_fixed_corner() {
        let from = Rect::new(0.0, 0.0, 100.0, 50.0);
        for (handle, dx, dy) in [(4, 40.0, 3.0), (4, -30.0, -2.0), (2, 25.0, -8.0), (0, -20.0, -1.0), (6, -10.0, 30.0)] {
            let r = dragged(from, handle, dx, dy, true, 1.0);
            assert!((r.width() / r.height() - 2.0).abs() < 1e-9, "handle {handle}: {r:?}");
        }
        let r = dragged(from, 4, 40.0, 3.0, true, 1.0);
        assert_eq!((r.x0, r.y0), (0.0, 0.0), "the corner opposite the handle stays put");
        let r = dragged(from, 5, 0.0, 20.0, true, 1.0);
        assert!((r.width() / r.height() - 2.0).abs() < 1e-9 && ((r.x0 + r.x1) / 2.0 - 50.0).abs() < 1e-9, "an edge handle grows about the middle: {r:?}");
    }
}
