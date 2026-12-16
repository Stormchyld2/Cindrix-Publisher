//! Standard Mode's Properties panel (mockup `03-Design.png`): what the author can do with the selected picture or
//! object, in plain sections: Image, Placement (text wrap), Transform, Crop, Mask / Gradient Fade, Color Adjustments,
//! Blend & Opacity. A text frame gets Text Frame, Placement and Transform. Every control runs a registered command
//! (`transform.set`, `transform.flip`, `object.textWrap`, `object.fit`, `image.crop`, `object.effects`,
//! `object.opacity`, `object.imageAdjust`, `object.textFrameOptions`), so the CLI and MCP do the same and each change is
//! one undo step. The panel keeps no document state of its own: the controls show what the document holds. Wrapped
//! text recomposes in the engine as soon as the command runs.

use egui::{Color32, DragValue, RichText, Ui, vec2};
use serde_json::{Value, json};

use super::{skin, tr};
use crate::DesignApp;

/// Text wrap choices: label, `object.textWrap` mode.
const WRAPS: [(&str, &str); 5] = [
    ("No wrap", "none"),
    ("Around shape", "boundingBox"),
    ("Follow contour", "contour"),
    ("Top and bottom", "jumpObject"),
    ("Next column", "jumpToNextColumn"),
];

const BLENDS: [(&str, &str); 8] = [
    ("Normal", "normal"),
    ("Multiply", "multiply"),
    ("Screen", "screen"),
    ("Overlay", "overlay"),
    ("Soft light", "softLight"),
    ("Hard light", "hardLight"),
    ("Darken", "darken"),
    ("Lighten", "lighten"),
];

/// What is selected, read from the document.
struct Sel {
    id: u64,
    picture: bool,
    text: bool,
    name: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    wrap: usize,
    wrap_offset: f64,
    opacity: f64,
    blend: usize,
    fade: Option<(f32, f64)>,
    fade_on: bool,
    pixels: Option<(f64, f64)>,
    cropped: bool,
}

fn read(app: &DesignApp) -> Option<Sel> {
    let st = app.session.active()?;
    let [id] = st.selection.items.as_slice() else { return None };
    let it = st.doc.item(*id)?;
    let info = crate::panels::sel_info(app)?;
    let g = it.graphic();
    let wrap_mode = match &it.wrap.mode {
        designcraft_doc::WrapMode::None => 0,
        designcraft_doc::WrapMode::BoundingBox => 1,
        designcraft_doc::WrapMode::Contour => 2,
        designcraft_doc::WrapMode::JumpObject => 3,
        designcraft_doc::WrapMode::JumpToNextColumn => 4,
    };
    let blend_name = format!("{:?}", it.blend).to_lowercase().replace('_', "");
    let blend = BLENDS.iter().position(|(_, v)| v.to_lowercase() == blend_name).unwrap_or(0);
    let gf = &it.effects.gradient_feather;
    Some(Sel {
        id: id.0,
        picture: g.is_some(),
        text: it.text_frame().is_some(),
        name: [it.name.clone(), it.label.clone(), g.and_then(|g| st.doc.assets.get(&g.asset)).map(|a| a.name.clone()).unwrap_or_default()]
            .into_iter()
            .find(|n| !n.is_empty())
            .unwrap_or_else(|| if g.is_some() { "Picture".into() } else { "Object".into() }),
        x: info.page_rect.x0,
        y: info.page_rect.y0,
        w: info.object_size.0,
        h: info.object_size.1,
        wrap: wrap_mode,
        wrap_offset: it.wrap.offsets[0],
        opacity: f64::from(it.opacity),
        blend,
        fade: gf.on.then_some((gf.end, gf.angle)),
        fade_on: gf.on,
        pixels: g.map(|g| g.size),
        cropped: g.is_some_and(|g| g.crop.iter().any(|c| c.abs() > 0.01)),
    })
}

fn units(app: &DesignApp) -> designcraft_geom::Unit {
    use designcraft_geom::Unit;
    match app.session.active().map_or(Unit::Picas, |s| s.doc.settings.horizontal_units) {
        Unit::Picas => Unit::Points,
        u => u,
    }
}

/// A numeric field in the document's unit that runs `commit(value in points)` when an edit ends.
fn length(ui: &mut Ui, label: &str, pt: f64, unit: designcraft_geom::Unit) -> Option<f64> {
    ui.label(RichText::new(label).size(13.0).color(skin::WEAK));
    let mut v = unit.from_pt(pt);
    let r = ui.add(DragValue::new(&mut v).speed(0.25).max_decimals(2).suffix(format!(" {}", unit.suffix())));
    (r.drag_stopped() || (r.changed() && !r.dragged() && r.lost_focus())).then(|| unit.to_pt(v))
}

fn field(ui: &mut Ui, label: &str, v: f64, suffix: &str, speed: f64) -> Option<f64> {
    ui.label(RichText::new(label).size(13.0).color(skin::WEAK));
    // A rotation of -0.0 would print as "-0°".
    let mut v = if v.abs() < 0.05 { 0.0 } else { v };
    let r = ui.add(DragValue::new(&mut v).speed(speed).max_decimals(1).suffix(suffix));
    (r.drag_stopped() || (r.changed() && !r.dragged() && r.lost_focus())).then_some(v)
}

/// The selection is an object anchored in the text: it moves with its paragraph.
fn anchored_section(app: &mut DesignApp, ui: &mut Ui) {
    skin::section(ui, "p_anchor", &tr(app, "Anchored to text"), true, |ui| {
        ui.label(RichText::new(tr(app, "This picture moves with the paragraph it belongs to.")).size(12.5).color(skin::WEAK));
        ui.horizontal_wrapped(|ui| {
            for (label, pos) in [("Above the line", "aboveLine"), ("In the line", "inline")] {
                if ui.button(tr(app, label)).clicked() {
                    let _ = app.run("anchored.options", json!({"position": pos}));
                }
            }
            if ui.button(tr(app, "Release to page")).on_hover_text(tr(app, "Put it back on the page where it is now")).clicked() {
                let _ = app.run("anchored.release", json!({}));
            }
        });
    });
}

/// Placement of the selected table, its header, and the usual row and column changes.
fn table_section(app: &mut DesignApp, ui: &mut Ui) {
    let Ok(g) = app.run("table.get", json!({"cells": false})) else { return };
    let kind = g["options"]["placement"]["kind"].as_str().unwrap_or("fitColumn").to_string();
    let repeat = g["options"]["repeatHeader"].as_bool().unwrap_or(true);
    let header = g["headerRows"].as_u64().unwrap_or(0) as f64;
    skin::section(ui, "p_table", &tr(app, "Table"), true, |ui| {
        ui.label(RichText::new(tr(app, "Placement")).size(13.0).color(skin::WEAK));
        let cur = TABLE_PLACEMENTS.iter().position(|(_, k)| *k == kind).unwrap_or(0);
        let items: Vec<String> = TABLE_PLACEMENTS.iter().map(|(l, _)| tr(app, l)).collect();
        let now = skin::pick(ui, "p_table_place", &tr(app, "Table placement"), &items, cur);
        if now != cur {
            let _ = app.run("table.options", json!({"placement": {"kind": TABLE_PLACEMENTS[now].1}}));
        }
        let mut rep = repeat;
        let label = tr(app, "Repeat header rows on each page");
        if ui.checkbox(&mut rep, label).changed() {
            let _ = app.run("table.options", json!({"repeatHeader": rep}));
        }
        ui.horizontal(|ui| {
            if let Some(v) = field(ui, &tr(app, "Header rows"), header, "", 0.1) {
                let _ = app.run("table.options", json!({"headerRows": v.max(0.0).round() as u64}));
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (label, cmd, params) in TABLE_ACTIONS {
                if ui.button(tr(app, label)).clicked() {
                    let p: Value = serde_json::from_str(params).unwrap_or_default();
                    let _ = app.run(cmd, p);
                }
            }
        });
    });
}

/// Table placement choices: label, `table.options` placement kind.
const TABLE_PLACEMENTS: [(&str, &str); 3] = [("In the column", "fitColumn"), ("Across the columns", "spanColumns"), ("On its own page", "ownPage")];

/// Row and column buttons: label, command, parameters (the target is the selected cells).
const TABLE_ACTIONS: [(&str, &str, &str); 8] = [
    ("Row above", "table.insertRow", r#"{"where":"above"}"#),
    ("Row below", "table.insertRow", r#"{"where":"below"}"#),
    ("Column left", "table.insertColumn", r#"{"where":"left"}"#),
    ("Column right", "table.insertColumn", r#"{"where":"right"}"#),
    ("Delete row", "table.deleteRow", "{}"),
    ("Delete column", "table.deleteColumn", "{}"),
    ("Equal columns", "table.distributeColumns", "{}"),
    ("Make header", "table.convertRowsToHeader", "{}"),
];

pub(crate) fn show(app: &mut DesignApp, ui: &mut Ui) {
    if let Some(st) = app.session.active() {
        let in_table = st.selection.cells.is_some() || st.selection.text.as_ref().is_some_and(|t| t.cell.is_some());
        if st.selection.anchored.is_some() {
            anchored_section(app, ui);
            return;
        }
        if in_table {
            table_section(app, ui);
            return;
        }
    }
    let Some(sel) = read(app) else {
        page_properties(app, ui);
        return;
    };
    let unit = units(app);
    let ids = json!([sel.id]);
    if sel.picture {
        skin::section(ui, "p_image", &tr(app, "Image"), true, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(&sel.name).size(14.0).color(Color32::WHITE));
                    if let Some((w, h)) = sel.pixels {
                        ui.label(RichText::new(format!("{} × {} px", w.round(), h.round())).size(12.5).color(skin::WEAK));
                    }
                });
            });
            ui.horizontal(|ui| {
                if ui.button(tr(app, "Replace…")).clicked() {
                    let _ = app.run("app.placeDialog", json!({}));
                }
                if ui.button(tr(app, "Reset")).on_hover_text(tr(app, "Remove the transformation, crop and adjustments. The original image is never changed.")).clicked() {
                    for (cmd, p) in [("transform.clear", json!({"ids": ids})), ("image.crop", json!({"ids": ids, "reset": true})), ("object.imageAdjust", json!({"ids": ids, "reset": true}))] {
                        let _ = app.run(cmd, p);
                    }
                }
            });
        });
    } else if sel.text {
        skin::section(ui, "p_text", &tr(app, "Text frame"), true, |ui| text_frame(app, ui, &ids));
    }
    skin::section(ui, "p_place", &tr(app, "Placement"), true, |ui| {
        if sel.picture && ui.button(tr(app, "Anchor to text")).on_hover_text(tr(app, "The picture moves with the paragraph beside it when the text reflows")).clicked() {
            match app.run("publication.anchorArtwork", json!({"item": sel.id})) {
                Ok(_) => app.status(tr(app, "Picture anchored to its text")),
                Err(e) => app.status(&e),
            }
        }
        ui.label(RichText::new(tr(app, "Text wrap")).size(13.0).color(skin::WEAK));
        let items: Vec<String> = WRAPS.iter().map(|(l, _)| tr(app, l)).collect();
        let now = skin::pick(ui, "p_wrap", &tr(app, "Text wrap"), &items, sel.wrap);
        if now != sel.wrap {
            let _ = app.run("object.textWrap", json!({"ids": ids, "mode": WRAPS[now].1, "content": false}));
        }
        if sel.wrap != 0 && sel.wrap != 4 {
            ui.horizontal(|ui| {
                if let Some(v) = length(ui, &tr(app, "Gap from text"), sel.wrap_offset, unit) {
                    let _ = app.run("object.textWrap", json!({"ids": ids, "offset": v}));
                }
            });
        }
    });
    skin::section(ui, "p_xform", &tr(app, "Transform"), true, |ui| transform(app, ui, &sel, unit));
    if sel.picture {
        skin::section(ui, "p_crop", &tr(app, "Crop"), false, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (label, mode) in [("Fill frame", "fillProportionally"), ("Fit inside", "fitProportionally"), ("Stretch", "fitContentToFrame"), ("Center", "centerContent")] {
                    if ui.button(tr(app, label)).clicked() {
                        let _ = app.run("object.fit", json!({"ids": ids, "mode": mode}));
                    }
                }
            });
            ui.horizontal(|ui| {
                for (label, aspect) in [("Free", 0.0), ("1:1", 1.0), ("4:3", 4.0 / 3.0), ("3:4", 0.75), ("16:9", 16.0 / 9.0)] {
                    if ui.small_button(label).clicked() && aspect > 0.0 {
                        let _ = app.run("image.crop", json!({"ids": ids, "aspect": aspect}));
                    }
                }
            });
            ui.add_enabled_ui(sel.cropped, |ui| {
                if ui.button(tr(app, "Reset crop")).clicked() {
                    let _ = app.run("image.crop", json!({"ids": ids, "reset": true}));
                }
            });
        });
        skin::section(ui, "p_mask", &tr(app, "Mask / Gradient fade"), false, |ui| {
            let mut on = sel.fade_on;
            if ui.checkbox(&mut on, tr(app, "Fade the picture out")).changed() {
                let _ = app.run("object.effects", json!({"ids": ids, "effects": {"gradientFeather": {"on": on, "start": 1.0, "end": 0.0, "angle": sel.fade.map_or(90.0, |f| f.1)}}}));
            }
            if on {
                ui.horizontal(|ui| {
                    if let Some(v) = field(ui, &tr(app, "Direction"), sel.fade.map_or(90.0, |f| f.1), "°", 1.0) {
                        let _ = app.run("object.effects", json!({"ids": ids, "effects": {"gradientFeather": {"on": true, "angle": v}}}));
                    }
                });
            }
        });
        skin::section(ui, "p_color", &tr(app, "Color adjustments"), false, |ui| super::image_tools::show_adjustments(app, ui, false));
    }
    skin::section(ui, "p_blend", &tr(app, "Blend & opacity"), true, |ui| {
        let items: Vec<String> = BLENDS.iter().map(|(l, _)| tr(app, l)).collect();
        let now = skin::pick(ui, "p_blend", &tr(app, "Blend mode"), &items, sel.blend);
        if now != sel.blend {
            let _ = app.run("object.opacity", json!({"ids": ids, "opacity": sel.opacity, "blend": BLENDS[now].1}));
        }
        let mut pct = sel.opacity * 100.0;
        let r = ui.add(egui::Slider::new(&mut pct, 0.0..=100.0).suffix("%").text(tr(app, "Opacity")));
        if r.drag_stopped() || (r.changed() && !r.dragged()) {
            let _ = app.run("object.opacity", json!({"ids": ids, "opacity": pct / 100.0, "blend": BLENDS[sel.blend].1}));
        }
    });
}

fn transform(app: &mut DesignApp, ui: &mut Ui, sel: &Sel, unit: designcraft_geom::Unit) {
    let ids = json!([sel.id]);
    let info = app.session.execute("transform.info", &json!({"ids": ids})).ok();
    let get = |k: &str, d: f64| info.as_ref().and_then(|v| v.get(k)).and_then(Value::as_f64).unwrap_or(d);
    let lock_id = ui.make_persistent_id("p_lock");
    let mut lock = ui.data_mut(|d| *d.get_persisted_mut_or_insert_with(lock_id, || true));
    egui::Grid::new("p_xform_grid").num_columns(4).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
        let mut set = serde_json::Map::new();
        if let Some(v) = length(ui, "X", sel.x, unit) {
            set.insert("x".into(), json!(v));
        }
        if let Some(v) = length(ui, "Y", sel.y, unit) {
            set.insert("y".into(), json!(v));
        }
        ui.end_row();
        if let Some(v) = length(ui, "W", sel.w, unit) {
            set.insert("width".into(), json!(v));
            if lock && sel.w > 0.0 {
                set.insert("height".into(), json!(sel.h * v / sel.w));
            }
        }
        if let Some(v) = length(ui, "H", sel.h, unit) {
            set.insert("height".into(), json!(v));
            if lock && sel.h > 0.0 {
                set.insert("width".into(), json!(sel.w * v / sel.h));
            }
        }
        ui.end_row();
        if let Some(v) = field(ui, &tr(app, "Rotate"), get("rotation", 0.0), "°", 1.0) {
            set.insert("rotation".into(), json!(v));
        }
        if let Some(v) = field(ui, &tr(app, "Skew"), get("shear", 0.0), "°", 1.0) {
            set.insert("shear".into(), json!(v));
        }
        ui.end_row();
        if let Some(v) = field(ui, &tr(app, "Scale W"), get("scaleX", 100.0), "%", 1.0) {
            set.insert("scaleX".into(), json!(v));
            if lock {
                set.insert("scaleY".into(), json!(v));
            }
        }
        if let Some(v) = field(ui, &tr(app, "Scale H"), get("scaleY", 100.0), "%", 1.0) {
            set.insert("scaleY".into(), json!(v));
            if lock {
                set.insert("scaleX".into(), json!(v));
            }
        }
        ui.end_row();
        if !set.is_empty() {
            set.insert("ids".into(), json!([sel.id]));
            if let Err(e) = app.run("transform.set", Value::Object(set)) {
                app.status(&e);
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui.checkbox(&mut lock, tr(app, "Keep proportions")).changed() {
            ui.data_mut(|d| d.insert_persisted(lock_id, lock));
        }
        for (label, cmd, p) in [
            ("Flip ↔", "transform.flip", json!({"axis": "horizontal", "ids": ids})),
            ("Flip ↕", "transform.flip", json!({"axis": "vertical", "ids": ids})),
            ("Rotate 90°", "transform.rotate", json!({"angle": -90, "ids": ids})),
            ("Straighten", "transform.clear", json!({"ids": ids})),
        ] {
            if ui.button(tr(app, label)).clicked() {
                let _ = app.run(cmd, p);
            }
        }
        if ui.button(tr(app, "Free transform")).on_hover_text("Ctrl+T").clicked() {
            let _ = app.run("tool.select", json!({"tool": "freeTransform"}));
        }
    });
}

fn text_frame(app: &mut DesignApp, ui: &mut Ui, ids: &Value) {
    let (cols, gutter) = app
        .session
        .active()
        .and_then(|st| {
            let [id] = st.selection.items.as_slice() else { return None };
            let tf = st.doc.item(*id)?.text_frame()?;
            Some((f64::from(tf.options.columns), tf.options.gutter))
        })
        .unwrap_or((1.0, 12.0));
    ui.horizontal(|ui| {
        if let Some(v) = field(ui, &tr(app, "Columns"), cols, "", 0.1) {
            let _ = app.run("object.textFrameOptions", json!({"ids": ids, "columns": v.round().max(1.0)}));
        }
        if let Some(v) = field(ui, &tr(app, "Gutter"), gutter, " pt", 0.5) {
            let _ = app.run("object.textFrameOptions", json!({"ids": ids, "gutter": v.max(0.0)}));
        }
    });
}

/// Nothing selected: the page's own setup, with the quick way to start designing.
fn page_properties(app: &mut DesignApp, ui: &mut Ui) {
    skin::section(ui, "p_page", &tr(app, "Page"), true, |ui| {
        ui.label(RichText::new(tr(app, "Select a picture, text frame or shape to see its properties.")).size(13.0).color(skin::WEAK));
        let size = app.session.active().and_then(|st| st.doc.pages().next().map(|(_, _, p)| (p.width, p.height)));
        if let Some((w, h)) = size {
            let u = units(app);
            ui.label(format!("{:.2} × {:.2} {}", u.from_pt(w), u.from_pt(h), u.suffix()));
        }
    });
}

#[cfg(test)]
mod tests {
    /// Every command the panel runs is registered, so the panel cannot do anything the CLI and MCP cannot.
    #[test]
    fn every_command_the_panel_runs_is_registered() {
        let known: Vec<_> = designcraft_engine::cmd::command_specs().iter().map(|s| s.id).collect();
        let src = include_str!("properties.rs");
        // Every string literal that names a command of the families the panel uses.
        let used: std::collections::BTreeSet<&str> = src
            .split('"')
            .filter(|c| ["transform.", "image.", "object.", "table.", "anchored.", "publication.", "tool."].iter().any(|f| c.starts_with(f)))
            .filter(|c| c.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '.') && !c.ends_with('.'))
            .collect();
        assert!(used.len() >= 12, "found only {used:?}");
        for c in used {
            assert!(known.contains(&c) || crate::menus::UI_COMMANDS.iter().any(|u| u.0 == c), "{c} is not a registered command");
        }
    }
}
