//! The Design workspace (mockup `03-Design.png`): context strip, vertical toolbar, Assets / Themes / Styles tray, page
//! canvas, Properties and Layers columns, page-thumbnail strip with Add page, and the status bar. Side panels collapse
//! independently and keep their state between launches. Every control runs a registered command or shows an existing
//! panel; nothing here is a second editing path.

use designcraft_tools::tool_info;
use egui::{Align, Align2, Color32, FontId, Layout, Rect, RichText, Sense, Stroke, Ui, vec2};
use serde_json::json;
use std::path::{Path, PathBuf};

use super::{image_tools, layers, skin, tr};
use crate::{DesignApp, icons, panels};

/// The tools the left toolbar offers (see the notes in `standard::mod` history): each is a working tool of the engine.
const TOOLS: &[(&str, &str)] = &[
    ("selection", "Select and Move"),
    ("directSelection", "Direct Select"),
    ("crop", "Crop Image"),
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

/// The design-asset categories (mockup): the folders under the library and under each theme's `assets/`.
pub const CATEGORIES: [&str; 8] = ["Artwork", "Backgrounds", "Borders & Frames", "Dividers", "Stat Blocks", "Callouts", "Icons & Symbols", "Textures"];

#[derive(Clone, Default)]
pub struct DesignUi {
    pub search: String,
    pub open: [bool; 8],
    assets: Vec<Asset>,
    scanned: bool,
    thumbs: std::collections::HashMap<String, Option<egui::TextureHandle>>,
    /// How dropped artwork is sized: index into [`FITS`].
    pub fit: usize,
    /// Anchor dropped artwork to the text it lands beside.
    pub anchor: bool,
}

/// Artwork placement choices: label, `publication.placeArtwork` params. Snapping to the column is only a convenience;
/// the others place the picture exactly where it is dropped, across the columns, or over half or all of the text area.
const FITS: [(&str, &str); 5] = [
    ("Snap to column", ""),
    ("Where dropped, no snapping", "free"),
    ("Across the columns", "textWidth"),
    ("Half page", "halfPage"),
    ("Full page", "fullPage"),
];

#[derive(Clone, Debug)]
struct Asset {
    path: PathBuf,
    category: usize,
}

impl std::fmt::Debug for DesignUi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DesignUi").finish()
    }
}

impl DesignUi {
    pub fn rescan(&mut self) {
        self.scanned = false;
    }
}

/// The author's design-asset library folder: `<settings>/DesignAssets/<Category>/`.
pub fn library_dir() -> Option<PathBuf> {
    designcraft_engine::profile::settings_dir().map(|d| d.join("DesignAssets"))
}

fn scan(ui: &mut DesignUi) {
    ui.assets.clear();
    let mut roots: Vec<PathBuf> = library_dir().into_iter().collect();
    // Each installed publication theme may carry reusable artwork in `assets/<Category>/`.
    if let Some(themes) = designcraft_engine::profile::settings_dir().map(|d| d.join("PublicationThemes"))
        && let Ok(rd) = std::fs::read_dir(themes)
    {
        roots.extend(rd.filter_map(|e| e.ok()).map(|e| e.path().join("assets")));
    }
    for root in roots {
        for (i, cat) in CATEGORIES.iter().enumerate() {
            let Ok(rd) = std::fs::read_dir(root.join(cat)) else { continue };
            let mut files: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| matches!(p.extension().and_then(|e| e.to_str()).map(str::to_lowercase).as_deref(), Some("png" | "jpg" | "jpeg" | "svg" | "webp"))).collect();
            files.sort();
            ui.assets.extend(files.into_iter().map(|path| Asset { path, category: i }));
        }
    }
    ui.scanned = true;
}

fn thumb(ctx: &egui::Context, ui: &mut DesignUi, path: &Path) -> Option<egui::TextureHandle> {
    let key = path.to_string_lossy().into_owned();
    if let Some(t) = ui.thumbs.get(&key) {
        return t.clone();
    }
    let t = std::fs::read(path).ok().and_then(|b| image::load_from_memory(&b).ok()).map(|i| i.thumbnail(160, 160).to_rgba8()).map(|img| {
        let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
        ctx.load_texture(format!("asset-{key}"), ci, egui::TextureOptions::LINEAR)
    });
    ui.thumbs.insert(key, t.clone());
    t
}

pub fn show(app: &mut DesignApp, ui: &mut Ui) {
    if app.session.active().is_none() {
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(skin::BG)).show(ui, |ui| {
            let r = ui.max_rect();
            ui.painter().text(r.center(), Align2::CENTER_CENTER, tr(app, "Open or assemble a publication to design its pages."), FontId::proportional(17.0), skin::WEAK);
        });
        return;
    }
    context_strip(app, ui);
    status_bar(app, ui);
    let p = app.ui.standard.panels;
    // Columns at the right: Layers outermost, Properties inside it (the order the mockup has them).
    side_column(app, ui, "cindrix_layers", p.layers_open, 262.0, |app, open| app.ui.standard.panels.layers_open = open, layers_column);
    side_column(app, ui, "cindrix_props", p.properties_open, 250.0, |app, open| app.ui.standard.panels.properties_open = open, properties_column);
    toolbar(app, ui);
    side_column_left(app, ui);
    if p.pages_open {
        egui::Panel::bottom("cindrix_thumbs").exact_size(108.0).frame(egui::Frame::NONE.fill(skin::BG).inner_margin(egui::Margin::symmetric(10, 6))).show(ui, |ui| thumbnails(app, ui));
    }
    let mut canvas_rect = Rect::NOTHING;
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(Color32::from_rgb(0x0f, 0x13, 0x19))).show(ui, |ui| {
        canvas_rect = ui.max_rect();
        app.canvas_area(ui, true);
    });
    drop_target(app, ui, canvas_rect);
}

/// A thumbnail being dragged from the Assets tray.
#[derive(Clone)]
struct AssetDrag(std::path::PathBuf);

/// The page is the drop target for artwork dragged from the Assets tray: a ring while it is over the page, and on
/// release `publication.placeArtwork` puts the picture where it landed, sized to the column, with text wrap on and the
/// book repaginated. A drop outside the page does nothing.
fn drop_target(app: &mut DesignApp, ui: &mut Ui, canvas: Rect) {
    let ctx = ui.ctx().clone();
    let Some(drag) = egui::DragAndDrop::payload::<AssetDrag>(&ctx) else { return };
    let Some(pos) = ctx.pointer_latest_pos() else { return };
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("cindrix_asset_drag")));
    painter.rect_filled(Rect::from_center_size(pos + vec2(18.0, 18.0), vec2(56.0, 42.0)), 4.0, skin::ACCENT.gamma_multiply(0.55));
    painter.text(pos + vec2(18.0, 18.0), Align2::CENTER_CENTER, drag.0.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), FontId::proportional(10.0), Color32::WHITE);
    let over = canvas.contains(pos);
    if over {
        painter.rect_stroke(canvas.shrink(2.0), 2.0, Stroke::new(2.0, skin::ACCENT), egui::StrokeKind::Inside);
    }
    if ctx.input(|i| i.pointer.any_released()) {
        egui::DragAndDrop::clear_payload(&ctx);
        if over {
            match crate::canvas::drop_point(app, Some(pos)) {
                Some((designcraft_doc::SpreadRef::Doc(si), at)) => place_artwork(app, &drag.0, Some(si), Some((at.x, at.y))),
                _ => app.status(tr(app, "Drop the picture onto a page")),
            }
        }
    }
}

/// `publication.placeArtwork`: the picture goes in sized to its column with text wrap on, and the book repaginates.
fn place_artwork(app: &mut DesignApp, path: &std::path::Path, spread: Option<usize>, at: Option<(f64, f64)>) {
    let mut p = json!({"path": path.to_string_lossy()});
    if let Some(si) = spread {
        p["spread"] = json!(si);
    }
    if let Some((x, y)) = at {
        p["x"] = json!(x);
        p["y"] = json!(y);
    }
    let d = &app.ui.standard.design;
    match FITS.get(d.fit).map(|f| f.1) {
        Some("free") => p["snap"] = json!(false),
        Some(size) if !size.is_empty() => p["size"] = json!(size),
        _ => {}
    }
    let anchor = d.anchor;
    match app.run("publication.placeArtwork", p) {
        Ok(r) => {
            if anchor && let Some(item) = r.get("item") {
                match app.run("publication.anchorArtwork", json!({"item": item})) {
                    Ok(_) => app.status(tr(app, "Artwork placed and anchored to its text")),
                    Err(e) => app.status(&e),
                }
                return;
            }
            let (b, a) = (r["pagesBefore"].as_u64().unwrap_or(0), r["pagesAfter"].as_u64().unwrap_or(0));
            if a != b {
                app.status(format!("{} {a} {}", tr(app, "Artwork placed; the book now has"), tr(app, "pages")));
            }
        }
        Err(e) => app.status(&e),
    }
}

fn context_strip(app: &mut DesignApp, ui: &mut Ui) {
    egui::Panel::top("cindrix_context").exact_size(48.0).frame(egui::Frame::NONE.fill(skin::BG).inner_margin(egui::Margin::symmetric(14, 0))).show(ui, |ui| {
        ui.horizontal_centered(|ui| {
            let (r, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
            ui.painter().rect(r, 6.0, skin::CARD, Stroke::new(1.0, skin::BORDER), egui::StrokeKind::Inside);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, "▣", FontId::proportional(16.0), skin::TEXT);
            if resp.on_hover_text(tr(app, "Show or hide the pages strip")).clicked() {
                let v = &mut app.ui.standard.panels.pages_open;
                *v = !*v;
            }
            let title = app.session.active().map(|d| d.title()).unwrap_or_default();
            ui.label(RichText::new(title).size(14.5).strong().color(Color32::WHITE));
            ui.label(RichText::new(format!("—  {}", tr(app, "Design"))).size(14.5).strong());
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(6.0);
                for (g, tip, which) in [("◧", "Right panels", 1), ("▤", "Layers", 2), ("▦", "Assets", 0)] {
                    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 30.0), Sense::click());
                    let on = match which {
                        0 => app.ui.standard.panels.assets_open,
                        1 => app.ui.standard.panels.properties_open,
                        _ => app.ui.standard.panels.layers_open,
                    };
                    ui.painter().rect(r, 6.0, if on { skin::TAB_FILL } else { skin::CARD }, Stroke::new(1.0, skin::BORDER), egui::StrokeKind::Inside);
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, g, FontId::proportional(15.0), skin::TEXT);
                    if resp.on_hover_text(tr(app, tip)).clicked() {
                        let p = &mut app.ui.standard.panels;
                        match which {
                            0 => p.assets_open = !p.assets_open,
                            1 => p.properties_open = !p.properties_open,
                            _ => p.layers_open = !p.layers_open,
                        }
                    }
                }
                ui.separator();
                if ui.add_sized([30.0, 30.0], egui::Button::new("⛶")).on_hover_text(tr(app, "Fit the page")).clicked() {
                    let _ = app.run("view.fitPage", json!({}));
                }
                if ui.add_sized([30.0, 30.0], egui::Button::new("＋")).on_hover_text(tr(app, "Zoom in")).clicked() {
                    let _ = app.run("view.zoomIn", json!({}));
                }
                ui.menu_button(RichText::new(format!("{}%  ⌄", app.view().map_or(100, |v| (v.zoom * 100.0).round() as i32))).size(14.0), |ui| {
                    for z in [25, 50, 75, 100, 150, 200, 400] {
                        if ui.button(format!("{z}%")).clicked() {
                            let _ = app.run("view.zoom", json!({"zoom": f64::from(z) / 100.0}));
                            ui.close();
                        }
                    }
                });
                let mut snap = app.ui.snap_to_document_grid;
                if ui.checkbox(&mut snap, tr(app, "Snap to Grid")).changed() {
                    let _ = app.run("view.snapToDocumentGrid", json!({}));
                }
                let mut guides = app.ui.guides;
                if ui.checkbox(&mut guides, tr(app, "Show Guides")).changed() {
                    let _ = app.run("view.guides", json!({}));
                }
                let mut reflow = app.session.prefs.smart_text_reflow;
                if ui.checkbox(&mut reflow, tr(app, "Auto Reflow")).on_hover_text(tr(app, "Add and remove pages as text grows or shrinks.")).changed() {
                    let _ = app.run("prefs.set", json!({"smartTextReflow": reflow}));
                }
            });
        });
    });
}

fn status_bar(app: &mut DesignApp, ui: &mut Ui) {
    let (page, n, cols, size) = {
        let cur = crate::canvas::view::current_page(app).unwrap_or(0);
        let st = app.session.active();
        let n = st.map_or(0, |s| s.doc.pages().count());
        let (cols, size) = st.and_then(|s| s.doc.pages().nth(cur).map(|(_, _, p)| (p.columns.count, (p.width, p.height)))).unwrap_or((1, (0.0, 0.0)));
        (cur + 1, n, cols, size)
    };
    let reflow = app.session.prefs.smart_text_reflow;
    egui::Panel::bottom("cindrix_status").exact_size(28.0).frame(egui::Frame::NONE.fill(skin::NAV).inner_margin(egui::Margin::symmetric(14, 0))).show(ui, |ui| {
        ui.horizontal_centered(|ui| {
            ui.label(RichText::new("●").color(skin::OK));
            ui.label(RichText::new(format!("{}: {}", tr(app, "Auto composition"), tr(app, if reflow { "On" } else { "Off" }))).size(13.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("{:.1} × {:.1} in", size.0 / 72.0, size.1 / 72.0)).size(13.0));
                ui.separator();
                ui.label(RichText::new(format!("{cols} {}", tr(app, if cols == 1 { "column" } else { "columns" }))).size(13.0));
                ui.separator();
                ui.label(RichText::new(format!("{} {page} {} {n}", tr(app, "Page"), tr(app, "of"))).size(13.0));
            });
        });
    });
}

fn toolbar(app: &mut DesignApp, ui: &mut Ui) {
    egui::Panel::left("cindrix_toolbar").exact_size(58.0).resizable(false).frame(egui::Frame::NONE.fill(skin::BG).inner_margin(egui::Margin::symmetric(6, 10))).show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            let current = app.session.tool_id().to_owned();
            for (id, label) in TOOLS {
                let Some(info) = tool_info(id) else { continue };
                let tip = format!("{}{}", tr(app, label), info.shortcut.map(|s| format!(" ({s})")).unwrap_or_default());
                let (r, resp) = ui.allocate_exact_size(vec2(44.0, 40.0), Sense::click());
                let on = current == *id;
                if on {
                    ui.painter().rect(r, 7.0, skin::TAB_FILL, Stroke::new(1.0, skin::TAB_EDGE), egui::StrokeKind::Inside);
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, 7.0, skin::CARD_HI);
                }
                icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(26.0, 26.0)), info.icon, if on { Color32::WHITE } else { skin::TEXT });
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tip));
                if resp.on_hover_text(&tip).clicked() {
                    let _ = app.run("tool.select", json!({"tool": id}));
                }
            }
            for (glyph, tip, cmd) in [("🖼", "Place image or manuscript…", "app.placeDialog"), ("▦", "Insert table…", "table.insert")] {
                let (r, resp) = ui.allocate_exact_size(vec2(44.0, 40.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, 7.0, skin::CARD_HI);
                }
                ui.painter().text(r.center(), Align2::CENTER_CENTER, glyph, FontId::proportional(21.0), skin::TEXT);
                if resp.on_hover_text(tr(app, tip)).clicked() {
                    let _ = app.run(cmd, json!({}));
                }
            }
        });
    });
}

/// A collapsible right-hand column: a thin rail with an expander while closed.
fn side_column(app: &mut DesignApp, ui: &mut Ui, id: &'static str, open: bool, width: f32, set: fn(&mut DesignApp, bool), body: fn(&mut DesignApp, &mut Ui)) {
    if !open {
        egui::Panel::right(format!("{id}_rail")).exact_size(26.0).resizable(false).frame(egui::Frame::NONE.fill(skin::BG).inner_margin(egui::Margin::symmetric(2, 8))).show(ui, |ui| {
            if ui.add_sized([22.0, 26.0], egui::Button::new("‹")).on_hover_text(tr(app, "Show panel")).clicked() {
                set(app, true);
            }
        });
        return;
    }
    egui::Panel::right(id).default_size(width).size_range(200.0..=420.0).frame(egui::Frame::NONE.fill(skin::BG).inner_margin(egui::Margin { left: 2, right: 6, top: 4, bottom: 6 })).show(ui, |ui| {
        skin::panel_frame().inner_margin(egui::Margin::same(0)).show(ui, |ui| {
            ui.set_min_height(ui.available_height());
            ui.set_width(ui.available_width());
            body(app, ui);
            let _ = set;
        });
    });
}

fn tab_bar(app: &mut DesignApp, ui: &mut Ui, labels: &[&str], cur: u8, collapse: Option<fn(&mut DesignApp)>) -> u8 {
    let mut out = cur;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.add_space(6.0);
        let n = labels.len() as f32;
        let w = (ui.available_width() - 34.0) / n;
        for (i, l) in labels.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(vec2(w, 40.0), Sense::click());
            if cur as usize == i {
                ui.painter().rect_filled(r, 6.0, skin::TAB_FILL);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, 6.0, skin::CARD_HI);
            }
            ui.painter().text(r.center(), Align2::CENTER_CENTER, tr(app, l), FontId::proportional(13.0), Color32::WHITE);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *l));
            if resp.clicked() {
                out = i as u8;
            }
        }
        if let Some(f) = collapse
            && ui.add_sized([26.0, 26.0], egui::Button::new("›")).on_hover_text(tr(app, "Hide panel")).clicked()
        {
            f(app);
        }
    });
    ui.separator();
    out
}

fn properties_column(app: &mut DesignApp, ui: &mut Ui) {
    let t = app.ui.standard.panels.right_tab;
    let t = tab_bar(app, ui, &["Properties", "Adjustments", "Effects"], t, Some(|app| app.ui.standard.panels.properties_open = false));
    app.ui.standard.panels.right_tab = t;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(4.0);
        ui.scope(|ui| {
            ui.set_width(ui.available_width() - 6.0);
            match t {
                0 => super::properties::show(app, ui),
                1 => image_tools::show_adjustments(app, ui, false),
                _ => {
                    ui.label(RichText::new(tr(app, "Shadows, glows, feathering and opacity for the selected object.")).color(skin::WEAK));
                    if ui.button(tr(app, "Open Effects…")).clicked() {
                        let _ = crate::effects_dialog::open(app, "object");
                    }
                }
            }
        });
    });
}

fn layers_column(app: &mut DesignApp, ui: &mut Ui) {
    let t = app.ui.standard.panels.layers_tab;
    let t = tab_bar(app, ui, &["Layers", "Pages", "Outline"], t, Some(|app| app.ui.standard.panels.layers_open = false));
    app.ui.standard.panels.layers_tab = t;
    match t {
        0 => layers::show(app, ui),
        1 => {
            egui::ScrollArea::vertical().show(ui, |ui| panels::pages::show(app, ui));
        }
        _ => outline(app, ui),
    }
}

/// The document's headings: the paragraphs set in a heading style, each a way to the page it is on.
fn outline(app: &mut DesignApp, ui: &mut Ui) {
    let heads: Vec<String> = app
        .session
        .active()
        .map(|st| {
            let heading = |n: &str| {
                let l = n.to_lowercase();
                l.contains("title") || l.contains("head") || l.contains("chapter")
            };
            st.doc
                .stories
                .values()
                .flat_map(|s| {
                    s.para_ranges().into_iter().enumerate().filter(|(i, _)| s.paras.get(*i).is_some_and(|p| heading(&p.style))).map(|(_, r)| s.text[r].trim().to_string()).collect::<Vec<_>>()
                })
                .filter(|t| !t.is_empty())
                .collect()
        })
        .unwrap_or_default();
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if heads.is_empty() {
            ui.label(RichText::new(tr(app, "No headings yet. Paragraphs in a heading style appear here.")).color(skin::WEAK));
        }
        for h in heads {
            ui.label(RichText::new(h).size(13.5));
        }
    });
}

fn side_column_left(app: &mut DesignApp, ui: &mut Ui) {
    if !app.ui.standard.panels.assets_open {
        egui::Panel::left("cindrix_assets_rail").exact_size(26.0).resizable(false).frame(egui::Frame::NONE.fill(skin::BG).inner_margin(egui::Margin::symmetric(2, 8))).show(ui, |ui| {
            if ui.add_sized([22.0, 26.0], egui::Button::new("›")).on_hover_text(tr(app, "Show panel")).clicked() {
                app.ui.standard.panels.assets_open = true;
            }
        });
        return;
    }
    egui::Panel::left("cindrix_assets").default_size(262.0).size_range(200.0..=420.0).frame(egui::Frame::NONE.fill(skin::BG).inner_margin(egui::Margin { left: 4, right: 4, top: 4, bottom: 6 })).show(ui, |ui| {
        skin::panel_frame().inner_margin(egui::Margin::same(0)).show(ui, |ui| {
            ui.set_min_height(ui.available_height());
            ui.set_width(ui.available_width());
            let t = app.ui.standard.panels.left_tab;
            let t = tab_bar(app, ui, &["Assets", "Themes", "Styles"], t, Some(|app| app.ui.standard.panels.assets_open = false));
            app.ui.standard.panels.left_tab = t;
            match t {
                0 => assets_tab(app, ui),
                1 => themes_tab(app, ui),
                _ => styles_tab(app, ui),
            }
        });
    });
}

fn assets_tab(app: &mut DesignApp, ui: &mut Ui) {
    if !app.ui.standard.design.scanned {
        scan(&mut app.ui.standard.design);
    }
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        let d = &mut app.ui.standard.design;
        ui.add_sized([ui.available_width() - 44.0, 32.0], egui::TextEdit::singleline(&mut d.search).hint_text(format!("🔍 {}", super::tr_str("Search assets…", &app.ui.language))).margin(vec2(8.0, 6.0)));
        if ui.add_sized([30.0, 30.0], egui::Button::new("↻")).on_hover_text(tr(app, "Rescan the asset folders")).clicked() {
            app.ui.standard.design.scanned = false;
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(RichText::new(tr(app, "Place")).size(13.0).color(skin::WEAK));
        let items: Vec<String> = FITS.iter().map(|f| tr(app, f.0)).collect();
        let cur = app.ui.standard.design.fit.min(FITS.len() - 1);
        let next = skin::pick(ui, "cindrix_place_fit", &tr(app, "Placement"), &items, cur);
        app.ui.standard.design.fit = next;
    });
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        let label = tr(app, "Anchor to text");
        ui.checkbox(&mut app.ui.standard.design.anchor, label);
        for (label, kind) in [("Callout", "callout"), ("Data table", "dataTable")] {
            if ui.small_button(tr(app, label)).on_hover_text(tr(app, "Add an editable block to the current page; the text wraps around it")).clicked() {
                let mut p = json!({"kind": kind});
                if let Some(sp) = crate::canvas::current_spread(app).and_then(|r| if let designcraft_doc::SpreadRef::Doc(i) = r { Some(i) } else { None }) {
                    p["spread"] = json!(sp);
                }
                match app.run("publication.insertBlock", p) {
                    Ok(_) => app.status(tr(app, "Block added")),
                    Err(e) => app.status(&e),
                }
            }
        }
    });
    let ctx = ui.ctx().clone();
    let q = app.ui.standard.design.search.to_lowercase();
    let mut place: Option<PathBuf> = None;
    let mut add_to: Option<usize> = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        for (ci, cat) in CATEGORIES.iter().enumerate() {
            let items: Vec<Asset> = app.ui.standard.design.assets.iter().filter(|a| a.category == ci && (q.is_empty() || a.path.to_string_lossy().to_lowercase().contains(&q))).cloned().collect();
            let open = app.ui.standard.design.open[ci];
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
            ui.painter().text(r.left_center() + vec2(14.0, 0.0), Align2::LEFT_CENTER, if open { "⌄" } else { "›" }, FontId::proportional(14.0), skin::TEXT);
            ui.painter().text(r.left_center() + vec2(34.0, 0.0), Align2::LEFT_CENTER, format!("▣  {} ({})", tr(app, cat), items.len()), FontId::proportional(14.5), Color32::WHITE);
            if resp.clicked() {
                app.ui.standard.design.open[ci] = !open;
            }
            if open {
                if items.is_empty() {
                    ui.horizontal(|ui| {
                        ui.add_space(34.0);
                        if ui.small_button(tr(app, "Add images…")).clicked() {
                            add_to = Some(ci);
                        }
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(8.0);
                    for a in &items {
                        let (r, resp) = ui.allocate_exact_size(vec2(100.0, 78.0), Sense::click_and_drag());
                        if resp.drag_started() {
                            egui::DragAndDrop::set_payload(&ctx, AssetDrag(a.path.clone()));
                        }
                        ui.painter().rect(r, 5.0, skin::INPUT, Stroke::new(1.0, skin::BORDER_SOFT), egui::StrokeKind::Inside);
                        match thumb(&ctx, &mut app.ui.standard.design, &a.path) {
                            Some(t) => {
                                let s = t.size_vec2();
                                let k = ((r.width() - 8.0) / s.x).min((r.height() - 8.0) / s.y);
                                ui.painter().image(t.id(), Rect::from_center_size(r.center(), s * k), Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                            }
                            None => {
                                ui.painter().text(r.center(), Align2::CENTER_CENTER, a.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), FontId::proportional(11.0), skin::WEAK);
                            }
                        }
                        let tip = a.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        if resp.on_hover_text(format!("{tip} — {}", tr(app, "drag onto the page, or click to place")).clone()).clicked() {
                            place = Some(a.path.clone());
                        }
                    }
                });
            }
        }
    });
    if let Some(p) = place {
        let spread = match crate::canvas::current_spread(app) {
            Some(designcraft_doc::SpreadRef::Doc(si)) => Some(si),
            _ => None,
        };
        place_artwork(app, &p, spread, None);
    }
    if let Some(ci) = add_to {
        app.pick_assets(ci);
    }
}

fn themes_tab(app: &mut DesignApp, ui: &mut Ui) {
    ui.add_space(6.0);
    let themes = app.run("publication.themes", json!({})).ok().and_then(|v| v["themes"].as_array().cloned()).unwrap_or_default();
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        for t in themes {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(t["name"].as_str().unwrap_or("")).size(14.5).color(Color32::WHITE));
                    ui.label(RichText::new(t["description"].as_str().unwrap_or("")).size(12.0).color(skin::WEAK));
                });
            });
            ui.separator();
        }
        ui.label(RichText::new(tr(app, "Choose a publication theme in Assembly. Theme folders go in your PublicationThemes folder.")).size(12.0).color(skin::WEAK));
    });
}

fn styles_tab(app: &mut DesignApp, ui: &mut Ui) {
    let names: Vec<String> = app.session.active().map(|s| s.doc.styles.paragraph.iter().map(|p| p.name.clone()).collect()).unwrap_or_default();
    ui.add_space(6.0);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        for n in names {
            if ui.add_sized([ui.available_width() - 12.0, 28.0], egui::Button::new(RichText::new(&n).size(14.0)).fill(Color32::TRANSPARENT).stroke(Stroke::NONE)).on_hover_text(tr(app, "Apply to the selected text")).clicked() {
                let _ = app.run("style.paragraph.apply", json!({"name": n}));
            }
        }
    });
}

fn thumbnails(app: &mut DesignApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.add_space(14.0);
            for (g, tip, cmd) in [("↶", "Undo", "edit.undo"), ("↷", "Redo", "edit.redo")] {
                if ui.add_sized([30.0, 30.0], egui::Button::new(g)).on_hover_text(tr(app, tip)).clicked() {
                    let _ = app.run(cmd, json!({}));
                }
            }
        });
        let w = ui.available_width() - 122.0;
        ui.allocate_ui(vec2(w.max(100.0), 100.0), |ui| {
            panels::pages::strip(app, ui, 66.0, false);
        });
        let (r, resp) = ui.allocate_exact_size(vec2(104.0, 74.0), Sense::click());
        let st = Stroke::new(1.2, skin::WEAK);
        let mut x = r.left();
        while x < r.right() {
            let x1 = (x + 5.0).min(r.right());
            ui.painter().line_segment([egui::pos2(x, r.top()), egui::pos2(x1, r.top())], st);
            ui.painter().line_segment([egui::pos2(x, r.bottom()), egui::pos2(x1, r.bottom())], st);
            x += 10.0;
        }
        let mut y = r.top();
        while y < r.bottom() {
            let y1 = (y + 5.0).min(r.bottom());
            ui.painter().line_segment([egui::pos2(r.left(), y), egui::pos2(r.left(), y1)], st);
            ui.painter().line_segment([egui::pos2(r.right(), y), egui::pos2(r.right(), y1)], st);
            y += 10.0;
        }
        ui.painter().text(r.center() - vec2(0.0, 12.0), Align2::CENTER_CENTER, "＋", FontId::proportional(20.0), skin::TEXT);
        ui.painter().text(r.center() + vec2(0.0, 14.0), Align2::CENTER_CENTER, tr(app, "Add page"), FontId::proportional(13.0), skin::TEXT);
        if resp.clicked() {
            let n = app.session.active().map_or(0, |s| s.doc.pages().count());
            let _ = app.run("layout.pages.insert", json!({"count": 1, "after": n.saturating_sub(1)}));
        }
    });
}
