//! `object.imageAdjust`: a placed image's non-destructive adjustments (exposure, brightness and
//! contrast, levels, tone curve, colour balance, hue and saturation, grayscale). The settings live on
//! the graphic (`Graphic.adjust`); the asset's pixels are never changed, and the canvas and the PDF
//! export both apply them from there, so switching them off or resetting brings the original back.

use designcraft_color::image_adjust::ImageAdjust;
use designcraft_doc::Content;

use super::{CommandSpec, bad, cmd, has_selection, targets};
use crate::{Result, Session};
use serde_json::{Value, json};

const ID: &str = "object.imageAdjust";

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "object.imageAdjust",
        "Image Adjustments",
        ["Object", "Image"],
        None,
        "{ids?, reset?: bool (remove every adjustment), enabled?: bool (switch them off or on, keeping the values), exposure?: -5..5 (stops), brightness?, contrast?: -100..100, levels?: {inBlack, inWhite, gamma, outBlack, outWhite}, curve?: [[x,y]…] (0..1; [] straightens it), colorBalance?: {shadows, midtones, highlights: [r,g,b] -100..100}, hue?: -180..180, saturation?: -100..100, grayscale?: bool}. Only the settings named change; the original image is never altered.",
        has_selection,
        adjust
    )]
}

fn number(p: &Value, key: &str, lo: f64, hi: f64) -> Result<Option<f64>> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => match v.as_f64().filter(|n| n.is_finite() && (lo..=hi).contains(n)) {
            Some(n) => Ok(Some(n)),
            None => Err(bad(ID, format!("`{key}` must be a number from {lo} to {hi}"))),
        },
    }
}

/// The settings the call names, laid over `base`, validated: a value out of range is an error, not a clamp.
fn apply_params(base: &ImageAdjust, p: &Value) -> Result<ImageAdjust> {
    let mut a = base.clone();
    if let Some(v) = number(p, "exposure", -5.0, 5.0)? {
        a.exposure = v;
    }
    if let Some(v) = number(p, "brightness", -100.0, 100.0)? {
        a.brightness = v;
    }
    if let Some(v) = number(p, "contrast", -100.0, 100.0)? {
        a.contrast = v;
    }
    if let Some(v) = number(p, "hue", -180.0, 180.0)? {
        a.hue = v;
    }
    if let Some(v) = number(p, "saturation", -100.0, 100.0)? {
        a.saturation = v;
    }
    if let Some(v) = p.get("grayscale") {
        a.grayscale = v.as_bool().ok_or_else(|| bad(ID, "`grayscale` must be true or false"))?;
    }
    if let Some(v) = p.get("enabled") {
        a.enabled = v.as_bool().ok_or_else(|| bad(ID, "`enabled` must be true or false"))?;
    }
    if let Some(v) = p.get("levels").filter(|v| !v.is_null()) {
        let mut merged = serde_json::to_value(a.levels).map_err(|e| bad(ID, e.to_string()))?;
        if let (Some(m), Some(n)) = (merged.as_object_mut(), v.as_object()) {
            m.extend(n.clone());
        } else {
            return Err(bad(ID, "`levels` must be an object"));
        }
        a.levels = serde_json::from_value(merged).map_err(|e| bad(ID, format!("bad `levels`: {e}")))?;
        let l = a.levels;
        let ok = [l.in_black, l.in_white, l.out_black, l.out_white].iter().all(|v| (0.0..=1.0).contains(v)) && l.in_black < l.in_white && l.gamma.is_finite() && (0.1..=10.0).contains(&l.gamma);
        if !ok {
            return Err(bad(ID, "`levels`: black and white points are 0..1 with the black below the white, and gamma is 0.1..10"));
        }
    }
    if let Some(v) = p.get("curve") {
        let points: Vec<(f64, f64)> = serde_json::from_value(v.clone()).map_err(|_| bad(ID, "`curve` must be a list of [x, y] pairs"))?;
        if !points.iter().all(|(x, y)| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y)) {
            return Err(bad(ID, "`curve` points must lie in 0..1"));
        }
        a.curve = points;
    }
    if let Some(v) = p.get("colorBalance").filter(|v| !v.is_null()) {
        let mut merged = serde_json::to_value(a.color_balance).map_err(|e| bad(ID, e.to_string()))?;
        if let (Some(m), Some(n)) = (merged.as_object_mut(), v.as_object()) {
            m.extend(n.clone());
        } else {
            return Err(bad(ID, "`colorBalance` must be an object"));
        }
        a.color_balance = serde_json::from_value(merged).map_err(|e| bad(ID, format!("bad `colorBalance`: {e}")))?;
        let b = a.color_balance;
        if ![b.shadows, b.midtones, b.highlights].iter().flatten().all(|v| v.is_finite() && (-100.0..=100.0).contains(v)) {
            return Err(bad(ID, "`colorBalance` values are -100..100"));
        }
    }
    Ok(a)
}

fn adjust(s: &mut Session, p: &Value) -> Result<Value> {
    let ids = targets(s, p)?;
    let reset = p.get("reset").and_then(Value::as_bool).unwrap_or(false);
    // Validate against a blank set first, so a bad call fails before anything changes.
    apply_params(&ImageAdjust::default(), p)?;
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
            let Content::Graphic(g) = &mut it.content else { continue };
            let next = if reset {
                None
            } else {
                // Validated above; a call that changes nothing about a neutral graphic leaves it without settings.
                let merged = apply_params(g.adjust.as_deref().unwrap_or(&ImageAdjust::default()), p)?;
                (merged != ImageAdjust::default()).then(|| Box::new(merged))
            };
            if g.adjust != next {
                g.adjust = next;
                changed += 1;
            }
        }
        Ok(json!({"changed": changed, "images": graphics.len()}))
    })
}
