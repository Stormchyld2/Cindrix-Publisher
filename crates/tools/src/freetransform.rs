//! Free Transform tool (E): one set of handles on the selection for moving, scaling, rotating and shearing.
//!
//! Drag inside the box to move; drag a handle to scale (Shift keeps the proportions, Alt scales about the origin);
//! drag just outside a corner to rotate about the origin (Shift snaps to 15 degrees); Ctrl-drag a side handle to
//! shear about the origin; Alt-click a handle (or the box middle) to put the origin there. The origin is one of the
//! nine reference points, the same ones the numeric `transform.set` fields use, so what is dragged and what is typed
//! agree. Every gesture is one command (`transform.set`, `transform.rotate`, `transform.shear` or `transform.move`)
//! previewed while the pointer moves and committed on release: one undo step, the same path the CLI and MCP use, and
//! text wrapped around the object recomposes as it changes.

use designcraft_doc::SpreadRef;
use designcraft_geom::{Point, Rect, Shape};
use serde_json::json;

use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

const HANDLE_PX: f64 = 6.5;
const ROTATE_PX: f64 = 26.0;
const MIN_PX: f64 = 4.0;

/// Handle order: 0 TL, 1 T, 2 TR, 3 R, 4 BR, 5 B, 6 BL, 7 L. The reference-point grid is row-major, 0 TL .. 8 BR.
const REF_OF_HANDLE: [usize; 8] = [0, 1, 2, 5, 8, 7, 6, 3];
const OPPOSITE_REF: [usize; 8] = [8, 7, 6, 3, 0, 1, 2, 5];

#[derive(Clone, Debug)]
enum Drag {
    Move { start: Point },
    Scale { handle: usize, start: Point, from: Rect, spread_size: (f64, f64), about_origin: bool, shift: bool },
    Rotate { start: Point, pivot: Point },
    Shear { handle: usize, start: Point, from: Rect },
}

pub struct FreeTransformTool {
    drag: Option<Drag>,
    moved: bool,
    /// The origin: a reference point 0..8 (4 is the middle).
    origin: usize,
}

impl Default for FreeTransformTool {
    fn default() -> Self {
        Self { drag: None, moved: false, origin: 4 }
    }
}

fn handle_points(r: Rect) -> [Point; 8] {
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

fn ref_point(r: Rect, rf: usize) -> Point {
    let (fx, fy) = ([0.0, 0.5, 1.0][rf % 3], [0.0, 0.5, 1.0][(rf / 3).min(2)]);
    Point::new(r.x0 + fx * r.width(), r.y0 + fy * r.height())
}

fn handle_at(r: Rect, p: Point, tol: f64) -> Option<usize> {
    handle_points(r)
        .iter()
        .enumerate()
        .filter(|(_, h)| (h.x - p.x).abs() <= tol && (h.y - p.y).abs() <= tol)
        .min_by(|(_, a), (_, b)| ((a.x - p.x).powi(2) + (a.y - p.y).powi(2)).total_cmp(&((b.x - p.x).powi(2) + (b.y - p.y).powi(2))))
        .map(|(i, _)| i)
}

/// The size a handle drag gives the box: `(new width, new height)` in the box's own units. A corner changes both
/// sides, a side handle one. Shift keeps the proportions; `about_origin` doubles the change (both sides move).
fn scaled_size(from: Rect, handle: usize, dx: f64, dy: f64, shift: bool, about_origin: bool, min: f64) -> (f64, f64) {
    let k = if about_origin { 2.0 } else { 1.0 };
    let sx = if [2, 3, 4].contains(&handle) { 1.0 } else if [0, 6, 7].contains(&handle) { -1.0 } else { 0.0 };
    let sy = if [4, 5, 6].contains(&handle) { 1.0 } else if [0, 1, 2].contains(&handle) { -1.0 } else { 0.0 };
    let (mut w, mut h) = ((from.width() + sx * dx * k).max(min), (from.height() + sy * dy * k).max(min));
    if shift && from.width() > 0.0 && from.height() > 0.0 {
        let aspect = from.width() / from.height();
        (w, h) = match (sx != 0.0, sy != 0.0) {
            (true, false) => (w, w / aspect),
            (false, true) => (h * aspect, h),
            _ => {
                if w / from.width() >= h / from.height() {
                    (w, w / aspect)
                } else {
                    (h * aspect, h)
                }
            }
        };
    }
    (w.max(min), h.max(min))
}

/// Angle, in degrees counter-clockwise on screen, of `p` about `c`.
fn angle_of(c: Point, p: Point) -> f64 {
    (-(p.y - c.y)).atan2(p.x - c.x).to_degrees()
}

/// The selection's box on the canvas and on its spread (the same box in two coordinate systems), when it is one
/// spread's unlocked top-level items.
struct Target {
    canvas: Rect,
    spread_size: (f64, f64),
}

fn target(cx: &ToolContext) -> Option<Target> {
    if cx.selection.items.is_empty() {
        return None;
    }
    let mut spread: Option<SpreadRef> = None;
    let mut sb: Option<Rect> = None;
    for id in &cx.selection.items {
        let loc = cx.doc.find(*id)?;
        let it = cx.doc.item(*id)?;
        if loc.path.len() != 1 || it.locked || *spread.get_or_insert(loc.spread) != loc.spread {
            return None;
        }
        let b = it.bounds();
        sb = Some(sb.map_or(b, |r| r.union(b)));
    }
    let (canvas, sb) = (cx.selection_bounds()?, sb?);
    ([canvas.x0, canvas.y0, canvas.x1, canvas.y1, sb.x0, sb.y0, sb.x1, sb.y1].iter().all(|v| v.is_finite()) && sb.width() > 0.0 && sb.height() > 0.0)
        .then_some(Target { canvas, spread_size: (sb.width(), sb.height()) })
}

impl FreeTransformTool {
    fn pivot(&self, t: &Target) -> Point {
        ref_point(t.canvas, self.origin)
    }
}

impl Tool for FreeTransformTool {
    fn id(&self) -> &'static str {
        "freeTransform"
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        match ev.kind {
            PointerKind::Down => {
                self.moved = false;
                self.drag = None;
                if let Some(t) = target(cx) {
                    let tol = cx.tol(HANDLE_PX);
                    if let Some(h) = handle_at(t.canvas, ev.pos, tol) {
                        if ev.mods.alt && !ev.mods.shift {
                            // Alt-click puts the origin on that handle.
                            self.origin = REF_OF_HANDLE[h];
                            return vec![Action::Handled];
                        }
                        if ev.mods.ctrl && [1, 3, 5, 7].contains(&h) {
                            self.drag = Some(Drag::Shear { handle: h, start: ev.pos, from: t.canvas });
                        } else {
                            self.drag = Some(Drag::Scale { handle: h, start: ev.pos, from: t.canvas, spread_size: t.spread_size, about_origin: ev.mods.alt, shift: ev.mods.shift });
                        }
                        return vec![];
                    }
                    if t.canvas.contains(ev.pos) {
                        if ev.mods.alt && (ev.pos - t.canvas.center()).hypot() <= tol * 2.0 {
                            self.origin = 4;
                            return vec![Action::Handled];
                        }
                        self.drag = Some(Drag::Move { start: ev.pos });
                        return vec![];
                    }
                    let outer = Rect::new(t.canvas.x0 - cx.tol(ROTATE_PX), t.canvas.y0 - cx.tol(ROTATE_PX), t.canvas.x1 + cx.tol(ROTATE_PX), t.canvas.y1 + cx.tol(ROTATE_PX));
                    if outer.contains(ev.pos) {
                        self.drag = Some(Drag::Rotate { start: ev.pos, pivot: self.pivot(&t) });
                        return vec![];
                    }
                }
                // Elsewhere a click selects, like the Selection tool.
                match cx.hit(ev.pos).map(|(_, id)| cx.doc.top_level_of(id).unwrap_or(id)) {
                    Some(id) => vec![Action::Exec("selection.set".into(), json!({"ids": [id.0]}))],
                    None => vec![Action::Exec("selection.clear".into(), json!({}))],
                }
            }
            PointerKind::Drag => {
                let Some(drag) = self.drag.clone() else { return vec![] };
                let start = match &drag {
                    Drag::Move { start } | Drag::Scale { start, .. } | Drag::Rotate { start, .. } | Drag::Shear { start, .. } => *start,
                };
                let mut out = vec![];
                if !self.moved {
                    if (ev.pos - start).hypot() < cx.tol(2.0) {
                        return vec![];
                    }
                    self.moved = true;
                    out.push(Action::Begin(
                        match drag {
                            Drag::Move { .. } => "Move",
                            Drag::Scale { .. } => "Scale",
                            Drag::Rotate { .. } => "Rotate",
                            Drag::Shear { .. } => "Shear",
                        }
                        .into(),
                    ));
                }
                let travel = ev.pos - start;
                match drag {
                    Drag::Move { .. } => {
                        let (mut dx, mut dy) = (travel.x, travel.y);
                        if ev.mods.shift {
                            if dx.abs() >= dy.abs() {
                                dy = 0.0;
                            } else {
                                dx = 0.0;
                            }
                        }
                        out.push(Action::Preview("transform.move".into(), json!({"dx": dx, "dy": dy})));
                    }
                    Drag::Scale { handle, from, spread_size, about_origin, shift, .. } => {
                        let (w, h) = scaled_size(from, handle, travel.x, travel.y, shift || ev.mods.shift, about_origin || ev.mods.alt, cx.tol(MIN_PX));
                        let (ratio_x, ratio_y) = (w / from.width().max(1e-9), h / from.height().max(1e-9));
                        let fixed = if about_origin || ev.mods.alt { self.origin } else { OPPOSITE_REF[handle] };
                        out.push(Action::Preview(
                            "transform.set".into(),
                            json!({"width": spread_size.0 * ratio_x, "height": spread_size.1 * ratio_y, "ref": fixed}),
                        ));
                    }
                    Drag::Rotate { start, pivot } => {
                        let mut a = angle_of(pivot, ev.pos) - angle_of(pivot, start);
                        if ev.mods.shift {
                            a = (a / 15.0).round() * 15.0;
                        }
                        out.push(Action::Preview("transform.rotate".into(), json!({"angle": a, "ref": self.origin})));
                    }
                    Drag::Shear { handle, from, .. } => {
                        // Along the horizontal sides the pointer's sideways travel shears; along the vertical sides, its vertical travel.
                        let horizontal = matches!(handle, 1 | 5);
                        let span = if horizontal { from.height().max(1.0) } else { from.width().max(1.0) };
                        let amount = if horizontal { travel.x } else { -travel.y };
                        let sign = if matches!(handle, 1 | 7) { -1.0 } else { 1.0 };
                        let a = (sign * amount / span).atan().to_degrees().clamp(-85.0, 85.0);
                        out.push(Action::Preview("transform.shear".into(), json!({"angle": a, "ref": self.origin})));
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
        let mut out = vec![Overlay::Path { path: Shape::to_path(&t.canvas, 0.1), color: [0, 0, 0], dashed: false }];
        out.extend(handle_points(t.canvas).iter().map(|h| Overlay::Path { path: Shape::to_path(&Rect::new(h.x - tol, h.y - tol, h.x + tol, h.y + tol), 0.1), color: [0, 0, 0], dashed: false }));
        // The origin: a cross.
        let o = self.pivot(&t);
        let r = cx.tol(6.0);
        out.push(Overlay::Line { a: Point::new(o.x - r, o.y), b: Point::new(o.x + r, o.y), color: [0, 0, 0], dashed: false });
        out.push(Overlay::Line { a: Point::new(o.x, o.y - r), b: Point::new(o.x, o.y + r), color: [0, 0, 0], dashed: false });
        out
    }

    fn cursor(&self, cx: &ToolContext, p: Point, m: Mods) -> Cursor {
        let Some(t) = target(cx) else { return Cursor::Arrow };
        match handle_at(t.canvas, p, cx.tol(HANDLE_PX)) {
            Some(1 | 5) if m.ctrl => Cursor::ResizeH,
            Some(3 | 7) if m.ctrl => Cursor::ResizeV,
            Some(0 | 4) => Cursor::ResizeNwSe,
            Some(2 | 6) => Cursor::ResizeNeSw,
            Some(1 | 5) => Cursor::ResizeV,
            Some(_) => Cursor::ResizeH,
            None if t.canvas.contains(p) => Cursor::Move,
            None => {
                let o = Rect::new(t.canvas.x0 - cx.tol(ROTATE_PX), t.canvas.y0 - cx.tol(ROTATE_PX), t.canvas.x1 + cx.tol(ROTATE_PX), t.canvas.y1 + cx.tol(ROTATE_PX));
                if o.contains(p) { Cursor::Rotate } else { Cursor::Arrow }
            }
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
    fn a_corner_handle_changes_both_sides_and_a_side_handle_one() {
        let from = Rect::new(0.0, 0.0, 100.0, 50.0);
        assert_eq!(scaled_size(from, 4, 20.0, 10.0, false, false, 1.0), (120.0, 60.0));
        assert_eq!(scaled_size(from, 3, 20.0, 99.0, false, false, 1.0), (120.0, 50.0));
        assert_eq!(scaled_size(from, 0, -20.0, -10.0, false, false, 1.0), (120.0, 60.0), "a top-left drag outward grows the box");
    }

    #[test]
    fn shift_keeps_the_proportions_and_alt_grows_both_sides() {
        let from = Rect::new(0.0, 0.0, 100.0, 50.0);
        let (w, h) = scaled_size(from, 4, 40.0, 3.0, true, false, 1.0);
        assert!((w / h - 2.0).abs() < 1e-9 && w >= 140.0 - 1e-9, "{w} x {h}");
        let (w, _) = scaled_size(from, 3, 10.0, 0.0, false, true, 1.0);
        assert_eq!(w, 120.0, "about the origin the change counts twice");
        let (w, h) = scaled_size(from, 4, -500.0, -500.0, false, false, 4.0);
        assert!(w >= 4.0 && h >= 4.0, "never collapses: {w} x {h}");
    }

    #[test]
    fn handles_map_to_the_reference_grid_opposites() {
        for h in 0..8 {
            let (a, b) = (REF_OF_HANDLE[h], OPPOSITE_REF[h]);
            assert_eq!(a + b, 8, "handle {h}: the grid is symmetric about the middle");
        }
        let r = Rect::new(10.0, 20.0, 110.0, 70.0);
        assert_eq!(ref_point(r, 0), Point::new(10.0, 20.0));
        assert_eq!(ref_point(r, 4), Point::new(60.0, 45.0));
        assert_eq!(ref_point(r, 8), Point::new(110.0, 70.0));
    }

    #[test]
    fn rotation_angle_is_counter_clockwise_on_screen() {
        let c = Point::new(0.0, 0.0);
        assert!((angle_of(c, Point::new(1.0, 0.0))).abs() < 1e-9);
        assert!((angle_of(c, Point::new(0.0, -1.0)) - 90.0).abs() < 1e-9, "up on screen is +90");
    }
}
