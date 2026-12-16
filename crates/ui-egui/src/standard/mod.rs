//! Standard Mode: a simplified author interface over the same session, document and command history as Expert Mode.
//!
//! Prototype scope (see `cindrix/ROADMAP.md`): the window structure only. Every control runs a registered command or
//! shows an existing panel, so the two modes edit one document, one undo history and one file. Nothing here keeps a
//! document of its own. Switching modes changes only how the window is laid out; the Expert Mode layout is untouched.

pub(crate) mod image_tools;
pub(crate) mod layers;

use designcraft_tools::tool_info;
use egui::{Align, Layout, RichText, Ui};
use serde_json::json;

use crate::{DesignApp, chrome, icons, panels, theme};

/// Which Standard Mode workspace is showing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Workspace {
    /// Manuscript structure: placing text, repagination, contents and numbering.
    Assembly,
    /// The page canvas with tools, Properties and Layers.
    #[default]
    Design,
    /// Checks and output.
    Publish,
}

/// Standard Mode's session-only state. It holds no document data.
#[derive(Clone, Copy, Debug, Default)]
pub struct StandardUi {
    /// Standard Mode is the window layout (Expert Mode when false, the default).
    pub mode: bool,
    /// The workspace showing.
    pub workspace: Workspace,
    /// The page thumbnail strip is hidden.
    pub thumbs_hidden: bool,
}

/// The tools the left toolbar offers: the DesignCraft tool and what the author sees it as. Each is a working tool of
/// the engine. Crop is its own tool (handles on the picture's window, drag inside to slide the picture); Direct Select
/// stays for editing paths and for selecting content inside a frame.
const TOOLS: &[(&str, &str)] = &[
    ("selection", "Select and Move"),
    ("crop", "Crop Image"),
    ("directSelection", "Direct Select"),
    ("freeTransform", "Free Transform (Ctrl+T)"),
    ("type", "Text"),
    ("rectangle", "Rectangle"),
    ("ellipse", "Ellipse"),
    ("line", "Line"),
    ("pen", "Pen"),
    ("gradientFeather", "Gradient Fade"),
    ("eyedropper", "Eyedropper"),
    ("hand", "Hand"),
    ("zoom", "Zoom"),
];

/// Lays out the whole window in Standard Mode (replacing the Expert Mode panels for this pass).
pub(crate) fn show(app: &mut DesignApp, ui: &mut Ui) {
    chrome::app_bar(app, ui);
    if app.session.active().is_none() {
        workspace_bar(app, ui, false);
        landing(app, ui);
        return;
    }
    workspace_bar(app, ui, true);
    let workspace = app.ui.standard.workspace;
    // Ctrl+T (Cmd+T on macOS) is Free Transform here, as in the creative tools Standard Mode follows. Expert Mode
    // keeps Ctrl+T for the Character panel, so the DesignCraft shortcut set is untouched.
    if workspace == Workspace::Design && !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.modifiers.command && !i.modifiers.shift && !i.modifiers.alt && i.key_pressed(egui::Key::T)) {
        let _ = app.run("tool.select", json!({"tool": "freeTransform"}));
    }
    if workspace == Workspace::Design {
        chrome::control_bar(app, ui);
    }
    chrome::status_bar(app, ui);
    let t = theme::Tokens::get(ui.ctx());
    match workspace {
        Workspace::Design => {
            toolbar(app, ui);
            right_panels(app, ui);
            if !app.ui.standard.thumbs_hidden {
                thumbnails(app, ui);
            }
        }
        Workspace::Assembly => assembly_panel(app, ui),
        Workspace::Publish => publish_panel(app, ui),
    }
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(t.pasteboard)).show(ui, |ui| app.canvas_area(ui, false));
}

fn tr(app: &DesignApp, text: &str) -> String {
    crate::i18n::tr(&app.ui.language, text).to_string()
}

/// The Assembly, Design and Publish tabs, and the switch back to Expert Mode.
fn workspace_bar(app: &mut DesignApp, ui: &mut Ui, enabled: bool) {
    let t = theme::Tokens::get(ui.ctx());
    egui::Panel::top("standard_workspaces").exact_size(34.0).frame(egui::Frame::NONE.fill(t.panel).inner_margin(egui::Margin::symmetric(8, 4))).show(ui, |ui| {
        ui.horizontal_centered(|ui| {
            for (w, label) in [(Workspace::Assembly, "Assembly"), (Workspace::Design, "Design"), (Workspace::Publish, "Publish")] {
                let on = enabled && app.ui.standard.workspace == w;
                let text = tr(app, label);
                if ui.add_enabled(enabled, egui::Button::new(RichText::new(text).strong()).selected(on)).clicked() {
                    app.ui.standard.workspace = w;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = tr(app, "Expert Mode");
                if ui.button(label).on_hover_text(tr(app, "Show every panel and tool. The same document stays open.")).clicked() {
                    let _ = app.run("app.expertMode", json!({}));
                }
                if enabled {
                    let label = if app.ui.standard.thumbs_hidden { "Show Pages" } else { "Hide Pages" };
                    if ui.button(tr(app, label)).clicked() {
                        app.ui.standard.thumbs_hidden = !app.ui.standard.thumbs_hidden;
                    }
                }
            });
        });
    });
}

/// The main landing page: new, open, recent, settings and Expert Mode.
fn landing(app: &mut DesignApp, ui: &mut Ui) {
    let t = theme::Tokens::get(ui.ctx());
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(t.pasteboard)).show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(48.0);
            ui.heading(RichText::new(tr(app, "Cindrix Publisher")).size(30.0));
            ui.label(tr(app, "Write the book. The pages follow."));
            ui.add_space(24.0);
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - 520.0).max(0.0) / 2.0);
                for (id, label) in [("app.newDocumentDialog", "New publication"), ("app.openDialog", "Open publication"), ("app.preferences", "Settings")] {
                    if ui.add_sized([160.0, 40.0], egui::Button::new(tr(app, label))).clicked() {
                        let _ = app.run(id, json!({}));
                    }
                }
            });
            ui.add_space(24.0);
            ui.label(RichText::new(tr(app, "Recent publications")).strong());
            let recent: Vec<String> = app.session.prefs.recent_files.iter().take(8).cloned().collect();
            if recent.is_empty() {
                ui.label(RichText::new(tr(app, "Nothing opened yet.")).weak());
            }
            for (at, path) in recent.iter().enumerate() {
                let name = std::path::Path::new(path).file_name().map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
                if ui.link(name).on_hover_text(path).clicked() {
                    let _ = app.run("app.openRecent", json!({"index": at}));
                }
            }
            ui.add_space(24.0);
            if ui.button(tr(app, "Open Expert Mode")).clicked() {
                let _ = app.run("app.expertMode", json!({}));
            }
        });
    });
}

/// The vertical left toolbar: familiar tools, then the image and table placement commands.
fn toolbar(app: &mut DesignApp, ui: &mut Ui) {
    let t = theme::Tokens::get(ui.ctx());
    egui::Panel::left("standard_toolbar").exact_size(44.0).frame(egui::Frame::NONE.fill(t.panel).inner_margin(egui::Margin::symmetric(4, 6))).show(ui, |ui| {
        ui.vertical_centered(|ui| {
            let current = app.session.tool_id().to_owned();
            for (id, label) in TOOLS {
                let Some(info) = tool_info(id) else { continue };
                let tip = format!("{}{}", tr(app, label), info.shortcut.map(|s| format!(" ({s})")).unwrap_or_default());
                if icons::button(ui, info.icon, 28.0, current == *id, &tip).clicked() {
                    let _ = app.run("tool.select", json!({"tool": id}));
                }
            }
            ui.separator();
            if icons::button(ui, "panel-links", 28.0, false, &tr(app, "Place image or manuscript…")).clicked() {
                let _ = app.run("app.placeDialog", json!({}));
            }
            if icons::button(ui, "panel-table", 28.0, false, &tr(app, "Insert table…")).clicked() {
                let _ = app.run("table.insert", json!({}));
            }
        });
    });
}

/// Properties (responds to the selection and tool) above the Layers panel.
fn right_panels(app: &mut DesignApp, ui: &mut Ui) {
    let t = theme::Tokens::get(ui.ctx());
    egui::Panel::right("standard_right").default_size(300.0).frame(egui::Frame::NONE.fill(t.panel)).show(ui, |ui| {
        let half = (ui.available_height() * 0.5).max(160.0);
        egui::Panel::top("standard_properties").exact_size(half).frame(egui::Frame::NONE).show(ui, |ui| {
            ui.label(RichText::new(tr(app, "Properties")).strong());
            egui::ScrollArea::vertical().show(ui, |ui| {
                image_tools::show(app, ui);
                ui.separator();
                panels::properties::show(app, ui);
            });
        });
        ui.label(RichText::new(tr(app, "Layers")).strong());
        layers::show(app, ui);
    });
}

/// The page thumbnails, in a strip under the canvas.
fn thumbnails(app: &mut DesignApp, ui: &mut Ui) {
    let t = theme::Tokens::get(ui.ctx());
    egui::Panel::bottom("standard_pages").default_size(150.0).frame(egui::Frame::NONE.fill(t.panel)).show(ui, |ui| {
        panels::pages::show(app, ui);
    });
}

fn action(app: &mut DesignApp, ui: &mut Ui, label: &str, id: &str, params: serde_json::Value, hint: &str) {
    if ui.add_sized([ui.available_width(), 30.0], egui::Button::new(tr(app, label))).on_hover_text(tr(app, hint)).clicked() {
        let _ = app.run(id, params);
    }
}

/// Assembly: bring the manuscript in and build its structure. Prototype: these are the engine's own commands.
fn assembly_panel(app: &mut DesignApp, ui: &mut Ui) {
    let t = theme::Tokens::get(ui.ctx());
    egui::Panel::left("standard_assembly").default_size(280.0).frame(egui::Frame::NONE.fill(t.panel).inner_margin(egui::Margin::same(10))).show(ui, |ui| {
        ui.label(RichText::new(tr(app, "Assembly")).strong());
        ui.label(RichText::new(tr(app, "Prototype: these buttons run existing commands. Chapter lists, themes and regeneration are not built yet.")).weak());
        ui.add_space(8.0);
        action(app, ui, "Place manuscript…", "app.placeDialog", json!({}), "Word, Markdown, text, RTF. Flows into the primary text frame or a frame you click.");
        action(app, ui, "Insert pages…", "layout.pages.insert", json!({}), "Add pages, or use a primary text frame so pages follow the text.");
        action(app, ui, "Repaginate story", "text.repaginate", json!({}), "After changing a layout, add or remove pages so the flowed story fits.");
        action(app, ui, "Table of contents…", "toc.generate", json!({}), "Builds the contents on new pages in front of the manuscript.");
        action(app, ui, "Index…", "index.generate", json!({}), "Builds the index from the entries in the text.");
        action(app, ui, "Numbering and sections…", "layout.section", json!({}), "Front matter in roman numerals, page numbering restarts.");
    });
}

/// Publish: check, then export.
fn publish_panel(app: &mut DesignApp, ui: &mut Ui) {
    let t = theme::Tokens::get(ui.ctx());
    egui::Panel::left("standard_publish").default_size(280.0).frame(egui::Frame::NONE.fill(t.panel).inner_margin(egui::Margin::same(10))).show(ui, |ui| {
        ui.label(RichText::new(tr(app, "Publish")).strong());
        ui.label(RichText::new(tr(app, "Prototype: guided export is not built yet. These run the existing checks and exports.")).weak());
        ui.add_space(8.0);
        action(app, ui, "Check the document (Preflight)", "preflight.run", json!({}), "Missing fonts, links, overset text, low-resolution images.");
        action(app, ui, "Export PDF…", "app.exportPdf", json!({}), "Print PDF with bleed, marks and PDF/X options.");
        action(app, ui, "Package for a printer…", "app.packageDialog", json!({}), "The document, its links and fonts, and a report.");
        action(app, ui, "Save", "app.save", json!({}), "");
    });
}
