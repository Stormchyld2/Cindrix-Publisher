//! The Assembly workspace (mockup `01-Assembly.png`): the five-step rail, Book Structure, Book Preview, Publication
//! Settings, Automatic Composition and Assembly Progress. Assemble Book runs the engine's `publication.assemble`
//! command, so the same assembly is available from the CLI and MCP. The three side trays collapse on their own.

use egui::{Align, Align2, Color32, FontId, Layout, Rect, RichText, Sense, Stroke, Ui, vec2};
use serde_json::{Value, json};

use super::structure::{self, Structure};
use super::tray::{self, Spec};
use super::{StandardPanels, skin};
use crate::DesignApp;

const PAGE_SIZES: [(&str, f64, f64); 6] = [
    ("Theme default", 0.0, 0.0),
    ("8.5 × 11 in (Letter)", 612.0, 792.0),
    ("A4", 595.28, 841.89),
    ("6 × 9 in (Trade)", 432.0, 648.0),
    ("5.5 × 8.5 in (Digest)", 396.0, 612.0),
    ("A5", 419.53, 595.28),
];
const LAYOUTS: [(&str, u64); 3] = [("Theme default", 0), ("Single column", 1), ("Two columns", 2)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Error,
    Warning,
    NotChecked,
    Passed,
}

/// One result of Validate: what was found (or checked, or could not be checked).
#[derive(Clone, Debug)]
pub struct Finding {
    pub level: Level,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct AssemblyState {
    pub title: String,
    pub theme: String,
    pub page_size: usize,
    pub layout: usize,
    pub structure: Structure,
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
    theme_versions: Vec<(String, String)>,
    /// The book record last written to the document (or read from it), to write only on change.
    pub record_cache: Option<String>,
    /// The document the book record belongs to (see `book_record::track`).
    pub doc_key: Option<String>,
    pub spread: bool,
    /// The centre shows the composed pages (when the book is assembled) rather than the manuscript text.
    pub pages_view: bool,
    pub preview_cache: Option<(String, Value)>,
    /// What Validate found, and which book (by page count) it was run against.
    pub findings: Option<Vec<Finding>>,
    /// Validate just ran: the next frame scrolls its card into view.
    pub show_findings: bool,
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
            structure: Structure::default(),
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
            theme_versions: Vec::new(),
            record_cache: None,
            doc_key: None,
            spread: true,
            pages_view: false,
            preview_cache: None,
            findings: None,
            show_findings: false,
            revision: None,
            revision_note: None,
            confirm_replace: None,
        }
    }
}

impl AssemblyState {
    pub fn theme_version(&self, id: &str) -> String {
        self.theme_versions.iter().find(|t| t.0 == id).map(|t| t.1.clone()).unwrap_or_default()
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

fn tr(app: &DesignApp, s: &str) -> String {
    crate::i18n::tr(&app.ui.language, s).to_string()
}

pub(crate) fn load_themes(app: &mut DesignApp) {
    if !app.ui.standard.assembly.themes.is_empty() {
        return;
    }
    refresh_themes(app);
}

/// Reads the publication themes the engine finds (built in, and every folder in the PublicationThemes folder).
impl AssemblyState {
    /// The themes found, as (id, name, description).
    pub fn theme_list(&self) -> &[(String, String, String)] {
        &self.themes
    }
}

pub(crate) fn refresh_themes(app: &mut DesignApp) {
    // The starter themes are written once as ordinary folders, so they can be edited or deleted like any other.
    let _ = app.run("publication.theme.starters", json!({}));
    if let Ok(v) = app.run("publication.themes", json!({})) {
        app.ui.standard.assembly.theme_versions = v["themes"].as_array().map(|a| a.iter().map(|t| (t["id"].as_str().unwrap_or("").to_string(), t["version"].as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
        app.ui.standard.assembly.themes = v["themes"]
            .as_array()
            .map(|a| a.iter().map(|t| (t["id"].as_str().unwrap_or("").to_string(), t["name"].as_str().unwrap_or("").to_string(), t["description"].as_str().unwrap_or("").to_string())).collect())
            .unwrap_or_default();
    }
}

pub(crate) fn assemble_now(app: &mut DesignApp) {
    assemble(app);
}

/// After the Book Structure was rebuilt from a saved book: themes and each chapter's page.
pub(crate) fn after_restore(app: &mut DesignApp) {
    load_themes(app);
    refresh_chapter_pages(app);
}

fn assemble(app: &mut DesignApp) {
    let a = app.ui.standard.assembly.clone();
    if a.structure.entries.is_empty() {
        app.ui.standard.assembly.error = Some(tr(app, "Import a manuscript first: there are no chapters in the book."));
        return;
    }
    let (files, order) = match a.structure.plan() {
        Ok(p) => p,
        Err(e) => {
            app.ui.standard.assembly.error = Some(e);
            return;
        }
    };
    let mut p = json!({"files": files, "order": order, "theme": a.theme, "toc": a.toc && a.pagination, "tableSpan": a.tables, "tableContinue": a.tables_cont, "chapterOpeners": a.openers, "runningLines": a.headers, "themeStyles": a.styles});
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
            let key = super::book_record::key_of(app);
            let st = &mut app.ui.standard.assembly;
            st.assembled = Some((r["pages"].as_u64().unwrap_or(0) as usize, a.theme.clone()));
            st.warnings = r["warnings"].as_array().map(|w| w.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            st.error = None;
            st.findings = None;
            st.revision = None;
            st.pages_view = true;
            st.record_cache = None;
            st.doc_key = key;
            refresh_chapter_pages(app);
            go_to_selected(app);
        }
        Err(e) => app.ui.standard.assembly.error = Some(e),
    }
}

/// Where each chapter of the assembled book starts, for jumping to it from the structure.
fn refresh_chapter_pages(app: &mut DesignApp) {
    let titles: Vec<String> = {
        let st = &app.ui.standard.assembly.structure;
        st.entries.iter().map(|e| st.title(e)).collect()
    };
    let found = app.run("publication.chapterPages", json!({"titles": titles})).ok();
    let pages: Vec<Option<usize>> = found.as_ref().and_then(|f| f["chapters"].as_array()).map(|a| a.iter().map(|c| c["page"].as_u64().map(|p| p as usize)).collect()).unwrap_or_default();
    // Stored in book order of the entries as listed.
    app.ui.standard.assembly.structure.pages = pages;
}

/// Shows the selected chapter's first page in the composed book.
fn go_to_selected(app: &mut DesignApp) {
    let st = &app.ui.standard.assembly.structure;
    let page = st.selected.and_then(|i| st.pages.get(i).copied().flatten());
    if let Some(p) = page {
        let _ = app.run("view.goToPage", json!({"page": p}));
    }
}

/// The Import Manuscript button, the folder button and a dropped file all run this command, so the CLI-style
/// automation interface does what the buttons do.
pub(crate) fn import_command(app: &mut DesignApp, paths: Vec<String>) -> Result<Value, String> {
    app.ui.standard.workspace = super::Workspace::Assembly;
    app.ui.standard.mode = true;
    structure::import_paths(app, &paths)
}


pub(crate) fn structure_json(app: &DesignApp) -> Value {
    let st = &app.ui.standard.assembly.structure;
    json!({
        "entries": st.entries.iter().enumerate().map(|(i, e)| json!({"index": i, "title": st.title(e), "section": e.section, "source": st.sources[e.src].name, "meta": st.meta(e), "selected": st.selected == Some(i)})).collect::<Vec<_>>(),
        "leftOut": st.left_out.iter().map(|e| st.title(e)).collect::<Vec<_>>(),
        "sources": st.sources.iter().map(|s| json!({"name": s.name, "kind": s.kind, "whole": s.whole, "warnings": s.warnings})).collect::<Vec<_>>(),
        "assembled": app.ui.standard.assembly.assembled.is_some(),
    })
}

pub(crate) fn structure_command(app: &mut DesignApp, id: &str, p: &Value) -> Result<Value, String> {
    let idx = |k: &str| p.get(k).and_then(Value::as_u64).map(|v| v as usize);
    let a = &mut app.ui.standard.assembly;
    let sel = idx("index").or(a.structure.selected);
    match id {
        "assembly.select" => {
            let i = idx("index").filter(|i| *i < a.structure.entries.len()).ok_or("`index` is not a chapter of the book")?;
            a.structure.selected = Some(i);
            a.preview_cache = None;
            if a.assembled.is_some() {
                go_to_selected(app);
            }
        }
        "assembly.move" => {
            let i = sel.filter(|i| *i < a.structure.entries.len()).ok_or("select a chapter first")?;
            a.structure.selected = Some(i);
            match p.get("direction").and_then(Value::as_str) {
                Some("up") => a.structure.move_by(false),
                Some("down") => a.structure.move_by(true),
                _ => {
                    let section = idx("section").unwrap_or(a.structure.entries[i].section).min(2);
                    a.structure.move_to(i, section, idx("position").unwrap_or(usize::MAX));
                }
            }
            a.assembled = None;
        }
        "assembly.remove" => {
            let i = sel.filter(|i| *i < a.structure.entries.len()).ok_or("select a chapter first")?;
            a.structure.remove(i);
            a.assembled = None;
        }
        "assembly.restore" => {
            let i = idx("index").filter(|i| *i < a.structure.left_out.len()).ok_or("`index` is not a left-out chapter")?;
            a.structure.restore(i);
            a.assembled = None;
        }
        "assembly.setSection" => {
            let i = sel.filter(|i| *i < a.structure.entries.len()).ok_or("select a chapter first")?;
            a.structure.set_section(i, idx("section").ok_or("`section` is 0, 1 or 2")?.min(2));
            a.assembled = None;
        }
        "assembly.readAs" => {
            let src = match p.get("source") {
                Some(Value::Number(n)) => n.as_u64().map(|v| v as usize),
                Some(Value::String(s)) => a.structure.sources.iter().position(|x| &x.name == s),
                _ => None,
            }
            .filter(|i| *i < a.structure.sources.len())
            .ok_or("`source` names a file in the book")?;
            a.structure.set_whole(src, p.get("whole").and_then(Value::as_bool).unwrap_or(true));
            a.assembled = None;
        }
        "assembly.validate" => {
            validate_book(app);
            let f = app.ui.standard.assembly.findings.clone().unwrap_or_default();
            let n = |l: Level| f.iter().filter(|x| x.level == l).count();
            let name = |l: Level| match l {
                Level::Error => "error",
                Level::Warning => "warning",
                Level::NotChecked => "notChecked",
                Level::Passed => "passed",
            };
            return Ok(json!({"errors": n(Level::Error), "warnings": n(Level::Warning), "notChecked": n(Level::NotChecked), "passed": n(Level::Passed), "findings": f.iter().map(|x| json!({"level": name(x.level), "text": x.text})).collect::<Vec<_>>()}));
        }
        _ => preview_action(app),
    }
    Ok(structure_json(app))
}

pub fn show(app: &mut DesignApp, ui: &mut Ui) {
    load_themes(app);
    header(app, ui);
    let steps_spec = Spec {
        id: "cindrix_asm_steps",
        label: "Workflow",
        glyph: "①",
        right: false,
        width: 212.0,
        range: None,
        margin: egui::Margin { left: 8, right: 4, top: 8, bottom: 8 },
        open: |p: &StandardPanels| p.asm_steps_open,
        set: |p: &mut StandardPanels, v| p.asm_steps_open = v,
    };
    tray::show(app, ui, &steps_spec, steps);
    let structure_spec = Spec {
        id: "cindrix_asm_structure",
        label: "Book Structure",
        glyph: "▤",
        right: false,
        width: 318.0,
        range: Some((260.0, 460.0)),
        margin: egui::Margin { left: 4, right: 4, top: 8, bottom: 12 },
        open: |p: &StandardPanels| p.asm_structure_open,
        set: |p: &mut StandardPanels, v| p.asm_structure_open = v,
    };
    tray::show(app, ui, &structure_spec, structure::tray);
    let settings_spec = Spec {
        id: "cindrix_asm_right",
        label: "Publication Settings",
        glyph: "⚙",
        right: true,
        width: 382.0,
        range: Some((300.0, 520.0)),
        margin: egui::Margin { left: 4, right: 10, top: 8, bottom: 12 },
        open: |p: &StandardPanels| p.asm_settings_open,
        set: |p: &mut StandardPanels, v| p.asm_settings_open = v,
    };
    tray::show(app, ui, &settings_spec, |app, ui| {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            settings(app, ui);
            ui.add_space(8.0);
            revisions(app, ui);
            composition(app, ui);
            ui.add_space(8.0);
            validation(app, ui);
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
                let n = a.structure.entries.len();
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
                if ui.add_sized([112.0, 42.0], egui::Button::new(RichText::new(format!("◉  {}", tr(app, "Preview"))).size(15.0))).on_hover_text(tr(app, "Show the selected chapter: its pages when the book is assembled, its text before")).clicked() {
                    preview_action(app);
                }
                if ui.add_sized([118.0, 42.0], egui::Button::new(RichText::new(format!("✓  {}", tr(app, "Validate"))).size(15.0))).on_hover_text(tr(app, "Check the manuscript, the structure and, once assembled, the pages")).clicked() {
                    validate_book(app);
                }
                if ui.add_sized([100.0, 42.0], egui::Button::new(RichText::new(format!("▣  {}", tr(app, "Save"))).size(15.0))).clicked() {
                    let _ = app.run("app.save", json!({}));
                }
            });
        });
    });
}

/// The Preview button: the centre shows what the book will contain, from the selected chapter.
fn preview_action(app: &mut DesignApp) {
    let a = &mut app.ui.standard.assembly;
    if a.structure.selected.is_none() && !a.structure.entries.is_empty() {
        a.structure.selected = Some(0);
    }
    let assembled = a.assembled.is_some() && app.session.active().is_some();
    app.ui.standard.assembly.pages_view = assembled;
    if assembled {
        go_to_selected(app);
    }
}

fn steps(app: &mut DesignApp, ui: &mut Ui) {
    let a = &app.ui.standard.assembly;
    let have_doc = app.session.active().is_some();
    let n = a.structure.entries.len();
    let defs: [(&str, &str, bool, bool); 5] = [
        ("Manuscript", "Import your content", n > 0, n == 0),
        ("Structure", "Organize chapters", n > 0, n > 0 && a.assembled.is_none()),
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
        Some(1) => app.ui.standard.panels.asm_structure_open = true,
        Some(2) => app.ui.standard.panels.asm_settings_open = true,
        Some(3) => assemble(app),
        Some(4) => {
            validate_book(app);
        }
        _ => {}
    }
}

fn preview(app: &mut DesignApp, ui: &mut Ui) {
    skin::panel_frame().inner_margin(egui::Margin::same(0)).show(ui, |ui| {
        ui.set_min_height(ui.available_height());
        ui.set_width(ui.available_width());
        let assembled = app.ui.standard.assembly.assembled.is_some() && app.session.active().is_some();
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.label(RichText::new(tr(app, "Book Preview")).size(17.0).strong().color(Color32::WHITE));
            if assembled {
                ui.add_space(16.0);
                let pages = app.ui.standard.assembly.pages_view;
                for (is_pages, label) in [(true, "Pages"), (false, "Manuscript")] {
                    if ui.selectable_label(pages == is_pages, tr(app, label)).clicked() {
                        app.ui.standard.assembly.pages_view = is_pages;
                    }
                }
            }
        });
        ui.separator();
        if !assembled || !app.ui.standard.assembly.pages_view {
            structure::manuscript_preview(app, ui);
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

// ---------------------------------------------------------------------------------------------------------------
// Validate

/// Real checks only. What has no check says so ("Not checked"); success is shown only for what was run.
fn validate_book(app: &mut DesignApp) {
    let mut out: Vec<Finding> = Vec::new();
    let mut push = |level: Level, text: String| out.push(Finding { level, text });
    let a = app.ui.standard.assembly.clone();
    let st = &a.structure;
    if st.entries.is_empty() {
        push(Level::Error, tr(app, "There are no chapters in the book. Import a manuscript."));
    } else {
        push(Level::Passed, format!("{} {}", st.entries.len(), tr(app, "chapters in the book, each read from its manuscript file")));
        match st.plan() {
            Ok(_) => push(Level::Passed, tr(app, "The order shown is the order the book will be assembled in")),
            Err(e) => push(Level::Error, e),
        }
    }
    for s in &st.sources {
        for w in &s.warnings {
            push(Level::Warning, format!("{}: {w}", s.name));
        }
    }
    let empty: Vec<String> = st.entries.iter().filter(|e| st.sources[e.src].segs.get(e.seg.unwrap_or(usize::MAX)).map_or(st.sources[e.src].words, |g| g.words) == 0).map(|e| st.title(e)).collect();
    for t in &empty {
        push(Level::Error, format!("\"{t}\" has no text."));
    }
    let mut seen: Vec<String> = Vec::new();
    for e in &st.entries {
        let t = st.title(e);
        if seen.contains(&t) {
            push(Level::Warning, format!("{} \"{t}\".", tr(app, "Two chapters are titled")));
        }
        seen.push(t);
    }
    let numbers: Vec<u64> = st.ordered().iter().filter(|e| e.section == 1).filter_map(|e| e.seg.and_then(|i| st.sources[e.src].segs.get(i)).and_then(|g| g.number)).collect();
    if numbers.len() > 1 {
        let ok = numbers.windows(2).all(|w| w[1] == w[0] + 1);
        if ok {
            push(Level::Passed, format!("{} {} {} {}", tr(app, "Chapter numbers run"), numbers[0], tr(app, "to"), numbers[numbers.len() - 1]));
        } else {
            push(Level::Warning, format!("{}: {}", tr(app, "Chapter numbers are not in sequence"), numbers.iter().map(u64::to_string).collect::<Vec<_>>().join(", ")));
        }
    }
    if !st.left_out.is_empty() {
        push(Level::Warning, format!("{} {}: {}", st.left_out.len(), tr(app, "chapter(s) are left out of the book"), st.left_out.iter().map(|e| st.title(e)).collect::<Vec<_>>().join("; ")));
    }
    if a.themes.iter().any(|t| t.0 == a.theme) {
        push(Level::Passed, tr(app, "The publication theme is installed and valid"));
    } else {
        push(Level::Error, tr(app, "The chosen publication theme is not installed."));
    }
    // The composed pages: only when there are pages.
    let composed = a.assembled.is_some() && app.session.active().is_some();
    if composed {
        match app.run("preflight.run", json!({})) {
            Ok(r) => {
                let issues = r["issues"].as_array().cloned().unwrap_or_default();
                if issues.is_empty() {
                    out.push(Finding { level: Level::Passed, text: tr(app, "Preflight ran on the composed pages: no overset text, table, link, font or colour problems") });
                }
                for i in issues {
                    let level = if i["severity"] == "error" { Level::Error } else { Level::Warning };
                    let page = i["page"].as_u64().map(|p| format!(" (page {})", p + 1)).unwrap_or_default();
                    out.push(Finding { level, text: format!("{}{page}", i["message"].as_str().unwrap_or("")) });
                }
            }
            Err(e) => out.push(Finding { level: Level::Error, text: format!("Preflight could not run: {e}") }),
        }
    } else {
        out.push(Finding { level: Level::NotChecked, text: tr(app, "Composed pages (overset text, tables, fonts, artwork, colour): not checked until the book is assembled") });
    }
    out.push(Finding { level: Level::NotChecked, text: tr(app, "Cross-references: no check exists yet") });
    out.push(Finding { level: Level::NotChecked, text: tr(app, "Margins and overlaps: no check exists yet") });
    app.ui.standard.assembly.findings = Some(out);
    app.ui.standard.assembly.show_findings = true;
}

fn validation(app: &mut DesignApp, ui: &mut Ui) {
    let Some(f) = app.ui.standard.assembly.findings.clone() else { return };
    let card = skin::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let count = |l: Level| f.iter().filter(|x| x.level == l).count();
        ui.label(RichText::new(tr(app, "Validation")).size(17.0).strong().color(Color32::WHITE));
        ui.label(RichText::new(format!("{} {}  ·  {} {}  ·  {} {}", count(Level::Error), tr(app, "errors"), count(Level::Warning), tr(app, "warnings"), count(Level::NotChecked), tr(app, "not checked"))).size(12.5).color(skin::TEXT));
        ui.add_space(4.0);
        for (level, glyph, color) in [(Level::Error, "✖", Color32::from_rgb(0xff, 0x8a, 0x80)), (Level::Warning, "⚠", Color32::from_rgb(0xff, 0xc1, 0x07)), (Level::NotChecked, "○", skin::WEAK), (Level::Passed, "✔", skin::OK)] {
            for x in f.iter().filter(|x| x.level == level) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(glyph).size(14.0).color(color));
                    ui.label(RichText::new(&x.text).size(12.5).color(if level == Level::Passed { skin::WEAK } else { skin::TEXT }));
                });
            }
        }
    });
    if std::mem::take(&mut app.ui.standard.assembly.show_findings) {
        card.response.scroll_to_me(Some(egui::Align::TOP));
    }
    ui.add_space(8.0);
}

/// Theme management in Standard Mode: reread the list, add a theme folder, open the themes folder.
fn theme_tools(app: &mut DesignApp, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        if ui.small_button(tr(app, "Refresh")).on_hover_text(tr(app, "Look for theme folders again")).clicked() {
            let _ = app.run("assembly.refreshThemes", json!({}));
        }
        if ui.small_button(tr(app, "Add theme folder…")).on_hover_text(tr(app, "Choose a folder that holds a theme.json; it is copied into your themes folder")).clicked() {
            let _ = app.run("assembly.installTheme", json!({}));
        }
        if ui.small_button(tr(app, "Themes folder")).on_hover_text(tr(app, "Show the folder where themes live. A theme dropped in there appears after Refresh; no restart or rebuild")).clicked() {
            let _ = app.run("assembly.openThemesFolder", json!({}));
        }
    });
    ui.label(RichText::new(format!("{} {}", app.ui.standard.assembly.theme_list().len(), tr(app, "themes installed"))).size(11.5).color(skin::WEAK));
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
            ui.add_space(4.0);
            theme_tools(app, ui);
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
    let n = a.structure.entries.len();
    let sections = (0..3).filter(|s| a.structure.entries.iter().any(|c| c.section == *s)).count();
    let done = [n > 0, n > 0, a.assembled.is_some(), a.assembled.is_some(), a.assembled.is_some()];
    let pages = a.assembled.as_ref().map_or(0, |p| p.0);
    let labels = [
        format!("{} ({} {})", tr(app, "Manuscript imported"), a.structure.sources.len(), tr(app, "files")),
        format!("{} ({n} {}, {sections} {})", tr(app, "Book structure organized"), tr(app, "chapters"), tr(app, "sections")),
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
                ui.label(RichText::new(if c.title.is_empty() { structure::name_of(&c.source) } else { c.title.clone() }).size(13.5).color(Color32::WHITE));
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
