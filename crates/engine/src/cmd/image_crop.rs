//! `image.crop`: crop a placed image, non-destructively. The frame is the crop window and the picture
//! sits behind it, so cropping moves the frame's edges over the picture and leaves the picture where it
//! is; widening the window again brings the cropped part back, and Reset opens it to the whole image.
//! The same command repositions the picture inside its window (`move`) and can hold the window to an
//! aspect ratio. The Crop tool previews and commits it as the pointer moves.

use designcraft_doc::Content;
use designcraft_geom::{Affine, Point, Rect, shapes};

use super::{CommandSpec, bad, cmd, has_selection, targets};
use crate::{Result, Session};
use serde_json::{Value, json};

const ID: &str = "image.crop";

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "image.crop",
        "Crop Image",
        ["Object", "Image"],
        None,
        "{ids?, rect?: [x0,y0,x1,y1] (the new window, spread coordinates; kept inside the image), aspect?: width/height (hold the window to it), move?: [dx,dy] (slide the picture inside its window, spread units), reset?: bool (open the window to the whole image)}. The image file is never changed.",
        has_selection,
        crop
    )]
}

fn pair(p: &Value, key: &str) -> Result<Option<[f64; 2]>> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(a)) if a.len() == 2 && a.iter().all(|v| v.as_f64().is_some_and(f64::is_finite)) => Ok(Some([a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0)])),
        Some(_) => Err(bad(ID, format!("`{key}` must be [x, y] numbers"))),
    }
}

fn rect_param(p: &Value) -> Result<Option<Rect>> {
    match p.get("rect") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(a)) if a.len() == 4 && a.iter().all(|v| v.as_f64().is_some_and(f64::is_finite)) => {
            let n: Vec<f64> = a.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect();
            Ok(Some(Rect::new(n[0].min(n[2]), n[1].min(n[3]), n[0].max(n[2]), n[1].max(n[3]))))
        }
        Some(_) => Err(bad(ID, "`rect` must be [x0, y0, x1, y1] numbers")),
    }
}

/// Smallest window a crop leaves, in points.
const MIN_SIDE: f64 = 1.0;

/// `window` held to `aspect` (width / height): the largest such rectangle inside it, about its centre.
fn with_aspect(window: Rect, aspect: f64) -> Rect {
    let (w, h) = (window.width(), window.height());
    let (nw, nh) = if w / h > aspect { (h * aspect, h) } else { (w, w / aspect) };
    let (cx, cy) = ((window.x0 + window.x1) / 2.0, (window.y0 + window.y1) / 2.0);
    Rect::new(cx - nw / 2.0, cy - nh / 2.0, cx + nw / 2.0, cy + nh / 2.0)
}

fn crop(s: &mut Session, p: &Value) -> Result<Value> {
    let ids = targets(s, p)?;
    let (window, slide, aspect) = (rect_param(p)?, pair(p, "move")?, p.get("aspect").and_then(Value::as_f64));
    let reset = p.get("reset").and_then(Value::as_bool).unwrap_or(false);
    if let Some(a) = aspect.filter(|a| !a.is_finite() || *a <= 0.0 || *a > 100.0 || *a < 0.01) {
        return Err(bad(ID, format!("`aspect` {a} is not a usable width/height ratio")));
    }
    if window.is_none() && slide.is_none() && aspect.is_none() && !reset {
        return Err(bad(ID, "give `rect`, `aspect`, `move` or `reset`"));
    }
    let doc = &s.doc()?.doc;
    let graphics: Vec<_> = ids
        .into_iter()
        .filter(|id| doc.item(*id).is_some_and(|it| !it.locked && matches!(it.content, Content::Graphic(_))))
        .collect();
    if graphics.is_empty() {
        return Err(bad(ID, "select an unlocked image frame"));
    }
    s.edit(|d, _| {
        let mut changed = 0;
        for id in &graphics {
            let Some(it) = d.item_mut(*id) else { continue };
            let Some(to_inner) = Some(it.xf).filter(|x| x.determinant().abs() > 1e-12).map(Affine::inverse) else { continue };
            let frame = it.inner_bounds();
            let Content::Graphic(g) = &mut it.content else { continue };
            let image = g.xf.transform_rect_bbox(Rect::new(0.0, 0.0, g.size.0, g.size.1));
            if image.width() < MIN_SIDE || image.height() < MIN_SIDE {
                continue;
            }
            let before = (frame, g.xf);
            if let Some([dx, dy]) = slide {
                let (a, b) = (to_inner * Point::new(0.0, 0.0), to_inner * Point::new(dx, dy));
                // The picture keeps covering the window it already covers: a slide stops at the edge.
                let reach = |lo: f64, hi: f64, f_lo: f64, f_hi: f64, d: f64| if hi - lo >= f_hi - f_lo { d.clamp(f_hi - hi, f_lo - lo) } else { d };
                let (mx, my) = (reach(image.x0, image.x1, frame.x0, frame.x1, b.x - a.x), reach(image.y0, image.y1, frame.y0, frame.y1, b.y - a.y));
                g.xf = Affine::translate((mx, my)) * g.xf;
            }
            // The window after this call, in the frame's own space, then inside the picture.
            let mut next = if reset { image } else { frame };
            if let Some(w) = window {
                next = to_inner.transform_rect_bbox(w);
            }
            // After a slide the picture is where it now is; the window can only show picture.
            let image_now = g.xf.transform_rect_bbox(Rect::new(0.0, 0.0, g.size.0, g.size.1));
            next = next.intersect(image_now);
            if let Some(a) = aspect {
                next = with_aspect(next, a);
            }
            if next.width() < MIN_SIDE || next.height() < MIN_SIDE {
                return Err(bad(ID, "the crop would leave less than a point of picture"));
            }
            let moved = (next, g.xf) != (before.0, before.1);
            it.path = shapes::rectangle(next);
            it.shape = designcraft_doc::Shape::Rectangle;
            if moved {
                changed += 1;
            }
        }
        Ok(json!({"changed": changed}))
    })
}
