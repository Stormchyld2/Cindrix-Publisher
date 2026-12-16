//! Standard Mode's picture controls: replace, reset, flip and rotate, and the adjustments (exposure, brightness,
//! contrast, saturation, hue, grayscale). Every control runs a registered command (`object.imageAdjust`,
//! `transform.*`, `image.crop`, `app.placeDialog`), so the same edits are available from the CLI and MCP, and each
//! change is one undo step. The panel keeps no state of its own: the sliders show what the document holds.

use egui::{RichText, Ui};
use serde_json::{Value, json};

use crate::DesignApp;

/// The adjustment sliders: label, command key, range.
const SLIDERS: &[(&str, &str, f64, f64)] = &[
    ("Exposure", "exposure", -3.0, 3.0),
    ("Brightness", "brightness", -100.0, 100.0),
    ("Contrast", "contrast", -100.0, 100.0),
    ("Saturation", "saturation", -100.0, 100.0),
    ("Hue", "hue", -180.0, 180.0),
];

/// The placed picture of the one selected frame, with its current adjustments, when the selection is a single graphic.
fn selected_adjust(app: &DesignApp) -> Option<(u64, designcraft_color::image_adjust::ImageAdjust)> {
    let st = app.session.active()?;
    let [id] = st.selection.items.as_slice() else { return None };
    let it = st.doc.item(*id)?;
    let designcraft_doc::Content::Graphic(g) = &it.content else { return None };
    Some((id.0, g.adjust.as_deref().cloned().unwrap_or_default()))
}

fn value_of(a: &designcraft_color::image_adjust::ImageAdjust, key: &str) -> f64 {
    match key {
        "exposure" => a.exposure,
        "brightness" => a.brightness,
        "contrast" => a.contrast,
        "saturation" => a.saturation,
        _ => a.hue,
    }
}

/// The commands the quick buttons run, in order: label, command, parameters.
pub(crate) fn quick_actions() -> Vec<(&'static str, &'static str, Value)> {
    vec![
        ("Replace image…", "app.placeDialog", json!({})),
        ("Flip horizontal", "transform.flip", json!({"axis": "horizontal"})),
        ("Flip vertical", "transform.flip", json!({"axis": "vertical"})),
        ("Rotate 90°", "transform.rotate", json!({"angle": -90})),
        ("Reset transformation", "transform.clear", json!({})),
        ("Reset crop", "image.crop", json!({"reset": true})),
        ("Reset adjustments", "object.imageAdjust", json!({"reset": true})),
    ]
}

/// The Properties tab's picture buttons: replace, flip, rotate and the resets.
pub(crate) fn show_quick(app: &mut DesignApp, ui: &mut Ui) {
    let Some((id, _)) = selected_adjust(app) else {
        ui.label(RichText::new(super::tr(app, "Select a picture to replace, transform, crop or adjust it.")).weak());
        return;
    };
    ui.horizontal_wrapped(|ui| {
        for (label, cmd, params) in quick_actions() {
            let mut p = params;
            if cmd != "app.placeDialog" {
                p["ids"] = json!([id]);
            }
            if ui.small_button(super::tr(app, label)).clicked() {
                let _ = app.run(cmd, p);
            }
        }
    });
}

/// The adjustment sliders (the Adjustments tab). `framed` wraps them in a collapsing header.
pub(crate) fn show_adjustments(app: &mut DesignApp, ui: &mut Ui, framed: bool) {
    let Some((id, adjust)) = selected_adjust(app) else {
        if !framed {
            ui.label(RichText::new(super::tr(app, "Select a picture to adjust it.")).weak());
        }
        return;
    };
    ui.add_space(4.0);
    let body = |ui: &mut Ui, app: &mut DesignApp| {
        for (label, key, lo, hi) in SLIDERS {
            let mut v = value_of(&adjust, key);
            let r = ui.add(egui::Slider::new(&mut v, *lo..=*hi).text(super::tr(app, label)));
            // One undo step per drag: commit when it ends (or on a click or key press that changes the value).
            if r.drag_stopped() || (r.changed() && !r.dragged()) {
                let _ = app.run("object.imageAdjust", json!({"ids": [id], *key: v}));
            }
        }
        let mut grey = adjust.grayscale;
        if ui.checkbox(&mut grey, super::tr(app, "Black and white")).changed() {
            let _ = app.run("object.imageAdjust", json!({"ids": [id], "grayscale": grey}));
        }
    };
    if framed {
        let title = super::tr(app, "Adjustments");
        egui::CollapsingHeader::new(title).default_open(true).show(ui, |ui| body(ui, app));
    } else {
        body(ui, app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DesignApp, Services};
    use designcraft_engine::Session;

    const TINY_PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

    #[test]
    fn every_quick_action_is_a_registered_command() {
        let known: Vec<_> = designcraft_engine::cmd::command_specs().iter().map(|s| s.id).collect();
        let ui_known = crate::menus::UI_COMMANDS.iter().map(|c| c.0).collect::<Vec<_>>();
        for (label, cmd, _) in quick_actions() {
            assert!(known.contains(&cmd) || ui_known.contains(&cmd), "{label}: {cmd} is not a registered command");
        }
    }

    #[test]
    fn the_controls_edit_the_real_document_and_undo() {
        let mut app = DesignApp::new_for_panel_tests(Session::new(), Services::default());
        app.run("file.new", json!({"width": 300, "height": 300, "pages": 1})).unwrap();
        let placed = app
            .run("file.place", json!({"base64": TINY_PNG, "name": "a.png", "x": 20, "y": 20, "width": 100}))
            .unwrap();
        let id = placed["id"].as_u64().unwrap();
        app.run("selection.set", json!({"ids": [id]})).unwrap();
        assert_eq!(selected_adjust(&app).map(|(i, _)| i), Some(id));
        app.run("object.imageAdjust", json!({"ids": [id], "contrast": 25})).unwrap();
        assert_eq!(selected_adjust(&app).unwrap().1.contrast, 25.0);
        app.run("object.imageAdjust", json!({"ids": [id], "reset": true})).unwrap();
        assert!(selected_adjust(&app).unwrap().1.is_neutral());
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(selected_adjust(&app).unwrap().1.contrast, 25.0, "a reset is one undo step");
    }
}
