//! Dashboard and Publication Library (mockup `01-Dashboard.png`): the studio hero, the four start cards and the
//! library of publications with search, grid and list views, status badges and a New Publication card.

use egui::{Align2, Color32, FontId, Rect, RichText, Sense, Stroke, Ui, vec2};
use serde_json::json;
use std::time::SystemTime;

use super::{Workspace, library, skin};
use crate::DesignApp;

fn tr(app: &DesignApp, s: &str) -> String {
    crate::i18n::tr(&app.ui.language, s).to_string()
}

pub fn show(app: &mut DesignApp, ui: &mut Ui) {
    let recent = app.session.prefs.recent_files.clone();
    let ctx = ui.ctx().clone();
    app.ui.standard.library.refresh(&ctx, &recent);
    new_book_dialog(app, &ctx);
    // The status bar: "Ready", the library size at the right.
    let count = app.ui.standard.library.entries.len();
    egui::Panel::bottom("cindrix_dash_status").exact_size(30.0).frame(egui::Frame::NONE.fill(skin::NAV).inner_margin(egui::Margin::symmetric(14, 0))).show(ui, |ui| {
        ui.horizontal_centered(|ui| {
            ui.label(RichText::new("●").color(skin::OK));
            ui.label(RichText::new(tr(app, "Ready")).size(13.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let scope = app.ui.standard.library.collection.clone().unwrap_or_else(|| tr(app, "All publications"));
                ui.label(RichText::new(scope).size(13.0));
                ui.separator();
                ui.label(RichText::new(format!("{count} {}", tr(app, if count == 1 { "publication" } else { "publications" }))).size(13.0));
            });
        });
    });
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(skin::BG)).show(ui, |ui| {
        let full = ui.max_rect();
        skin::hero(ui, Rect::from_min_max(full.min, egui::pos2(full.right(), full.top() + 212.0)));
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(46.0);
            let pad = 46.0;
            if app.ui.standard.library.focus {
                // Open Library: the whole page is the library, with a way back to the start cards.
                ui.horizontal(|ui| {
                    ui.add_space(pad - 8.0);
                    if ui.button(tr(app, "←  Back to Dashboard")).clicked() {
                        app.ui.standard.library.focus = false;
                    }
                });
                ui.add_space(18.0);
                library_panel(app, ui, pad);
                ui.add_space(24.0);
                return;
            }
            ui.horizontal(|ui| {
                ui.add_space(pad - 8.0);
                ui.vertical(|ui| {
                    skin::eyebrow(ui, &tr(app, "Publication Studio"));
                    ui.add_space(2.0);
                    skin::heading(ui, &tr(app, "Your publishing workspace"), 36.0);
                    ui.label(RichText::new(tr(app, "Create, organize and produce your books from one place.")).size(17.0));
                });
            });
            ui.add_space(38.0);
            start_cards(app, ui, pad);
            ui.add_space(46.0);
            library_panel(app, ui, pad);
            ui.add_space(24.0);
        });
    });
}

fn start_cards(app: &mut DesignApp, ui: &mut Ui, pad: f32) {
    let cards = [
        ("＋", "New Book", "Create a publication from a theme."),
        ("▥", "New Collection", "Organize a series of publications."),
        ("🗁", "Open Book", "Continue an existing publication."),
        ("📖", "Open Library", "Browse your publication collection."),
    ];
    let gap = 22.0;
    let w = ((ui.available_width() - 2.0 * pad + 4.0 - gap * 3.0) / 4.0).max(120.0);
    ui.horizontal(|ui| {
        ui.add_space(pad - 4.0);
        ui.spacing_mut().item_spacing.x = gap;
        for (i, (glyph, title, sub)) in cards.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(vec2(w, 168.0), Sense::click());
            let fill = if resp.hovered() { skin::CARD_HI } else { Color32::from_rgb(0x1a, 0x21, 0x2a) };
            ui.painter().rect(r, 8.0, fill, Stroke::new(1.0, if resp.hovered() { skin::TAB_EDGE } else { skin::BORDER }), egui::StrokeKind::Inside);
            ui.painter().text(r.min + vec2(40.0, 44.0), Align2::CENTER_CENTER, glyph, FontId::proportional(40.0), Color32::from_rgb(0x6f, 0xb4, 0xf5));
            ui.painter().text(r.min + vec2(39.0, 96.0), Align2::LEFT_CENTER, tr(app, title), FontId::proportional(23.0), Color32::WHITE);
            ui.painter().text(r.min + vec2(39.0, 128.0), Align2::LEFT_CENTER, tr(app, sub), FontId::proportional(15.0), skin::TEXT);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *title));
            if resp.clicked() {
                match i {
                    0 => open_new_book(app),
                    1 => app.ui.standard.library.new_collection = Some(String::new()),
                    2 => {
                        if let Err(e) = app.pick_and_open("publication") {
                            app.status(&e);
                        }
                    }
                    _ => {
                        app.ui.standard.library.collection = None;
                        app.ui.standard.library.focus = true;
                    }
                }
            }
        }
    });
}

fn library_panel(app: &mut DesignApp, ui: &mut Ui, pad: f32) {
    ui.horizontal(|ui| {
        ui.add_space(pad - 14.0);
        let width = ui.available_width() - pad + 10.0;
        skin::panel_frame().fill(Color32::from_rgb(0x19, 0x1e, 0x25)).show(ui, |ui| ui.vertical(|ui| {
            ui.set_width(width - 26.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("▥").size(30.0).color(skin::WEAK));
                ui.label(RichText::new(tr(app, "Publication Library")).size(23.0).strong().color(Color32::WHITE));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let lib = &mut app.ui.standard.library;
                    for (grid, glyph) in [(false, "☰"), (true, "▦")] {
                        let on = lib.grid == grid;
                        if ui.add_sized([46.0, 36.0], egui::Button::new(RichText::new(glyph).size(18.0)).fill(if on { skin::TAB_FILL } else { skin::CARD })).clicked() {
                            lib.grid = grid;
                        }
                    }
                    ui.add_sized([315.0, 36.0], egui::TextEdit::singleline(&mut lib.search).hint_text(format!("🔍  {}", tr_s("Search publications…", &app.ui.language))).margin(vec2(10.0, 8.0)));
                });
            });
            if let Some(name) = app.ui.standard.library.new_collection.clone() {
                let mut name = name;
                let mut done = None;
                ui.horizontal(|ui| {
                    ui.label(tr(app, "Collection name:"));
                    let r = ui.add(egui::TextEdit::singleline(&mut name).desired_width(220.0));
                    let go = ui.button(tr(app, "Create")).clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                    if go {
                        done = Some(true);
                    }
                    if ui.button(tr(app, "Cancel")).clicked() {
                        done = Some(false);
                    }
                });
                let lib = &mut app.ui.standard.library;
                match done {
                    Some(true) => {
                        lib.add_collection(&name);
                        lib.collection = Some(name.trim().to_string());
                        lib.new_collection = None;
                    }
                    Some(false) => lib.new_collection = None,
                    None => lib.new_collection = Some(name),
                }
            }
            let collections: Vec<String> = app.ui.standard.library.collections().to_vec();
            if !collections.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    let cur = app.ui.standard.library.collection.clone();
                    if ui.selectable_label(cur.is_none(), tr(app, "All")).clicked() {
                        app.ui.standard.library.collection = None;
                    }
                    for c in &collections {
                        if ui.selectable_label(cur.as_ref() == Some(c), c).clicked() {
                            app.ui.standard.library.collection = Some(c.clone());
                        }
                    }
                });
            }
            ui.add_space(8.0);
            cards_grid(app, ui);
        }));
    });
}

fn tr_s(s: &str, lang: &str) -> String {
    crate::i18n::tr(lang, s).to_string()
}

fn cards_grid(app: &mut DesignApp, ui: &mut Ui) {
    let entries: Vec<library::Entry> = app.ui.standard.library.visible().into_iter().cloned().collect();
    let grid = app.ui.standard.library.grid;
    let (cw, ch) = if grid { (410.0, 224.0) } else { (ui.available_width(), 74.0) };
    let gap = 18.0;
    let cols = (((ui.available_width() + gap) / (cw + gap)).floor() as usize).max(1);
    let mut items: Vec<Option<&library::Entry>> = entries.iter().map(Some).collect();
    items.push(None); // the New Publication card
    let now = SystemTime::now();
    let mut open: Option<usize> = None;
    let mut status: Option<(String, &'static str)> = None;
    let mut collection: Option<(String, String)> = None;
    for row in items.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for it in row {
                let (r, resp) = ui.allocate_exact_size(vec2(cw, ch), Sense::click());
                match it {
                    Some(e) => {
                        let hot = resp.hovered();
                        ui.painter().rect(r, 8.0, if hot { skin::CARD_HI } else { Color32::from_rgb(0x25, 0x2a, 0x31) }, Stroke::new(1.0, skin::BORDER_SOFT), egui::StrokeKind::Inside);
                        cover(ui, e, if grid { Rect::from_min_size(r.min + vec2(20.0, 14.0), vec2(165.0, 196.0)) } else { Rect::from_min_size(r.min + vec2(10.0, 6.0), vec2(48.0, 62.0)) });
                        let x = r.min.x + if grid { 205.0 } else { 74.0 };
                        let p = ui.painter();
                        p.text(egui::pos2(x, r.min.y + if grid { 32.0 } else { 20.0 }), Align2::LEFT_CENTER, &e.title, FontId::proportional(if grid { 19.0 } else { 17.0 }), Color32::WHITE);
                        let sub = if e.collection.is_empty() { tr(app, "Publication") } else { e.collection.clone() };
                        p.text(egui::pos2(x, r.min.y + if grid { 63.0 } else { 46.0 }), Align2::LEFT_CENTER, sub, FontId::proportional(15.0), skin::TEXT);
                        let meta = format!("{} {}   ·   {} {}", e.pages.map_or("—".into(), |n| n.to_string()), tr(app, "pages"), tr(app, "Modified:"), library::modified_text(e.modified, now));
                        if grid {
                            let g = p.layout_no_wrap(e.status.clone(), FontId::proportional(12.0), skin::TEXT);
                            let br = Rect::from_min_size(egui::pos2(x, r.min.y + 84.0), g.size() + vec2(34.0, 12.0));
                            let fill = match e.status.as_str() {
                                "In Development" => Color32::from_rgb(0x1c, 0x4a, 0x78),
                                "Published" => Color32::from_rgb(0x1f, 0x4f, 0x8f),
                                _ => Color32::from_rgb(0x2a, 0x3a, 0x4f),
                            };
                            p.rect_filled(br, 6.0, fill);
                            p.galley(br.center() - g.size() / 2.0, g, skin::TEXT);
                            p.text(egui::pos2(x + 2.0, r.min.y + 142.0), Align2::LEFT_CENTER, format!("▤  {} {}", e.pages.map_or("—".into(), |n| n.to_string()), tr(app, "pages")), FontId::proportional(14.0), skin::TEXT);
                            p.text(egui::pos2(x + 2.0, r.min.y + 170.0), Align2::LEFT_CENTER, format!("▦  {} {}", tr(app, "Modified:"), library::modified_text(e.modified, now)), FontId::proportional(14.0), skin::TEXT);
                        } else {
                            p.text(egui::pos2(x + 320.0, r.min.y + 20.0), Align2::LEFT_CENTER, &e.status, FontId::proportional(14.0), skin::WEAK);
                            p.text(egui::pos2(x, r.min.y + 46.0 + 0.0), Align2::LEFT_CENTER, "", FontId::proportional(1.0), skin::TEXT);
                            p.text(egui::pos2(r.right() - 20.0, r.center().y), Align2::RIGHT_CENTER, meta, FontId::proportional(13.5), skin::WEAK);
                        }
                        // The "…" menu at the card's bottom-right.
                        let mr = Rect::from_center_size(egui::pos2(r.right() - 34.0, r.bottom() - 26.0), vec2(34.0, 26.0));
                        if grid {
                            let mresp = ui.interact(mr, ui.scope_id().with(("menu", &e.path)), Sense::click());
                            ui.painter().text(mr.center(), Align2::CENTER_CENTER, "•••", FontId::proportional(14.0), skin::TEXT);
                            egui::Popup::menu(&mresp).show(|ui| {
                                if ui.button(tr(app, "Open")).clicked() {
                                    open = Some(e.recent_index);
                                }
                                let collections: Vec<String> = app.ui.standard.library.collections().to_vec();
                                ui.menu_button(tr(app, "Collection"), |ui| {
                                    if ui.button(tr(app, "None")).clicked() {
                                        collection = Some((e.path.clone(), String::new()));
                                    }
                                    for c in &collections {
                                        if ui.selectable_label(&e.collection == c, c).clicked() {
                                            collection = Some((e.path.clone(), c.clone()));
                                        }
                                    }
                                    if collections.is_empty() {
                                        ui.label(tr(app, "Create a collection first (New Collection)."));
                                    }
                                });
                                ui.menu_button(tr(app, "Status"), |ui| {
                                    for s in library::STATUSES {
                                        if ui.button(s).clicked() {
                                            status = Some((e.path.clone(), s));
                                        }
                                    }
                                });
                            });
                        }
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &e.title));
                        if resp.clicked() && !ui.rect_contains_pointer(mr) {
                            open = Some(e.recent_index);
                        }
                    }
                    None => {
                        dashed(ui, r);
                        ui.painter().text(r.center() - vec2(0.0, 22.0), Align2::CENTER_CENTER, "＋", FontId::proportional(40.0), Color32::from_rgb(0x6f, 0xb4, 0xf5));
                        ui.painter().text(r.center() + vec2(0.0, 24.0), Align2::CENTER_CENTER, tr(app, "New Publication"), FontId::proportional(16.0), Color32::WHITE);
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "New Publication"));
                        if resp.clicked() {
                            open_new_book(app);
                        }
                    }
                }
            }
        });
        ui.add_space(gap - 8.0);
    }
    if let Some((path, c)) = collection {
        app.ui.standard.library.set_collection(&path, &c);
    }
    if let Some((path, s)) = status {
        app.ui.standard.library.set_status(&path, s);
    }
    if let Some(i) = open {
        let _ = app.run("app.openRecent", json!({"index": i}));
        if app.session.active().is_some() {
            app.ui.standard.workspace = Workspace::Design;
        }
    }
}

fn dashed(ui: &Ui, r: Rect) {
    let c = skin::WEAK;
    let st = Stroke::new(1.2, c);
    let r = r.shrink(1.0);
    let seg = 6.0;
    let mut x = r.left();
    while x < r.right() {
        let x1 = (x + seg).min(r.right());
        ui.painter().line_segment([egui::pos2(x, r.top()), egui::pos2(x1, r.top())], st);
        ui.painter().line_segment([egui::pos2(x, r.bottom()), egui::pos2(x1, r.bottom())], st);
        x += seg * 2.0;
    }
    let mut y = r.top();
    while y < r.bottom() {
        let y1 = (y + seg).min(r.bottom());
        ui.painter().line_segment([egui::pos2(r.left(), y), egui::pos2(r.left(), y1)], st);
        ui.painter().line_segment([egui::pos2(r.right(), y), egui::pos2(r.right(), y1)], st);
        y += seg * 2.0;
    }
}

/// The cover: the publication's own first-page preview, or its title set on a plain cover while there is none.
fn cover(ui: &Ui, e: &library::Entry, r: Rect) {
    if let Some(t) = &e.cover {
        let s = t.size_vec2();
        let k = (r.width() / s.x).min(r.height() / s.y);
        let img = Rect::from_center_size(r.center(), s * k);
        ui.painter().image(t.id(), img, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        ui.painter().rect_stroke(img, 2.0, Stroke::new(1.0, skin::BORDER), egui::StrokeKind::Outside);
        return;
    }
    ui.painter().rect_filled(r, 3.0, Color32::from_rgb(0x1a, 0x2a, 0x3d));
    let g = ui.painter().layout(e.title.to_uppercase(), FontId::proportional(r.width() * 0.13), Color32::WHITE, r.width() - 12.0);
    let pos = egui::pos2(r.left() + 6.0, r.center().y - g.size().y / 2.0);
    ui.painter().galley(pos, g, Color32::WHITE);
}

/// New Book: asks for the title and the theme, then starts an empty book in Assembly.
fn open_new_book(app: &mut DesignApp) {
    super::assembly::load_themes(app);
    let theme = app.ui.standard.assembly.theme.clone();
    app.ui.standard.library.new_book = Some((String::new(), theme));
}

/// The New Book dialog, while open.
pub fn new_book_dialog(app: &mut DesignApp, ctx: &egui::Context) {
    let Some((mut title, mut theme)) = app.ui.standard.library.new_book.clone() else { return };
    let themes: Vec<(String, String, String)> = app.ui.standard.assembly.theme_list().to_vec();
    let mut done = None;
    egui::Window::new(tr(app, "New Book")).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, -40.0)).show(ctx, |ui| {
        ui.set_width(420.0);
        ui.label(tr(app, "Title"));
        let r = ui.add(egui::TextEdit::singleline(&mut title).desired_width(f32::INFINITY).hint_text(tr(app, "Untitled Book")));
        if !r.has_focus() && title.is_empty() && !ui.memory(|m| m.focused().is_some()) {
            r.request_focus();
        }
        ui.add_space(8.0);
        ui.label(tr(app, "Publication theme"));
        let names: Vec<String> = themes.iter().map(|t| t.1.clone()).collect();
        let cur = themes.iter().position(|t| t.0 == theme).unwrap_or(0);
        let next = skin::pick(ui, "new_book_theme", &tr(app, "Publication theme"), &names, cur);
        if let Some(t) = themes.get(next) {
            theme = t.0.clone();
        }
        ui.add_space(4.0);
        ui.label(RichText::new(tr(app, "Page size, layout and composition options are set in Assembly. You can change the theme there too.")).size(12.0).color(skin::WEAK));
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let go = ui.button(tr(app, "Create Book")).clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            if go {
                done = Some(true);
            }
            if ui.button(tr(app, "Cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                done = Some(false);
            }
        });
    });
    match done {
        Some(true) => {
            app.ui.standard.library.new_book = None;
            if let Err(e) = app.run("assembly.newBook", json!({"title": title, "theme": theme})) {
                app.status(&e);
            }
        }
        Some(false) => app.ui.standard.library.new_book = None,
        None => app.ui.standard.library.new_book = Some((title, theme)),
    }
}
