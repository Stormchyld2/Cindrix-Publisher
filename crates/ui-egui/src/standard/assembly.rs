//! The Assembly workspace (mockup `01-Assembly.png`): the five-step rail, Book Structure, Book Preview, Publication
//! Settings, Automatic Composition and Assembly Progress. Assemble Book runs the engine's `publication.assemble`
//! command, so the same assembly is available from the CLI and MCP.

use egui::{Align, Align2, Color32, FontId, Layout, Rect, RichText, Sense, Stroke, Ui, vec2};
use serde_json::json;

use super::skin;
use crate::DesignApp;

pub const SECTIONS: [&str; 3] = ["Front Matter", "Main Chapters", "Back Matter"];
const PAGE_SIZES: [(&str, f64, f64); 6] = [
    ("Theme default", 0.0, 0.0),
    ("8.5 × 11 in (Letter)", 612.0, 792.0),
    ("A4", 595.28, 841.89),
    ("6 × 9 in (Trade)", 432.0, 648.0),
    ("5.5 × 8.5 in (Digest)", 396.0, 612.0),
    ("A5", 419.53, 595.28),
];
const LAYOUTS: [(&str, u64); 3] = [("Theme default", 0), ("Single column", 1), ("Two columns", 2)];

#[derive(Clone, Debug)]
pub struct Chapter {
    pub path: String,
    pub section: usize,
}

#[derive(Clone, Debug)]
pub struct AssemblyState {
    pub title: String,
    pub theme: String,
    pub page_size: usize,
    pub layout: usize,
    pub chapters: Vec<Chapter>,
    pub selected: Option<usize>,
    pub collapsed: [bool; 3],
    pub pagination: bool,
    pub tables: bool,
    pub tables_cont: bool,
    pub toc: bool,
    pub openers: bool,
    pub headers: bool,
    pub styles: bool,
    pub assembled: Option<(usize, String)>,
    pub error: Option<String>,
    pub warnings: Vec<String>,
    themes: Vec<(String, String, String)>,
    pub spread: bool,
    /// The open book's chapters against their manuscript files (see `publication.manuscript`).
    revision: Option<Vec<Rev>>,
    revision_note: Option<String>,
    confirm_replace: Option<String>,
}

#[derive(Clone, Debug)]
struct Rev {
    source: String,
    title: String,
    state: String,
    detail: String,
}

impl Default for AssemblyState {
    fn default() -> Self {
        Self {
            title: String::new(),
            theme: "classic-book".into(),
            page_size: 0,
            layout: 0,
            chapters: Vec::new(),
            selected: None,
            collapsed: [false; 3],
            pagination: true,
            tables: true,
            tables_cont: true,
            toc: true,
            openers: true,
            headers: true,
            styles: true,
            assembled: None,
            error: None,
            warnings: Vec::new(),
            themes: Vec::new(),
            spread: true,
            revision: None,
            revision_note: None,
            confirm_replace: None,
        }
    }
}

impl AssemblyState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn add_files(&mut self, paths: Vec<String>, section: usize) {
        for p in paths {
            if self.title.is_empty() && section == 1 && self.chapters.is_empty() {
                self.title = std::path::Path::new(&p).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            }
            self.chapters.push(Chapter { path: p, section });
        }
        self.assembled = None;
    }

    /// The files in book order: front matter, main chapters, back matter, each in the order listed.
    pub fn ordered(&self) -> Vec<String> {
        (0..3).flat_map(|s| self.chapters.iter().filter(move |c| c.section == s).map(|c| c.path.clone())).collect()
    }

    fn move_selected(&mut self, down: bool) {
        let Some(i) = self.selected else { return };
        let sec = self.chapters[i].section;
        let sibling = if down { (i + 1..self.chapters.len()).find(|&j| self.chapters[j].section == sec) } else { (0..i).rev().find(|&j| self.chapters[j].section == sec) };
        if let Some(j) = sibling {
            self.chapters.swap(i, j);
            self.selected = Some(j);
            self.assembled = None;
        }
    }
}

fn tr(app: &DesignApp, s: &str) -> String {
    crate::i18n::tr(&app.ui.language, s).to_string()
}

fn name_of(path: &str) -> String {
    std::path::Path::new(path).file_stem().map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned())
}

fn load_themes(app: &mut DesignApp) {
    if !app.ui.standard.assembly.themes.is_empty() {
        return;
    }
    if let Ok(v) = app.run("publication.themes", json!({})) {
        app.ui.standard.assembly.themes = v["themes"]
            .as_array()
            .map(|a| a.iter().map(|t| (t["id"].as_str().unwrap_or("").to_string(), t["name"].as_str().unwrap_or("").to_string(), t["description"].as_str().unwrap_or("").to_string())).collect())
            .unwrap_or_default();
    }
}

pub(crate) fn assemble_now(app: &mut DesignApp) {
    assemble(app);
}

fn assemble(app: &mut DesignApp) {
    let a = app.ui.standard.assembly.clone();
    if a.chapters.is_empty() {
        app.ui.standard.assembly.error = Some(tr(app, "Add at least one manuscript file to the book first."));
        return;
    }
    let mut p = json!({"files": a.ordered(), "theme": a.theme, "toc": a.toc && a.pagination, "tableSpan": a.tables, "tableContinue": a.tables_cont, "chapterOpeners": a.openers, "runningLines": a.headers, "themeStyles": a.styles});
    if !a.title.trim().is_empty() {
        p["title"] = json!(a.title.trim());
    }
    let (_, w, h) = PAGE_SIZES[a.page_size.min(PAGE_SIZES.len() - 1)];
    if w > 0.0 {
        p["width"] = json!(w);
        p["height"] = json!(h);
    }
    if a.layout > 0 {
        p["columns"] = json!(LAYOUTS[a.layout.min(2)].1);
    }
    match app.run("publication.assemble", p) {
        Ok(r) => {
            let st = &mut app.ui.standard.assembly;
            st.assembled = Some((r["pages"].as_u64().unwrap_or(0) as usize, a.theme.clone()));
            st.warnings = r["warnings"].as_array().map(|w| w.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            st.error = None;
        }
        Err(e) => app.ui.standard.assembly.error = Some(e),
    }
}

pub fn show(app: &mut DesignApp, ui: &mut Ui) {
    load_themes(app);
    header(app, ui);
    egui::Panel::left("cindrix_asm_steps").exact_size(212.0).resizable(false).frame(egui::Frame::NONE.fill(skin::BG).inner_margin(egui::Margin { left: 8, right: 4, top: 12, bottom: 8 })).show(ui, |ui| steps(app, ui));
    egui::Panel::left("cindrix_asm_structure").default_size(318.0).size_range(240.0..=460.0).frame(egui::Frame::NONE.fill(skin::BG).inner_margin(egui::Margin { left: 4, right: 4, top: 12, bottom: 12 })).show(ui, |ui| structure(app, ui));
    egui::Panel::right("cindrix_asm_right").default_size(382.0).size_range(300.0..=520.0).frame(egui::Frame::NONE.fill(skin::BG).inner_margin(egui::Margin { left: 4, right: 10, top: 12, bottom: 12 })).show(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            settings(app, ui);
            ui.add_space(8.0);
            revisions(app, ui);
            composition(app, ui);
            ui.add_space(8.0);
            progress(app, ui);
        });
    });
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(skin::BG).inner_margin(egui::Margin { left: 4, right: 4, top: 12, bottom: 12 })).show(ui, |ui| preview(app, ui));
}

fn header(app: &mut DesignApp, ui: &mut Ui) {
    egui::Panel::top("cindrix_asm_header").exact_size(98.0).frame(egui::Frame::NONE.fill(Color32::from_rgb(0x12, 0x16, 0x1d)).inner_margin(egui::Margin::symmetric(26, 12))).show(ui, |ui| {
        ui.horizontal_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(66.0, 76.0), Sense::hover());
            ui.painter().rect_filled(r, 4.0, Color32::from_rgb(0x1a, 0x2a, 0x3d));
            ui.painter().text(r.center(), Align2::CENTER_CENTER, "📖", FontId::proportional(28.0), skin::TEXT);
            ui.add_space(14.0);
            let (title, sub) = {
                let a = &app.ui.standard.assembly;
                let n = a.chapters.len();
                let theme = a.themes.iter().find(|t| t.0 == a.theme).map(|t| t.1.clone()).unwrap_or_default();
                (if a.title.trim().is_empty() { tr(app, "Untitled Publication") } else { a.title.clone() }, format!("{theme}  •  {n} {}  •  {}", tr(app, if n == 1 { "Chapter" } else { "Chapters" }), tr(app, if a.assembled.is_some() { "Assembled" } else { "Draft" })))
            };
            ui.vertical(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new(title).size(23.0).strong().color(Color32::WHITE));
                ui.label(RichText::new(sub).size(14.5).color(skin::TEXT));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if skin::primary(ui, &format!("≋  {}", tr(app, "Assemble Book")), vec2(168.0, 42.0)).clicked() {
                    assemble(app);
                }
                if ui.add_sized([112.0, 42.0], egui::Button::new(RichText::new(format!("◉  {}", tr(app, "Preview"))).size(15.0))).clicked() {
                    let _ = app.run("view.togglePreview", json!({}));
                }
                if ui.add_sized([118.0, 42.0], egui::Button::new(RichText::new(format!("✓  {}", tr(app, "Validate"))).size(15.0))).clicked() {
                    match app.run("preflight.run", json!({})) {
                        Ok(r) => {
                            let n = r["issues"].as_array().map_or(0, Vec::len);
                            app.status(&if n == 0 { tr(app, "No problems found.") } else { format!("{n} {}", tr(app, "problems found. See Publishing.")) });
                        }
                        Err(e) => app.status(&e),
                    }
                }
                if ui.add_sized([100.0, 42.0], egui::Button::new(RichText::new(format!("▣  {}", tr(app, "Save"))).size(15.0))).clicked() {
                    let _ = app.run("app.save", json!({}));
                }
            });
        });
    });
}

fn steps(app: &mut DesignApp, ui: &mut Ui) {
    let a = &app.ui.standard.assembly;
    let have_doc = app.session.active().is_some();
    let defs: [(&str, &str, bool, bool); 5] = [
        ("Manuscript", "Import your content", !a.chapters.is_empty(), a.chapters.is_empty()),
        ("Structure", "Organize chapters", a.chapters.len() > 1 || a.selected.is_some(), !a.chapters.is_empty() && a.assembled.is_none()),
        ("Theme", "Choose a publication theme", a.assembled.is_some(), false),
        ("Assemble", "Compose and review", a.assembled.is_some(), false),
        ("Review", "Validate and refine", a.assembled.is_some() && have_doc, false),
    ];
    let mut act = None;
    for (i, (name, sub, done, active)) in defs.iter().enumerate() {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::click());
        if *active {
            ui.painter().rect(r, 8.0, Color32::from_rgb(0x1c, 0x3c, 0x66), Stroke::new(1.5, skin::TAB_EDGE), egui::StrokeKind::Inside);
        } else if resp.hovered() {
            ui.painter().rect_filled(r, 8.0, skin::CARD);
        }
        let c = r.left_center() + vec2(28.0, 0.0);
        ui.painter().circle(c, 14.0, if *done { skin::ACCENT } else if *active { Color32::from_rgb(0x1f, 0x4f, 0x8f) } else { skin::PANEL }, Stroke::new(1.5, if *done || *active { skin::TAB_EDGE } else { skin::WEAK }));
        ui.painter().text(c, Align2::CENTER_CENTER, if *done { "✓".to_string() } else { (i + 1).to_string() }, FontId::proportional(14.0), Color32::WHITE);
        ui.painter().text(r.left_center() + vec2(56.0, -11.0), Align2::LEFT_CENTER, tr(app, name), FontId::proportional(16.0), Color32::WHITE);
        ui.painter().text(r.left_center() + vec2(56.0, 11.0), Align2::LEFT_CENTER, tr(app, sub), FontId::proportional(12.5), skin::WEAK);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *name));
        if resp.clicked() {
            act = Some(i);
        }
        if i < 4 {
            ui.painter().vline(c.x, (r.bottom() - 6.0)..=(r.bottom() + 6.0), Stroke::new(1.5, skin::BORDER));
        }
    }
    match act {
        Some(0) => app.pick_manuscripts(1),
        Some(3) => assemble(app),
        Some(4) => {
            let _ = app.run("preflight.run", json!({}));
            app.ui.standard.workspace = super::Workspace::Publish;
        }
        _ => {}
    }
}

fn structure(app: &mut DesignApp, ui: &mut Ui) {
    skin::panel_frame().inner_margin(egui::Margin::same(0)).show(ui, |ui| {
        ui.set_min_height(ui.available_height());
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.label(RichText::new(tr(app, "Book Structure")).size(17.0).strong().color(Color32::WHITE));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(8.0);
                let sel_section = app.ui.standard.assembly.selected.map_or(1, |i| app.ui.standard.assembly.chapters[i].section);
                if tool(ui, "🗑", &tr(app, "Remove from book (the file is not deleted)")).clicked() {
                    let a = &mut app.ui.standard.assembly;
                    if let Some(i) = a.selected.take() {
                        a.chapters.remove(i);
                        a.assembled = None;
                    }
                }
                if tool(ui, "↓", &tr(app, "Move down")).clicked() {
                    app.ui.standard.assembly.move_selected(true);
                }
                if tool(ui, "↑", &tr(app, "Move up")).clicked() {
                    app.ui.standard.assembly.move_selected(false);
                }
                if tool(ui, "+", &tr(app, "Add manuscript files…")).clicked() {
                    app.pick_manuscripts(sel_section);
                }
            });
        });
        ui.add_space(4.0);
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (s, section) in SECTIONS.iter().enumerate() {
                let open = !app.ui.standard.assembly.collapsed[s];
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                ui.painter().text(r.left_center() + vec2(16.0, 0.0), Align2::LEFT_CENTER, if open { "⌄" } else { "›" }, FontId::proportional(15.0), skin::TEXT);
                ui.painter().text(r.left_center() + vec2(40.0, 0.0), Align2::LEFT_CENTER, tr(app, section), FontId::proportional(if s == 1 { 16.0 } else { 15.0 }), Color32::WHITE);
                if resp.clicked() {
                    app.ui.standard.assembly.collapsed[s] = open;
                }
                if open {
                    let idx: Vec<usize> = app.ui.standard.assembly.chapters.iter().enumerate().filter(|(_, c)| c.section == s).map(|(i, _)| i).collect();
                    let generated = s == 0 && app.ui.standard.assembly.toc;
                    if generated {
                        row(ui, &tr(app, "Contents (generated)"), false, false);
                    }
                    for (n, i) in idx.iter().enumerate() {
                        let name = format!("{}{}", if s == 1 { format!("{}. ", n + 1) } else { String::new() }, name_of(&app.ui.standard.assembly.chapters[*i].path));
                        let selected = app.ui.standard.assembly.selected == Some(*i);
                        if row(ui, &name, selected, true) {
                            app.ui.standard.assembly.selected = Some(*i);
                        }
                    }
                    if idx.is_empty() && !generated {
                        ui.horizontal(|ui| {
                            ui.add_space(40.0);
                            ui.label(RichText::new(tr(app, "Nothing here yet")).size(13.0).color(skin::WEAK));
                        });
                    }
                }
                ui.add_space(4.0);
                ui.separator();
            }
        });
    });
}

fn tool(ui: &mut Ui, glyph: &str, tip: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    ui.painter().rect(r, 6.0, if resp.hovered() { skin::CARD_HI } else { skin::CARD }, Stroke::new(1.0, skin::BORDER), egui::StrokeKind::Inside);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, glyph, FontId::proportional(16.0), skin::TEXT);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    resp.on_hover_text(tip)
}

/// One row in the tree; returns whether it was clicked.
fn row(ui: &mut Ui, text: &str, selected: bool, clickable: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 31.0), if clickable { Sense::click() } else { Sense::hover() });
    let r = r.shrink2(vec2(6.0, 0.0));
    if selected {
        ui.painter().rect(r, 5.0, Color32::from_rgb(0x1c, 0x45, 0x80), Stroke::new(1.0, skin::TAB_EDGE), egui::StrokeKind::Inside);
        ui.painter().text(r.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, "⠿", FontId::proportional(13.0), skin::TEXT);
    } else if resp.hovered() && clickable {
        ui.painter().rect_filled(r, 5.0, skin::CARD);
    }
    ui.painter().text(r.left_center() + vec2(30.0, 0.0), Align2::LEFT_CENTER, "▤", FontId::proportional(14.0), skin::WEAK);
    ui.painter().text(r.left_center() + vec2(54.0, 0.0), Align2::LEFT_CENTER, text, FontId::proportional(14.5), Color32::WHITE);
    clickable && resp.clicked()
}

fn preview(app: &mut DesignApp, ui: &mut Ui) {
    skin::panel_frame().inner_margin(egui::Margin::same(0)).show(ui, |ui| {
        ui.set_min_height(ui.available_height());
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.label(RichText::new(tr(app, "Book Preview")).size(17.0).strong().color(Color32::WHITE));
        });
        ui.separator();
        if app.session.active().is_none() {
            let r = ui.available_rect_before_wrap();
            ui.painter().text(r.center(), Align2::CENTER_CENTER, tr(app, "Add your manuscript files, choose a theme and click Assemble Book.\nThe pages appear here."), FontId::proportional(16.0), skin::WEAK);
            return;
        }
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            let spread = app.ui.standard.assembly.spread;
            for (is_spread, label) in [(false, "Page"), (true, "Spread")] {
                if ui.add_sized([78.0, 32.0], egui::Button::new(RichText::new(tr(app, label)).size(14.5)).fill(if spread == is_spread { skin::TAB_FILL } else { skin::CARD })).clicked() {
                    app.ui.standard.assembly.spread = is_spread;
                    let _ = app.run(if is_spread { "view.fitSpread" } else { "view.fitPage" }, json!({}));
                }
            }
            ui.add_space(70.0);
            if ui.add_sized([32.0, 32.0], egui::Button::new("‹")).clicked() {
                let _ = app.run(if app.ui.standard.assembly.spread { "view.previousSpread" } else { "view.previousPage" }, json!({}));
            }
            let (cur, n) = (crate::canvas::view::current_page(app).unwrap_or(0), app.session.active().map_or(0, |s| s.doc.pages().count()));
            ui.label(RichText::new(format!("{} {} {}", cur + 1, tr(app, "of"), n)).size(14.5));
            if ui.add_sized([32.0, 32.0], egui::Button::new("›")).clicked() {
                let _ = app.run(if app.ui.standard.assembly.spread { "view.nextSpread" } else { "view.nextPage" }, json!({}));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(10.0);
                if ui.add_sized([34.0, 32.0], egui::Button::new("⛶")).on_hover_text(tr(app, "Fit the page")).clicked() {
                    let _ = app.run("view.fitPage", json!({}));
                }
                ui.menu_button(RichText::new(format!("{}%  ⌄", app.view().map_or(100, |v| (v.zoom * 100.0).round() as i32))).size(14.5), |ui| {
                    for z in [25, 50, 75, 100, 150, 200] {
                        if ui.button(format!("{z}%")).clicked() {
                            let _ = app.run("view.zoom", json!({"zoom": f64::from(z) / 100.0}));
                            ui.close();
                        }
                    }
                });
            });
        });
        egui::Panel::bottom("cindrix_asm_strip").exact_size(112.0).frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(12, 6))).show(ui, |ui| {
            crate::panels::pages::strip(app, ui, 66.0, true);
        });
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(skin::BG).inner_margin(egui::Margin::same(8))).show(ui, |ui| super::clean_canvas(app, ui));
    });
}

fn field(ui: &mut Ui, label: &str) {
    ui.label(RichText::new(label).size(13.0).color(skin::TEXT));
}

fn settings(app: &mut DesignApp, ui: &mut Ui) {
    skin::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        skin::section(ui, "asm_settings", &tr(app, "Publication Settings"), true, |ui| {
            field(ui, &tr(app, "Book title"));
            ui.add_sized([ui.available_width(), 34.0], egui::TextEdit::singleline(&mut app.ui.standard.assembly.title).margin(vec2(10.0, 8.0)));
            ui.add_space(6.0);
            field(ui, &tr(app, "Publication theme"));
            let themes = app.ui.standard.assembly.themes.clone();
            let cur = themes.iter().find(|t| t.0 == app.ui.standard.assembly.theme).cloned().unwrap_or_default();
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
            ui.painter().rect(r, 6.0, skin::INPUT, Stroke::new(1.0, skin::BORDER), egui::StrokeKind::Inside);
            ui.painter().rect_filled(Rect::from_min_size(r.min + vec2(5.0, 5.0), vec2(48.0, 48.0)), 4.0, Color32::from_rgb(0x2b, 0x44, 0x63));
            ui.painter().text(r.min + vec2(29.0, 29.0), Align2::CENTER_CENTER, "▤", FontId::proportional(22.0), skin::TEXT);
            ui.painter().text(r.min + vec2(64.0, 19.0), Align2::LEFT_CENTER, &cur.1, FontId::proportional(15.5), Color32::WHITE);
            let sub: String = cur.2.chars().take(34).collect();
            ui.painter().text(r.min + vec2(64.0, 40.0), Align2::LEFT_CENTER, sub, FontId::proportional(12.0), skin::WEAK);
            ui.painter().text(r.right_center() - vec2(14.0, 0.0), Align2::CENTER_CENTER, "⌄", FontId::proportional(16.0), skin::TEXT);
            egui::Popup::menu(&resp).width(r.width()).show(|ui| {
                for (id, name, desc) in &themes {
                    if ui.selectable_label(*id == app.ui.standard.assembly.theme, format!("{name} — {desc}")).clicked() {
                        app.ui.standard.assembly.theme = id.clone();
                        app.ui.standard.assembly.assembled = None;
                    }
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 10.0) / 2.0;
                ui.vertical(|ui| {
                    ui.set_width(w);
                    field(ui, &tr(app, "Page size"));
                    let items: Vec<String> = PAGE_SIZES.iter().map(|(l, ..)| tr(app, l)).collect();
                    let i = skin::pick(ui, "asm_page", &tr(app, "Page size"), &items, app.ui.standard.assembly.page_size);
                    app.ui.standard.assembly.page_size = i;
                });
                ui.vertical(|ui| {
                    ui.set_width(w);
                    field(ui, &tr(app, "Body layout"));
                    let items: Vec<String> = LAYOUTS.iter().map(|(l, _)| tr(app, l)).collect();
                    let i = skin::pick(ui, "asm_layout", &tr(app, "Body layout"), &items, app.ui.standard.assembly.layout);
                    app.ui.standard.assembly.layout = i;
                });
            });
        });
    });
}

fn composition(app: &mut DesignApp, ui: &mut Ui) {
    skin::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        skin::section(ui, "asm_auto", &tr(app, "Automatic Composition"), true, |ui| {
            let labels = ["Automatic pagination", "Intelligent table placement", "Table continuation across pages", "Generate table of contents", "Create chapter openers", "Add running headers and footers", "Apply theme styles and formatting"];
            let a = &mut app.ui.standard.assembly;
            let lang = app.ui.language.clone();
            let flags: [&mut bool; 7] = [&mut a.pagination, &mut a.tables, &mut a.tables_cont, &mut a.toc, &mut a.openers, &mut a.headers, &mut a.styles];
            for (flag, label) in flags.into_iter().zip(labels) {
                ui.checkbox(flag, RichText::new(crate::i18n::tr(&lang, label)).size(14.0));
            }
        });
    });
}

fn progress(app: &mut DesignApp, ui: &mut Ui) {
    let a = &app.ui.standard.assembly;
    let theme_name = a.themes.iter().find(|t| t.0 == a.theme).map(|t| t.1.clone()).unwrap_or_default();
    let sections = (0..3).filter(|s| a.chapters.iter().any(|c| c.section == *s)).count();
    let done = [!a.chapters.is_empty(), !a.chapters.is_empty(), a.assembled.is_some(), a.assembled.is_some(), a.assembled.is_some()];
    let pages = a.assembled.as_ref().map_or(0, |p| p.0);
    let labels = [
        format!("{} ({} {})", tr(app, "Manuscript imported"), a.chapters.len(), tr(app, "files")),
        format!("{} ({} {})", tr(app, "Book structure organized"), sections, tr(app, "sections")),
        format!("{} ({theme_name})", tr(app, "Theme applied")),
        if pages > 0 { format!("{} ({pages} {})", tr(app, "Pages composed"), tr(app, "pages")) } else { tr(app, "Composing pages") },
        tr(app, "Finalizing publication"),
    ];
    let frac = done.iter().filter(|d| **d).count() as f32 / 5.0;
    let err = a.error.clone();
    let warnings = a.warnings.clone();
    skin::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(tr(app, "Assembly Progress")).size(17.0).strong().color(Color32::WHITE));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let w = ui.available_width() - 50.0;
            let (r, _) = ui.allocate_exact_size(vec2(w, 12.0), Sense::hover());
            ui.painter().rect_filled(r, 6.0, Color32::from_rgb(0x3a, 0x40, 0x4a));
            ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * frac, r.height())), 6.0, skin::ACCENT);
            ui.label(RichText::new(format!("{}%", (frac * 100.0).round() as i32)).size(14.5).strong());
        });
        ui.add_space(6.0);
        for (d, l) in done.iter().zip(labels) {
            ui.horizontal(|ui| {
                ui.label(RichText::new(if *d { "✔" } else { "○" }).size(16.0).color(if *d { skin::OK } else { skin::WEAK }));
                ui.label(RichText::new(l).size(14.0).color(if *d { skin::TEXT } else { skin::WEAK }));
            });
        }
        if let Some(e) = err {
            ui.add_space(6.0);
            ui.label(RichText::new(e).size(13.0).color(Color32::from_rgb(0xff, 0x8a, 0x80)));
        }
        for w in warnings {
            ui.label(RichText::new(format!("⚠ {w}")).size(12.5).color(Color32::from_rgb(0xff, 0xc1, 0x07)));
        }
    });
}

/// Reads each chapter's state against its manuscript file from the open book.
fn check_revisions(app: &mut DesignApp) {
    let rows = match app.run("publication.manuscript", json!({})) {
        Ok(r) if r["assembled"] == true => r["chapters"]
            .as_array()
            .map(|a| a.iter().map(|c| Rev { source: c["source"].as_str().unwrap_or("").into(), title: c["title"].as_str().unwrap_or("").into(), state: c["state"].as_str().unwrap_or("").into(), detail: String::new() }).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    app.ui.standard.assembly.revision = Some(rows);
}

/// Brings revised manuscript files into the open book without overwriting manual work; conflicts are listed, never
/// resolved silently.
fn update_from_manuscripts(app: &mut DesignApp, overwrite: Option<String>) {
    let mut p = json!({});
    if let Some(o) = overwrite {
        p["overwrite"] = json!([o]);
    }
    match app.run("publication.revise", p) {
        Ok(r) => {
            let n = |k: &str| r[k].as_u64().unwrap_or(0);
            let note = format!("{} {}  •  {} {}  •  {} {}  •  {} {}", n("updated"), tr(app, "updated"), n("conflicts"), tr(app, "conflicts"), n("kept"), tr(app, "kept with your edits"), n("added"), tr(app, "added"));
            app.ui.standard.assembly.revision_note = Some(note);
            app.ui.standard.assembly.warnings = r["warnings"].as_array().map(|w| w.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            app.ui.standard.assembly.error = None;
            app.ui.standard.assembly.confirm_replace = None;
            // The list shows what the book holds now, so a conflict stays visible until it is resolved.
            check_revisions(app);
        }
        Err(e) => app.ui.standard.assembly.error = Some(e),
    }
}

fn revisions(app: &mut DesignApp, ui: &mut Ui) {
    let assembled = app.session.active().is_some_and(|s| s.doc.manuscript.is_some());
    if !assembled {
        return;
    }
    if app.ui.standard.assembly.revision.is_none() {
        check_revisions(app);
    }
    let rows = app.ui.standard.assembly.revision.clone().unwrap_or_default();
    let note = app.ui.standard.assembly.revision_note.clone();
    let confirm = app.ui.standard.assembly.confirm_replace.clone();
    let mut act: Option<&str> = None;
    let mut replace: Option<String> = None;
    skin::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(tr(app, "Manuscript Revisions")).size(17.0).strong().color(Color32::WHITE));
        ui.label(RichText::new(tr(app, "Brings revised manuscript files into this book. Chapters you edited are never overwritten: a conflict is listed and left as it is.")).size(12.5).color(skin::WEAK));
        ui.add_space(4.0);
        for c in &rows {
            let (icon, color, what) = match c.state.as_str() {
                "unchanged" | "notInList" => ("✔", skin::OK, "Up to date"),
                "sourceChanged" | "updated" | "added" => ("●", skin::ACCENT, "Manuscript changed: can update"),
                "manualEdits" | "keptManualEdits" => ("✎", skin::TEXT, "Edited in the book: kept"),
                "manualEditsAndSourceChanged" | "conflict" => ("⚠", Color32::from_rgb(0xff, 0xc1, 0x07), "Conflict: edited here and changed in the manuscript"),
                _ => ("⚠", Color32::from_rgb(0xff, 0x8a, 0x80), "Cannot check"),
            };
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(icon).size(15.0).color(color));
                ui.label(RichText::new(if c.title.is_empty() { name_of(&c.source) } else { c.title.clone() }).size(13.5).color(Color32::WHITE));
                ui.label(RichText::new(tr(app, what)).size(12.5).color(skin::WEAK));
            });
            if !c.detail.is_empty() && c.state == "conflict" {
                ui.label(RichText::new(&c.detail).size(11.5).color(skin::WEAK));
            }
            if matches!(c.state.as_str(), "manualEditsAndSourceChanged" | "conflict") {
                ui.horizontal(|ui| {
                    ui.add_space(20.0);
                    if confirm.as_deref() == Some(c.source.as_str()) {
                        if ui.button(tr(app, "Replace my edits (undo restores them)")).clicked() {
                            replace = Some(c.source.clone());
                        }
                    } else if ui.small_button(tr(app, "Use the manuscript version…")).clicked() {
                        replace = Some(String::new() + "?" + &c.source);
                    }
                });
            }
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button(tr(app, "Check for changes")).clicked() {
                act = Some("check");
            }
            if skin::primary(ui, &tr(app, "Update from manuscripts"), vec2(190.0, 34.0)).clicked() {
                act = Some("update");
            }
        });
        if let Some(n) = note {
            ui.label(RichText::new(n).size(12.5).color(skin::TEXT));
        }
    });
    ui.add_space(8.0);
    match (act, replace) {
        (Some("check"), _) => {
            app.ui.standard.assembly.revision_note = None;
            check_revisions(app);
        }
        (Some("update"), _) => update_from_manuscripts(app, None),
        (_, Some(src)) if src.starts_with('?') => app.ui.standard.assembly.confirm_replace = Some(src[1..].to_string()),
        (_, Some(src)) => update_from_manuscripts(app, Some(src)),
        _ => {}
    }
}
