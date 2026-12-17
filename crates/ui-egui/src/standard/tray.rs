//! Side trays: a panel at the side of a workspace that collapses on its own and reopens from a rail. When a tray
//! collapses its space goes to the central workspace. The open state is part of `StandardPanels`, saved with the
//! preferences, so the window comes back the way the author left it.

use egui::{Align2, FontId, Sense, Ui, vec2};

use super::{StandardPanels, skin};
use crate::DesignApp;

pub struct Spec {
    pub id: &'static str,
    pub label: &'static str,
    pub glyph: &'static str,
    pub right: bool,
    pub width: f32,
    /// `Some((min, max))` makes the tray resizable between those widths; `None` fixes it at `width`.
    pub range: Option<(f32, f32)>,
    pub margin: egui::Margin,
    /// The tray draws its own panel card; the strip is only the collapse control.
    pub open: fn(&StandardPanels) -> bool,
    pub set: fn(&mut StandardPanels, bool),
}

fn tr(app: &DesignApp, s: &str) -> String {
    crate::i18n::tr(&app.ui.language, s).to_string()
}

/// Shows the tray, or its rail when collapsed. `body` draws the tray's contents under the strip that holds the
/// collapse control.
pub fn show(app: &mut DesignApp, ui: &mut Ui, spec: &Spec, body: impl FnOnce(&mut DesignApp, &mut Ui)) {
    let open = (spec.open)(&app.ui.standard.panels);
    let frame = egui::Frame::NONE.fill(skin::BG);
    if !open {
        let panel = if spec.right { egui::Panel::right(format!("{}_rail", spec.id)) } else { egui::Panel::left(format!("{}_rail", spec.id)) };
        panel.exact_size(36.0).resizable(false).frame(frame.inner_margin(egui::Margin::symmetric(3, 10))).show(ui, |ui| {
            let tip = format!("{} {}", tr(app, "Show"), tr(app, spec.label));
            let (r, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
            ui.painter().rect(r, 6.0, if resp.hovered() { skin::CARD_HI } else { skin::CARD }, egui::Stroke::new(1.0, skin::BORDER), egui::StrokeKind::Inside);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, if spec.right { "‹" } else { "›" }, FontId::proportional(18.0), skin::TEXT);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tip));
            if resp.clone().on_hover_text(&tip).clicked() {
                (spec.set)(&mut app.ui.standard.panels, true);
            }
            ui.add_space(8.0);
            ui.vertical_centered(|ui| ui.label(egui::RichText::new(spec.glyph).size(18.0).color(skin::WEAK)));
        });
        return;
    }
    let panel = if spec.right { egui::Panel::right(spec.id) } else { egui::Panel::left(spec.id) };
    let panel = match spec.range {
        Some((lo, hi)) => panel.default_size(spec.width).size_range(lo..=hi),
        None => panel.exact_size(spec.width).resizable(false),
    };
    panel.frame(frame.inner_margin(spec.margin)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let tip = format!("{} {}", tr(app, "Hide"), tr(app, spec.label));
            ui.label(egui::RichText::new(tr(app, spec.label)).size(11.5).color(skin::WEAK));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (r, resp) = ui.allocate_exact_size(vec2(26.0, 20.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, 4.0, skin::CARD_HI);
                }
                ui.painter().text(r.center(), Align2::CENTER_CENTER, if spec.right { "›" } else { "‹" }, FontId::proportional(16.0), skin::TEXT);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tip));
                if resp.on_hover_text(&tip).clicked() {
                    (spec.set)(&mut app.ui.standard.panels, false);
                }
            });
        });
        body(app, ui);
    });
}
