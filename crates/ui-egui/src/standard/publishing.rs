//! The Publishing workspace (mockup `04-Publishing.png`): the Publishing center with Preflight validation and Book
//! preview, the Validate / Prepare / Configure / Publish steps, and Export settings with the Publish button. Checks are
//! the engine's own `preflight.run`; output is `file.exportPdf`, so the CLI and MCP produce the same files.

use egui::{Align, Align2, Color32, FontId, Layout, RichText, Sense, Stroke, Ui, vec2};
use serde_json::json;

use super::skin;
use crate::DesignApp;

/// One validation category: its label, what a clean result means, the exact issue kinds the engine reports for it,
/// and what to say when no check exists for it. A category with no engine check (`none: Some(..)`) never shows
/// success: it shows "Not checked".
struct Check {
    label: &'static str,
    clean: &'static str,
    kinds: &'static [&'static str],
    none: Option<&'static str>,
}

const CHECKS: [Check; 8] = [
    Check { label: "Manuscript integrity", clean: "No overset or empty text frames", kinds: &["overset", "emptyText"], none: None },
    Check { label: "Table of contents", clean: "Matches the headings and pages", kinds: &["staleToc"], none: None },
    Check { label: "Tables", clean: "Tables fit their columns and pages", kinds: &["tableCellClipped", "tableOffPage", "tableOverflowsColumn", "tableOverlapsText", "tableTooNarrow"], none: None },
    Check { label: "Images and artwork", clean: "All links valid, resolution adequate", kinds: &["missingLink", "modifiedLink", "lowResolution", "unsupportedGraphicLayers"], none: None },
    Check { label: "Fonts", clean: "All fonts and glyphs used are available", kinds: &["missingFont", "missingFontStyle", "missingGlyphs", "unsupportedTypography"], none: None },
    Check { label: "Color management", clean: "No RGB colors in the document", kinds: &["rgbColor"], none: None },
    Check { label: "Page layout", clean: "", kinds: &[], none: Some("Margin and overlap checks are not available yet") },
    Check { label: "References and links", clean: "", kinds: &[], none: Some("Cross-reference checks are not available yet") },
];

const PRESETS: [&str; 3] = ["Press-ready (High quality)", "High quality print", "Smallest file"];

#[derive(Clone, Debug)]
pub struct Issue {
    pub severity: String,
    pub kind: String,
    pub message: String,
    pub page: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct PublishState {
    pub section: usize,
    pub print: bool,
    pub preset: usize,
    pub bleed: bool,
    pub convert_colors: bool,
    pub bookmarks: bool,
    pub optimize: bool,
    pub pdfa: bool,
    pub tagged: bool,
    pub toc: bool,
    pub checked: Option<Vec<Issue>>,
    pub prepared: bool,
    pub published: Option<String>,
    pub expanded: Option<usize>,
    pub history: Vec<String>,
    pub message: Option<String>,
}

impl Default for PublishState {
    fn default() -> Self {
        Self { section: 0, print: true, preset: 0, bleed: true, convert_colors: false, bookmarks: true, optimize: true, pdfa: false, tagged: false, toc: true, checked: None, prepared: false, published: None, expanded: None, history: Vec::new(), message: None }
    }
}

fn tr(app: &DesignApp, s: &str) -> String {
    crate::i18n::tr(&app.ui.language, s).to_string()
}

fn validate(app: &mut DesignApp) {
    match app.run("preflight.run", json!({})) {
        Ok(r) => {
            let issues = r["issues"]
                .as_array()
                .map(|a| a.iter().map(|i| Issue { severity: i["severity"].as_str().unwrap_or("warning").into(), kind: i["kind"].as_str().unwrap_or("").into(), message: i["message"].as_str().unwrap_or("").into(), page: i["page"].as_u64() }).collect())
                .unwrap_or_default();
            let p = &mut app.ui.standard.publish;
            p.checked = Some(issues);
            p.message = None;
        }
        Err(e) => app.ui.standard.publish.message = Some(e),
    }
}

fn prepare(app: &mut DesignApp) {
    // Contents and index: refreshed when the book has them, so page numbers match the final pagination.
    let has_toc = app.session.active().is_some_and(|st| !st.doc.tocs.is_empty());
    app.ui.standard.publish.message = None;
    if app.ui.standard.publish.toc
        && has_toc
        && let Err(e) = app.run("toc.update", json!({}))
    {
        app.ui.standard.publish.message = Some(format!("Table of contents: {e}"));
    }
    let has_index = app.session.active().is_some_and(|st| st.doc.index.is_some());
    if has_index && let Err(e) = app.run("index.update", json!({})) {
        app.ui.standard.publish.message = Some(format!("Index: {e}"));
    }
    app.ui.standard.publish.prepared = true;
}

fn publish(app: &mut DesignApp) {
    let p = app.ui.standard.publish.clone();
    let book_title = app.ui.standard.assembly.title.trim().to_string();
    let Some(st) = app.session.active() else { return };
    let base = st.path.clone().map(std::path::PathBuf::from);
    // The book's own title names the PDF, not the file it happens to be saved as.
    let title = if book_title.is_empty() { st.title() } else { book_title };
    let dir = base.as_ref().and_then(|b| b.parent().map(std::path::Path::to_path_buf)).unwrap_or_else(std::env::temp_dir);
    let stem: String = title.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '-' }).collect();
    let out = dir.join(format!("{} - {}.pdf", stem.trim(), if p.print { "print" } else { "digital" }));
    let mut params = json!({"path": out.to_string_lossy(), "onOverset": "refuse", "title": title});
    if p.print {
        params["bleed"] = json!(p.bleed);
        if p.preset == 0 {
            params["marks"] = json!({"crop": true, "bleed": true});
            params["standard"] = json!("x4");
        } else if p.preset == 2 {
            params["compression"] = json!({"color": {"downsample": "bicubic", "ppi": 150, "quality": "medium"}, "gray": {"downsample": "bicubic", "ppi": 150, "quality": "medium"}});
        }
        if p.optimize && p.preset != 2 {
            params["compression"] = json!({"color": {"downsample": "bicubic", "ppi": 300, "abovePpi": 450}, "gray": {"downsample": "bicubic", "ppi": 300, "abovePpi": 450}});
        }
        if p.convert_colors {
            params["output"] = json!({"conversion": "destination"});
        }
    } else {
        params["compression"] = json!({"color": {"downsample": "bicubic", "ppi": 150, "quality": "medium"}, "gray": {"downsample": "bicubic", "ppi": 150, "quality": "medium"}});
        params["pageLayout"] = json!("twoUpCover");
    }
    if p.pdfa {
        params["standard"] = json!("a2b");
    }
    params["bookmarksPanel"] = json!(p.bookmarks);
    params["tagged"] = json!(p.tagged);
    match app.run("file.exportPdf", params) {
        Ok(r) => {
            let note = format!("{} — {} {}", r["path"].as_str().unwrap_or(&out.to_string_lossy()), r["pages"].as_u64().unwrap_or(0), tr(app, "pages"));
            let warns: Vec<String> = r["warnings"].as_array().map(|w| w.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            let ps = &mut app.ui.standard.publish;
            ps.published = Some(note.clone());
            ps.history.insert(0, note);
            ps.message = if warns.is_empty() { None } else { Some(warns.join("\n")) };
        }
        Err(e) => app.ui.standard.publish.message = Some(e),
    }
}

pub fn show(app: &mut DesignApp, ui: &mut Ui) {
    if app.session.active().is_none() {
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(skin::BG)).show(ui, |ui| {
            let r = ui.max_rect();
            ui.painter().text(r.center(), Align2::CENTER_CENTER, tr(app, "Open or assemble a publication to check and publish it."), FontId::proportional(17.0), skin::WEAK);
        });
        return;
    }
    if app.ui.standard.publish.checked.is_none() {
        validate(app);
    }
    strip(app, ui);
    let nav_spec = super::tray::Spec {
        id: "cindrix_pub_nav",
        label: "Publishing steps",
        glyph: "≋",
        right: false,
        width: 224.0,
        range: None,
        margin: egui::Margin { left: 10, right: 6, top: 8, bottom: 8 },
        open: |p: &super::StandardPanels| p.pub_nav_open,
        set: |p: &mut super::StandardPanels, v| p.pub_nav_open = v,
    };
    super::tray::show(app, ui, &nav_spec, side_nav);
    let settings_spec = super::tray::Spec {
        id: "cindrix_pub_settings",
        label: "Export settings",
        glyph: "⚙",
        right: true,
        width: 342.0,
        range: Some((280.0, 460.0)),
        margin: egui::Margin { left: 6, right: 12, top: 8, bottom: 14 },
        open: |p: &super::StandardPanels| p.pub_settings_open,
        set: |p: &mut super::StandardPanels, v| p.pub_settings_open = v,
    };
    super::tray::show(app, ui, &settings_spec, settings);
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(skin::BG).inner_margin(egui::Margin::symmetric(8, 8))).show(ui, |ui| center(app, ui));
}

fn strip(app: &mut DesignApp, ui: &mut Ui) {
    egui::Panel::top("cindrix_pub_strip").exact_size(62.0).frame(egui::Frame::NONE.fill(skin::BG).inner_margin(egui::Margin::symmetric(12, 6))).show(ui, |ui| {
        skin::panel_frame().inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new("📖").size(24.0));
                let title = app.session.active().map(|d| d.title()).unwrap_or_default();
                ui.label(RichText::new(title).size(18.5).strong().color(Color32::WHITE));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.menu_button(RichText::new("•••").size(16.0), |ui| {
                        for (l, id) in [("Save", "app.save"), ("Save As…", "app.saveAs"), ("Document setup…", "layout.documentSetup")] {
                            if ui.button(tr(app, l)).clicked() {
                                let _ = app.run(id, json!({}));
                                ui.close();
                            }
                        }
                    });
                    let dirty = app.session.active().is_some_and(|d| d.is_dirty());
                    ui.label(RichText::new(if dirty { format!("● {}", tr(app, "Unsaved changes")) } else { format!("✓ {}", tr(app, "Saved")) }).size(14.0));
                });
            });
        });
    });
}

fn side_nav(app: &mut DesignApp, ui: &mut Ui) {
    ui.label(RichText::new(tr(app, "PUBLISHING")).size(11.0).color(skin::LABEL).strong().extra_letter_spacing(1.2));
    ui.add_space(6.0);
    for (i, (g, l)) in [("✓", "Publish book"), ("▤", "Validation report"), ("📖", "Book preview"), ("↺", "Export history")].iter().enumerate() {
        if nav_row(ui, g, &tr(app, l), app.ui.standard.publish.section == i) {
            app.ui.standard.publish.section = i;
        }
    }
    ui.add_space(14.0);
    ui.separator();
    ui.add_space(12.0);
    ui.label(RichText::new(tr(app, "OUTPUTS")).size(11.0).color(skin::LABEL).strong().extra_letter_spacing(1.2));
    ui.add_space(6.0);
    let print = app.ui.standard.publish.print;
    if nav_row(ui, "⎙", &tr(app, "Print edition"), false) {
        app.ui.standard.publish.print = true;
        app.ui.standard.publish.section = 0;
    }
    if nav_row(ui, "▯", &tr(app, "Digital edition"), false) {
        app.ui.standard.publish.print = false;
        app.ui.standard.publish.section = 0;
    }
    if nav_row(ui, "▣", &tr(app, "Package exports"), false) {
        let _ = app.run("app.packageDialog", json!({}));
    }
    let _ = print;
}

fn nav_row(ui: &mut Ui, glyph: &str, text: &str, on: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
    if on {
        ui.painter().rect(r, 7.0, Color32::from_rgb(0x1c, 0x45, 0x80), Stroke::new(1.0, skin::TAB_EDGE), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, 7.0, skin::CARD);
    }
    ui.painter().text(r.left_center() + vec2(20.0, 0.0), Align2::CENTER_CENTER, glyph, FontId::proportional(19.0), skin::TEXT);
    ui.painter().text(r.left_center() + vec2(42.0, 0.0), Align2::LEFT_CENTER, text, FontId::proportional(15.5), Color32::WHITE);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    resp.clicked()
}

fn center(app: &mut DesignApp, ui: &mut Ui) {
    let (chapters, pages, title) = {
        let st = app.session.active();
        (st.map_or(0, |s| s.doc.stories.values().map(|x| x.text.lines().filter(|_| false).count()).sum::<usize>()), st.map_or(0, |s| s.doc.pages().count()), st.map(|s| s.title()).unwrap_or_default())
    };
    let _ = chapters;
    let p = app.ui.standard.publish.clone();
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            skin::eyebrow(ui, &tr(app, "Output & Validation"));
            skin::heading(ui, &tr(app, "Publishing center"), 31.0);
            ui.label(RichText::new(format!("{title}  •  {pages} {}", tr(app, "pages"))).size(14.0).color(skin::TEXT));
        });
        let right = ui.max_rect().right();
        let top = ui.min_rect().top();
        let ok = p.checked.as_ref().is_some_and(|c| c.iter().all(|i| i.severity != "error"));
        let steps = [("Validate", p.checked.is_some() && ok), ("Prepare", p.prepared), ("Configure", p.checked.is_some()), ("Publish", p.published.is_some())];
        let pitch = 168.0;
        let x0 = right - 60.0 - pitch * 3.0;
        for (i, (l, done)) in steps.iter().enumerate() {
            let c = egui::pos2(x0 + pitch * i as f32, top + 26.0);
            if i > 0 {
                ui.painter().hline((c.x - pitch + 28.0)..=(c.x - 28.0), c.y, Stroke::new(2.0, if steps[i - 1].1 { skin::ACCENT } else { skin::BORDER }));
            }
            ui.painter().circle(c, 25.0, Color32::from_rgb(0x1a, 0x2f, 0x4d), Stroke::new(2.0, if *done { skin::ACCENT } else { skin::BORDER }));
            ui.painter().text(c, Align2::CENTER_CENTER, ["✓", "☰", "⚙", "▤"][i], FontId::proportional(21.0), skin::TEXT);
            ui.painter().text(c + vec2(0.0, 44.0), Align2::CENTER_CENTER, format!("{} {}", tr(app, l), if *done { "✔" } else { "" }), FontId::proportional(14.5), skin::TEXT);
        }
    });
    ui.add_space(10.0);
    match p.section {
        1 => preflight_card(app, ui, true),
        2 => preview_card(app, ui),
        3 => history(app, ui),
        _ => {
            let (w, h) = ((ui.available_width() - 14.0) * 0.455, ui.available_height());
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(vec2(w, h), egui::Layout::top_down(Align::Min), |ui| preflight_card(app, ui, false));
                let rest = ui.available_width();
                ui.allocate_ui_with_layout(vec2(rest, h), egui::Layout::top_down(Align::Min), |ui| preview_card(app, ui));
            });
        }
    }
}

fn preflight_card(app: &mut DesignApp, ui: &mut Ui, wide: bool) {
    let _ = wide;
    skin::panel_frame().inner_margin(egui::Margin::same(14)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(ui.available_height() - 6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("🛡").size(30.0).color(skin::WEAK));
            ui.vertical(|ui| {
                ui.label(RichText::new(tr(app, "Preflight validation")).size(18.5).strong().color(Color32::WHITE));
                ui.label(RichText::new(tr(app, "Verify the publication before export.")).size(13.5));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(tr(app, "Run checks")).clicked() {
                    validate(app);
                }
            });
        });
        ui.separator();
        let checked = app.ui.standard.publish.checked.clone();
        let Some(issues) = checked else {
            ui.add_space(20.0);
            ui.label(RichText::new(tr(app, "Run the checks to see what needs attention before you publish.")).color(skin::WEAK));
            return;
        };
        let has_toc = app.session.active().is_some_and(|st| !st.doc.tocs.is_empty());
        let mut used = vec![false; issues.len()];
        // (label, clean text, issues, state): `None` is a check that ran clean; Some(text) one that did not run.
        let mut rows: Vec<(String, String, Vec<usize>, Option<String>)> = Vec::new();
        for c in &CHECKS {
            let mine: Vec<usize> = issues.iter().enumerate().filter(|(_, x)| c.kinds.contains(&x.kind.as_str())).map(|(i, _)| i).collect();
            for i in &mine {
                used[*i] = true;
            }
            let skipped = match (c.none, c.label) {
                (Some(why), _) => Some(why.to_string()),
                (None, "Table of contents") if !has_toc => Some("This publication has no table of contents".to_string()),
                _ => None,
            };
            rows.push((c.label.to_string(), c.clean.to_string(), mine, skipped));
        }
        let rest: Vec<usize> = (0..issues.len()).filter(|i| !used[*i]).collect();
        if !rest.is_empty() {
            rows.push(("Other checks".into(), "Needs attention".into(), rest, None));
        }
        for (n, (label, ok_text, idx, skipped)) in rows.iter().enumerate() {
            let worst = idx.iter().map(|i| &issues[*i]).find(|x| x.severity == "error").or_else(|| idx.first().map(|i| &issues[*i]));
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
            let (glyph, col) = match worst.map(|w| w.severity.as_str()) {
                None if skipped.is_some() => ("–", skin::BORDER),
                None => ("✔", skin::OK),
                Some("error") => ("✖", Color32::from_rgb(0xe5, 0x5b, 0x4d)),
                Some(_) => ("⚠", Color32::from_rgb(0xf0, 0xb4, 0x29)),
            };
            ui.painter().circle_filled(r.left_center() + vec2(18.0, 0.0), 14.0, col);
            ui.painter().text(r.left_center() + vec2(18.0, 0.0), Align2::CENTER_CENTER, glyph, FontId::proportional(15.0), Color32::WHITE);
            ui.painter().text(r.left_center() + vec2(46.0, -10.0), Align2::LEFT_CENTER, tr(app, label), FontId::proportional(15.5), Color32::WHITE);
            let sub = match worst { None if skipped.is_some() => format!("{} — {}", tr(app, "Not checked"), tr(app, skipped.as_deref().unwrap_or(""))), None => tr(app, ok_text), Some(w) => format!("{} {}", idx.len(), if idx.len() == 1 { tr(app, "issue — click for the fix") } else { tr(app, "issues — click for the fixes") }).replace("{}", &w.message) };
            ui.painter().text(r.left_center() + vec2(46.0, 11.0), Align2::LEFT_CENTER, sub, FontId::proportional(12.5), skin::TEXT);
            ui.painter().text(r.right_center() - vec2(10.0, 0.0), Align2::CENTER_CENTER, "›", FontId::proportional(20.0), skin::TEXT);
            ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, skin::BORDER_SOFT));
            if resp.clicked() && !idx.is_empty() {
                let cur = app.ui.standard.publish.expanded;
                app.ui.standard.publish.expanded = if cur == Some(n) { None } else { Some(n) };
            }
            if app.ui.standard.publish.expanded == Some(n) {
                for i in idx {
                    let x = &issues[*i];
                    ui.horizontal(|ui| {
                        ui.add_space(46.0);
                        ui.vertical(|ui| {
                            ui.set_max_width(ui.available_width() - 10.0);
                            ui.label(RichText::new(&x.message).size(13.0));
                            if let Some(p) = x.page
                                && ui.link(format!("{} {p}", tr(app, "Go to page"))).clicked()
                            {
                                crate::canvas::go_to_page(app, (p as usize).saturating_sub(1));
                            }
                        });
                    });
                }
            }
        }
        ui.add_space(6.0);
        let errors = issues.iter().filter(|i| i.severity == "error").count();
        ui.horizontal(|ui| {
            let not_run = rows.iter().filter(|r| r.3.is_some()).count();
            let (txt, col) = if issues.is_empty() { (format!("{} • {not_run} {}", tr(app, "No issues in the checks that ran"), tr(app, "not checked")), skin::OK) } else { (format!("{} {} • {} {}", errors, tr(app, "errors"), issues.len() - errors, tr(app, "warnings")), Color32::from_rgb(0xf0, 0xb4, 0x29)) };
            ui.label(RichText::new(format!("{} {txt}", if issues.is_empty() { "✔" } else { "⚠" })).size(14.0).color(col));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(tr(app, "View report")).clicked() {
                    app.ui.standard.publish.section = 1;
                }
            });
        });
    });
}

fn preview_card(app: &mut DesignApp, ui: &mut Ui) {
    skin::panel_frame().inner_margin(egui::Margin::same(12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(ui.available_height() - 6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("📖").size(28.0).color(skin::WEAK));
            ui.vertical(|ui| {
                ui.label(RichText::new(tr(app, "Book preview")).size(18.5).strong().color(Color32::WHITE));
                ui.label(RichText::new(tr(app, "Review the composed publication.")).size(13.5));
            });
        });
        ui.separator();
        egui::Panel::bottom("cindrix_pub_nav_bar").exact_size(46.0).frame(egui::Frame::NONE).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                if ui.add_sized([34.0, 32.0], egui::Button::new("⏮")).clicked() {
                    crate::canvas::go_to_page(app, 0);
                }
                if ui.add_sized([34.0, 32.0], egui::Button::new("‹")).clicked() {
                    let _ = app.run("view.previousSpread", json!({}));
                }
                let (cur, n) = (crate::canvas::view::current_page(app).unwrap_or(0), app.session.active().map_or(0, |s| s.doc.pages().count()));
                ui.label(RichText::new(format!("{} {} {n}", cur + 1, tr(app, "of"))).size(14.0));
                if ui.add_sized([34.0, 32.0], egui::Button::new("›")).clicked() {
                    let _ = app.run("view.nextSpread", json!({}));
                }
                if ui.add_sized([34.0, 32.0], egui::Button::new("⏭")).clicked() {
                    crate::canvas::go_to_page(app, n.saturating_sub(1));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add_sized([34.0, 32.0], egui::Button::new("⛶")).clicked() {
                        let _ = app.run("view.fitSpread", json!({}));
                    }
                    if ui.add_sized([34.0, 32.0], egui::Button::new("＋")).clicked() {
                        let _ = app.run("view.zoomIn", json!({}));
                    }
                    ui.label(RichText::new(format!("{}%", app.view().map_or(100, |v| (v.zoom * 100.0).round() as i32))).size(14.0));
                    if ui.add_sized([34.0, 32.0], egui::Button::new("－")).clicked() {
                        let _ = app.run("view.zoomOut", json!({}));
                    }
                });
            });
        });
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(skin::BG)).show(ui, |ui| super::clean_canvas(app, ui));
    });
}

fn history(app: &mut DesignApp, ui: &mut Ui) {
    skin::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(tr(app, "Export history")).size(18.5).strong().color(Color32::WHITE));
        ui.separator();
        let h = app.ui.standard.publish.history.clone();
        if h.is_empty() {
            ui.label(RichText::new(tr(app, "Nothing exported in this session yet.")).color(skin::WEAK));
        }
        for line in h {
            ui.label(line);
        }
    });
}

fn settings(app: &mut DesignApp, ui: &mut Ui) {
    let size = app.session.active().and_then(|s| s.doc.pages().next().map(|(_, _, p)| (p.width, p.height)));
    skin::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(ui.available_height());
        ui.horizontal(|ui| {
            ui.label(RichText::new("⚙").size(26.0).color(skin::LABEL));
            ui.vertical(|ui| {
                ui.label(RichText::new(tr(app, "Export settings")).size(17.0).strong().color(Color32::WHITE));
                ui.label(RichText::new(tr(app, "Configure the publication output.")).size(12.5));
            });
        });
        ui.separator();
        ui.label(RichText::new(tr(app, "Output type")).size(13.5));
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 8.0) / 2.0;
            let print = app.ui.standard.publish.print;
            for (is_print, l) in [(true, "⎙  Print PDF"), (false, "▯  Digital PDF")] {
                if ui.add_sized([w, 38.0], egui::Button::new(RichText::new(l).size(14.5)).fill(if print == is_print { skin::TAB_FILL } else { skin::CARD })).clicked() {
                    app.ui.standard.publish.print = is_print;
                }
            }
        });
        let has_toc = app.session.active().is_some_and(|st| !st.doc.tocs.is_empty());
        let (l_preset, l_size, l_bleed, l_color) = (tr(app, "PDF preset"), tr(app, "Page size"), tr(app, "Bleed"), tr(app, "Color profile"));
        let ps = &mut app.ui.standard.publish;
        ui.add_space(6.0);
        ui.label(RichText::new(l_preset.clone()).size(13.5));
        let items: Vec<String> = PRESETS.iter().map(|p| (*p).to_string()).collect();
        ps.preset = skin::pick(ui, "pub_preset", &l_preset, &items, ps.preset);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width(ui.available_width() * 0.5 - 6.0);
                ui.label(RichText::new(l_size.clone()).size(13.5));
                let t = size.map_or("—".into(), |(w, h)| format!("{:.2} × {:.2} in", w / 72.0, h / 72.0));
                ui.add_enabled(false, egui::Button::new(t).min_size(vec2(ui.available_width(), 30.0)));
            });
            ui.vertical(|ui| {
                ui.label(RichText::new(l_bleed.clone()).size(13.5));
                let items = ["None".to_string(), "Document bleed".to_string()];
                ps.bleed = skin::pick(ui, "pub_bleed", &l_bleed, &items, usize::from(ps.bleed)) == 1;
            });
        });
        ui.add_space(4.0);
        ui.label(RichText::new(l_color.clone()).size(13.5));
        let items = ["Keep document colors".to_string(), "Convert to document CMYK".to_string()];
        ps.convert_colors = skin::pick(ui, "pub_color", &l_color, &items, usize::from(ps.convert_colors)) == 1;
        ui.add_space(8.0);
        let mut locked = true;
        ui.add_enabled(false, egui::Checkbox::new(&mut locked, tr_s("Embed fonts (recommended)", &app.ui.language)));
        let lang = app.ui.language.clone();
        ui.add_enabled(has_toc, egui::Checkbox::new(&mut ps.toc, crate::i18n::tr(&lang, "Include table of contents (refresh before export)")))
            .on_disabled_hover_text(crate::i18n::tr(&lang, "This publication has no table of contents. Assemble Book can create one."));
        ui.checkbox(&mut ps.bookmarks, crate::i18n::tr(&lang, "Include bookmarks (from headings)"));
        ui.checkbox(&mut ps.optimize, crate::i18n::tr(&lang, "Optimize for print (300 dpi)"));
        ui.checkbox(&mut ps.tagged, crate::i18n::tr(&lang, "Tagged PDF (accessibility)"));
        ui.checkbox(&mut ps.pdfa, crate::i18n::tr(&lang, "Create PDF/A (archival)"));
        if let Some(m) = ps.message.clone() {
            ui.add_space(6.0);
            ui.label(RichText::new(m).size(12.5).color(Color32::from_rgb(0xff, 0xc1, 0x07)));
        }
        if let Some(done) = ps.published.clone() {
            ui.add_space(6.0);
            ui.label(RichText::new(format!("✔ {done}")).size(12.5).color(skin::OK));
        }
        let print = ps.print;
        let pages = app.session.active().map_or(0, |s| s.doc.pages().count());
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 76.0), Sense::click());
            ui.painter().rect(r, 8.0, if resp.hovered() { Color32::from_rgb(0x1a, 0x6f, 0xd4) } else { skin::PRIMARY }, Stroke::new(1.0, skin::TAB_EDGE), egui::StrokeKind::Inside);
            ui.painter().text(r.center() - vec2(0.0, 14.0), Align2::CENTER_CENTER, format!("≋  {}", tr(app, "Publish")), FontId::proportional(24.0), Color32::WHITE);
            ui.painter().text(r.center() + vec2(0.0, 16.0), Align2::CENTER_CENTER, format!("{} ({pages} {})", tr(app, if print { "Create print-ready PDF" } else { "Create digital PDF" }), tr(app, "pages")), FontId::proportional(14.0), Color32::WHITE);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Publish"));
            if resp.clicked() {
                if app.ui.standard.publish.checked.is_none() {
                    validate(app);
                }
                prepare(app);
                let blocked = app.ui.standard.publish.checked.as_ref().is_some_and(|c| c.iter().any(|i| i.severity == "error"));
                if blocked {
                    app.ui.standard.publish.message = Some(tr(app, "Fix the errors in Preflight validation first, then publish."));
                } else {
                    publish(app);
                }
            }
        });
    });
}

fn tr_s(s: &str, lang: &str) -> String {
    crate::i18n::tr(lang, s).to_string()
}

