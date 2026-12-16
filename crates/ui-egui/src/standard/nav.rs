//! The Cindrix navigation bar, as in every approved mockup: logo, the four workspaces, help, settings and the account
//! mark, plus Expert Mode. It runs the same commands the old tab buttons did.

use egui::{Align, Align2, FontId, Layout, Rect, Sense, Stroke, Ui, vec2};
use serde_json::json;

use super::{Workspace, skin};
use crate::DesignApp;

const TABS: [(Workspace, &str, &str); 4] = [
    (Workspace::Dashboard, "Dashboard", "▦"),
    (Workspace::Assembly, "Assembly", "📖"),
    (Workspace::Design, "Design", "✎"),
    (Workspace::Publish, "Publishing", "≋"),
];

fn tr(app: &DesignApp, s: &str) -> String {
    crate::i18n::tr(&app.ui.language, s).to_string()
}

/// The navigation bar. `expert_button` adds the Expert Mode switch (the Design mockup has it; others keep it in Settings).
pub fn show(app: &mut DesignApp, ui: &mut Ui, expert_button: bool) {
    let current = app.ui.standard.workspace;
    egui::Panel::top("cindrix_nav").exact_size(66.0).frame(egui::Frame::NONE.fill(skin::NAV).inner_margin(egui::Margin::symmetric(14, 0))).show(ui, |ui| {
        let full = ui.max_rect();
        // Logo at the left.
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(full.min + vec2(0.0, 9.0), vec2(300.0, 48.0))), |ui| skin::logo(ui, 46.0));
        // Tabs centred on the bar.
        let tab_w = [150.0, 150.0, 130.0, 165.0];
        let total: f32 = tab_w.iter().sum::<f32>() + 8.0 * 3.0;
        let mut x = full.center().x - total / 2.0 + 20.0;
        for ((ws, label, glyph), w) in TABS.iter().zip(tab_w) {
            let r = Rect::from_min_size(egui::pos2(x, full.top() + 14.0), vec2(w, 40.0));
            x += w + 8.0;
            let resp = ui.interact(r, ui.scope_id().with(("nav", label)), Sense::click());
            let on = current == *ws;
            if on {
                ui.painter().rect(r, 7.0, skin::TAB_FILL, Stroke::new(1.0, skin::TAB_EDGE), egui::StrokeKind::Inside);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, 7.0, skin::CARD_HI);
            }
            ui.painter().text(r.left_center() + vec2(18.0, 0.0), Align2::LEFT_CENTER, glyph, FontId::proportional(19.0), if on { egui::Color32::WHITE } else { skin::WEAK });
            ui.painter().text(r.left_center() + vec2(46.0, 0.0), Align2::LEFT_CENTER, tr(app, label), FontId::proportional(16.0), skin::TEXT);
            if resp.clicked() {
                app.ui.standard.workspace = *ws;
            }
        }
        // Right-hand controls.
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_max(egui::pos2(full.right() - 330.0, full.top()), full.max)), |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon(ui, "👤", &tr(app, "Account")).clicked() {
                    app.status(crate::i18n::tr(&app.ui.language, "Cindrix Publisher works offline and needs no account."));
                }
                if icon(ui, "⚙", &tr(app, "Settings")).clicked() {
                    let _ = app.run("app.preferences", json!({}));
                }
                if icon(ui, "?", &tr(app, "Help")).clicked() {
                    let _ = app.run("help.about", json!({}));
                }
                if expert_button {
                    let label = tr(app, "Expert Mode");
                    if ui.add(egui::Button::new(egui::RichText::new(label).size(13.5)).fill(skin::CARD)).on_hover_text(tr(app, "Show every panel and tool. The same document stays open.")).clicked() {
                        let _ = app.run("app.expertMode", json!({}));
                    }
                }
            });
        });
    });
    ui.painter().hline(ui.max_rect().x_range(), ui.min_rect().top(), Stroke::NONE);
}

fn icon(ui: &mut Ui, glyph: &str, tip: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, 7.0, skin::CARD_HI);
    }
    ui.painter().text(r.center(), Align2::CENTER_CENTER, glyph, FontId::proportional(21.0), skin::TEXT);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    resp.on_hover_text(tip)
}
