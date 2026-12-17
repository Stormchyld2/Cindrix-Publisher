//! Book Structure: what the author has imported and how it will be put together. A manuscript file is either one
//! chapter or a complete manuscript whose chapters the engine recognised (`publication.scan`). Every chapter is an
//! entry in Front Matter, Main Chapters or Back Matter. The author selects, reorders (arrows or drag), moves between
//! sections, removes (the file is never touched; the entry waits under "Left out" and can be restored) and chooses
//! how each file is read. `plan` turns the list into the exact `files` and `order` the engine assembles, so the
//! order on screen is the order of the book.

use egui::{Align2, Color32, FontId, Rect, RichText, Sense, Stroke, Ui, vec2};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::skin;
use crate::DesignApp;

pub const SECTIONS: [&str; 3] = ["Front Matter", "Main Chapters", "Back Matter"];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SegInfo {
    pub title: String,
    pub number: Option<u64>,
    pub tables: u64,
    pub words: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Source {
    pub path: String,
    pub name: String,
    pub kind: String,
    pub words: u64,
    pub tables: u64,
    pub warnings: Vec<String>,
    /// Treated as a complete manuscript: its recognised chapters are the entries.
    pub whole: bool,
    pub segs: Vec<SegInfo>,
    pub roles: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub src: usize,
    /// The recognised chapter of the file (`None`: the file as one chapter).
    pub seg: Option<usize>,
    pub section: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Structure {
    pub sources: Vec<Source>,
    pub entries: Vec<Entry>,
    pub left_out: Vec<Entry>,
    pub selected: Option<usize>,
    pub notes: Vec<String>,
    /// The entry being dragged.
    pub drag: Option<usize>,
    /// Pages the book's chapters start on, once assembled (aligned with `ordered`).
    pub pages: Vec<Option<usize>>,
}

fn role_section(role: &str) -> usize {
    match role {
        "front" => 0,
        "back" => 2,
        _ => 1,
    }
}

impl Structure {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.left_out.is_empty()
    }

    pub fn title(&self, e: &Entry) -> String {
        let s = &self.sources[e.src];
        match e.seg {
            Some(i) => s.segs.get(i).map(|g| g.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| format!("{} ({})", s.name, i + 1)),
            None => s.segs.first().map(|g| g.title.clone()).filter(|t| !t.is_empty() && s.segs.len() == 1).unwrap_or_else(|| name_of(&s.name)),
        }
    }

    pub fn meta(&self, e: &Entry) -> String {
        let s = &self.sources[e.src];
        let (w, t) = match e.seg.and_then(|i| s.segs.get(i)) {
            Some(g) => (g.words, g.tables),
            None => (s.words, s.tables),
        };
        let tables = if t == 0 { String::new() } else { format!("  ·  {t} {}", if t == 1 { "table" } else { "tables" }) };
        format!("{w} words{tables}")
    }

    /// Entries in book order: front, main, back, each in the order listed.
    pub fn ordered(&self) -> Vec<Entry> {
        (0..3).flat_map(|s| self.entries.iter().copied().filter(move |e| e.section == s)).collect()
    }

    /// Reads the engine's scan of a file or folder into sources and entries. Returns a line for the author.
    pub fn add_scan(&mut self, scan: &Value) -> Vec<String> {
        let mut said = Vec::new();
        for f in scan["files"].as_array().into_iter().flatten() {
            let path = f["path"].as_str().unwrap_or("").to_string();
            if self.sources.iter().any(|s| s.path == path) {
                said.push(format!("{} is already in the book.", f["name"].as_str().unwrap_or(&path)));
                continue;
            }
            let segs: Vec<Value> = f["segments"].as_array().cloned().unwrap_or_default();
            let src = Source {
                path,
                name: f["name"].as_str().unwrap_or("").to_string(),
                kind: f["kind"].as_str().unwrap_or("").to_string(),
                words: f["words"].as_u64().unwrap_or(0),
                tables: f["tables"].as_u64().unwrap_or(0),
                warnings: f["warnings"].as_array().map(|a| a.iter().filter_map(|w| w.as_str().map(String::from)).collect()).unwrap_or_default(),
                whole: segs.len() > 1,
                segs: segs.iter().map(|g| SegInfo { title: g["title"].as_str().unwrap_or("").to_string(), number: g["number"].as_u64(), tables: g["tables"].as_u64().unwrap_or(0), words: g["words"].as_u64().unwrap_or(0) }).collect(),
                roles: segs.iter().map(|g| role_section(g["role"].as_str().unwrap_or("chapter"))).collect(),
            };
            let idx = self.sources.len();
            let counts: Vec<usize> = (0..3).map(|k| src.roles.iter().filter(|r| **r == k).count()).collect();
            let whole = src.whole;
            let name = src.name.clone();
            self.sources.push(src);
            self.fill_entries(idx);
            said.push(if whole {
                format!("{name}: recognised as a complete manuscript — {} front matter, {} chapters, {} back matter. Review the structure; you can treat the file as one chapter instead.", counts[0], counts[1], counts[2])
            } else {
                format!("{name}: added as one chapter.")
            });
        }
        for sk in scan["skipped"].as_array().into_iter().flatten() {
            said.push(format!("Skipped {}: {}", sk["path"].as_str().map(name_of).unwrap_or_default(), sk["reason"].as_str().unwrap_or("")));
        }
        self.notes = said.clone();
        said
    }

    fn fill_entries(&mut self, idx: usize) {
        let s = &self.sources[idx];
        let new: Vec<Entry> = if s.whole { s.roles.iter().enumerate().map(|(i, r)| Entry { src: idx, seg: Some(i), section: *r }).collect() } else { vec![Entry { src: idx, seg: None, section: 1 }] };
        self.entries.extend(new);
    }

    /// Reads the file as one chapter or as its recognised chapters; its entries are replaced where the first one was.
    pub fn set_whole(&mut self, src: usize, whole: bool) {
        if self.sources[src].whole == whole || (whole && self.sources[src].segs.len() < 2) {
            return;
        }
        self.sources[src].whole = whole;
        let at = self.entries.iter().position(|e| e.src == src).unwrap_or(self.entries.len());
        let before = self.entries.iter().take(at).filter(|e| e.src != src).count();
        self.entries.retain(|e| e.src != src);
        self.left_out.retain(|e| e.src != src);
        let s = &self.sources[src];
        let new: Vec<Entry> = if whole { s.roles.iter().enumerate().map(|(i, r)| Entry { src, seg: Some(i), section: *r }).collect() } else { vec![Entry { src, seg: None, section: 1 }] };
        let n = before.min(self.entries.len());
        for (k, e) in new.into_iter().enumerate() {
            self.entries.insert((n + k).min(self.entries.len()), e);
        }
        self.selected = None;
    }

    pub fn remove(&mut self, i: usize) {
        if i < self.entries.len() {
            let e = self.entries.remove(i);
            self.left_out.push(e);
            self.selected = None;
        }
    }

    pub fn restore(&mut self, i: usize) {
        if i < self.left_out.len() {
            let e = self.left_out.remove(i);
            self.entries.push(e);
            self.selected = Some(self.entries.len() - 1);
        }
    }

    /// Moves entry `from` to `section`, `pos` places into that section.
    pub fn move_to(&mut self, from: usize, section: usize, pos: usize) {
        if from >= self.entries.len() {
            return;
        }
        let mut e = self.entries.remove(from);
        e.section = section;
        let in_section: Vec<usize> = self.entries.iter().enumerate().filter(|(_, x)| x.section == section).map(|(i, _)| i).collect();
        let at = match in_section.get(pos) {
            Some(i) => *i,
            None => match in_section.last() {
                Some(i) => i + 1,
                None => self.entries.iter().position(|x| x.section > section).unwrap_or(self.entries.len()),
            },
        };
        self.entries.insert(at, e);
        self.selected = Some(at);
    }

    pub fn move_by(&mut self, down: bool) {
        let Some(i) = self.selected else { return };
        let sec = self.entries[i].section;
        let sibling = if down { (i + 1..self.entries.len()).find(|&j| self.entries[j].section == sec) } else { (0..i).rev().find(|&j| self.entries[j].section == sec) };
        if let Some(j) = sibling {
            self.entries.swap(i, j);
            self.selected = Some(j);
        }
    }

    pub fn set_section(&mut self, i: usize, section: usize) {
        if i < self.entries.len() && self.entries[i].section != section {
            let pos = self.entries.iter().filter(|x| x.section == section).count();
            self.move_to(i, section, pos);
        }
    }

    /// The `files` and `order` the engine takes. A manuscript file's chapters must stay together in the book, because
    /// the book is flowed from each file in turn.
    pub fn plan(&self) -> Result<(Vec<String>, Map<String, Value>), String> {
        let ordered = self.ordered();
        let mut files: Vec<String> = Vec::new();
        let mut order = Map::new();
        let mut seen: Vec<usize> = Vec::new();
        for run in ordered.chunk_by(|a, b| a.src == b.src) {
            let src = run[0].src;
            if seen.contains(&src) {
                return Err(format!("The chapters of \"{}\" are separated by chapters of another file. A manuscript file's chapters must stay together: move them next to each other, or treat the file as one chapter.", self.sources[src].name));
            }
            seen.push(src);
            let s = &self.sources[src];
            files.push(s.path.clone());
            if s.whole {
                order.insert(s.path.clone(), json!(run.iter().filter_map(|e| e.seg).collect::<Vec<_>>()));
            }
        }
        Ok((files, order))
    }
}

pub fn name_of(path: &str) -> String {
    std::path::Path::new(path).file_stem().map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned())
}

fn tr(app: &DesignApp, s: &str) -> String {
    crate::i18n::tr(&app.ui.language, s).to_string()
}

/// Imports the files or folders (`publication.scan`) into the book's structure. The Import Manuscript button, the
/// folder button and a drop all end here, through the `assembly.importPaths` command.
pub fn import_paths(app: &mut DesignApp, paths: &[String]) -> Result<Value, String> {
    if paths.is_empty() {
        return Ok(Value::Null);
    }
    let scan = app.run("publication.scan", json!({"paths": paths}))?;
    let had = app.ui.standard.assembly.structure.sources.len();
    let was_empty = app.ui.standard.assembly.structure.is_empty();
    let said = app.ui.standard.assembly.structure.add_scan(&scan);
    let st = &mut app.ui.standard.assembly;
    if was_empty && st.title.is_empty() && let Some(s) = st.structure.sources.get(had) {
        st.title = s.segs.first().filter(|_| s.whole).map(|g| g.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| name_of(&s.name));
    }
    if st.structure.selected.is_none() && !st.structure.entries.is_empty() {
        st.structure.selected = Some(0);
    }
    st.assembled = None;
    st.findings = None;
    st.error = None;
    st.pages_view = false;
    let added = st.structure.sources.len() - had;
    app.status(said.first().cloned().unwrap_or_default());
    Ok(json!({"added": added, "notes": said}))
}

// ---------------------------------------------------------------------------------------------------------------
// The tray

const ROW_H: f32 = 46.0;

fn tool(ui: &mut Ui, glyph: &str, tip: &str, enabled: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), if enabled { Sense::click() } else { Sense::hover() });
    ui.painter().rect(r, 6.0, if resp.hovered() && enabled { skin::CARD_HI } else { skin::CARD }, Stroke::new(1.0, skin::BORDER), egui::StrokeKind::Inside);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, glyph, FontId::proportional(16.0), if enabled { skin::TEXT } else { skin::WEAK });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip));
    resp.on_hover_text(tip)
}

enum Act {
    Select(usize),
    Move { from: usize, section: usize, pos: usize },
}

pub fn tray(app: &mut DesignApp, ui: &mut Ui) {
    skin::panel_frame().inner_margin(egui::Margin::same(0)).show(ui, |ui| {
        ui.set_min_height(ui.available_height());
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.label(RichText::new(tr(app, "Book Structure")).size(17.0).strong().color(Color32::WHITE));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(8.0);
                let has_sel = app.ui.standard.assembly.structure.selected.is_some();
                if tool(ui, "🗑", &tr(app, "Remove from book (the manuscript file is not deleted)"), has_sel).clicked() {
                    let s = &mut app.ui.standard.assembly;
                    if let Some(i) = s.structure.selected {
                        s.structure.remove(i);
                        s.assembled = None;
                    }
                }
                if tool(ui, "↓", &tr(app, "Move down"), has_sel).clicked() {
                    let s = &mut app.ui.standard.assembly;
                    s.structure.move_by(true);
                    s.assembled = None;
                }
                if tool(ui, "↑", &tr(app, "Move up"), has_sel).clicked() {
                    let s = &mut app.ui.standard.assembly;
                    s.structure.move_by(false);
                    s.assembled = None;
                }
            });
        });
        ui.add_space(6.0);
        // The import controls: the main way in.
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            let w = ui.available_width() - 10.0;
            if skin::primary(ui, &format!("＋  {}", tr(app, "Import Manuscript…")), vec2(w, 40.0)).on_hover_text(tr(app, "Choose one or more Word (.docx) or Markdown (.md) files")).clicked() {
                app.pick_manuscripts(1);
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            if ui.add_sized([ui.available_width() - 10.0, 30.0], egui::Button::new(RichText::new(format!("🗁  {}", tr(app, "Import Folder…"))).size(14.0))).on_hover_text(tr(app, "Every manuscript file in a folder, in natural order")).clicked() {
                app.pick_manuscript_folder();
            }
        });
        if app.ui.standard.assembly.structure.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(12.0);
                ui.label(RichText::new(tr(app, "Or drop Word or Markdown files, or a folder, anywhere in this window.")).size(12.5).color(skin::WEAK));
            });
        }
        // The latest import result: one line (Validate lists every warning).
        if let Some(n) = app.ui.standard.assembly.structure.notes.first().cloned() {
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                let short: String = n.chars().take(52).collect();
                ui.label(RichText::new(if n.chars().count() > 52 { format!("{short}…") } else { short }).size(12.0).color(skin::TEXT)).on_hover_text(n);
            });
        }
        ui.add_space(2.0);
        ui.separator();
        let h = ui.available_height() - if app.ui.standard.assembly.structure.selected.is_some() { 104.0 } else { 0.0 };
        egui::ScrollArea::vertical().max_height(h.max(120.0)).auto_shrink([false, false]).show(ui, |ui| list(app, ui));
        selected_card(app, ui);
    });
}

fn list(app: &mut DesignApp, ui: &mut Ui) {
    let mut act: Option<Act> = None;
    let mut rows: Vec<(Rect, usize, usize)> = Vec::new();
    let mut heads: Vec<(Rect, usize)> = Vec::new();
    let dragging = app.ui.standard.assembly.structure.drag;
    for (s, section) in SECTIONS.iter().enumerate() {
        let open = !app.ui.standard.assembly.collapsed[s];
        let idx: Vec<usize> = app.ui.standard.assembly.structure.entries.iter().enumerate().filter(|(_, e)| e.section == s).map(|(i, _)| i).collect();
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
        heads.push((r, s));
        ui.painter().text(r.left_center() + vec2(16.0, 0.0), Align2::LEFT_CENTER, if open { "⌄" } else { "›" }, FontId::proportional(15.0), skin::TEXT);
        ui.painter().text(r.left_center() + vec2(40.0, 0.0), Align2::LEFT_CENTER, format!("{}  ({})", tr(app, section), idx.len()), FontId::proportional(if s == 1 { 16.0 } else { 15.0 }), Color32::WHITE);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *section));
        if resp.clicked() {
            app.ui.standard.assembly.collapsed[s] = open;
        }
        if open {
            if s == 0 && app.ui.standard.assembly.toc {
                static_row(ui, &tr(app, "Contents (generated)"));
            }
            for (n, i) in idx.iter().enumerate() {
                let e = app.ui.standard.assembly.structure.entries[*i];
                let st = &app.ui.standard.assembly.structure;
                let title = st.title(&e);
                let meta = format!("{}  ·  {}", st.meta(&e), st.sources[e.src].name);
                let warn = !st.sources[e.src].warnings.is_empty();
                let selected = st.selected == Some(*i);
                let label = if s == 1 { format!("{}. {title}", n + 1) } else { title };
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click_and_drag());
                rows.push((r, *i, s));
                let rr = r.shrink2(vec2(6.0, 1.0));
                if selected {
                    ui.painter().rect(rr, 5.0, Color32::from_rgb(0x1c, 0x45, 0x80), Stroke::new(1.0, skin::TAB_EDGE), egui::StrokeKind::Inside);
                } else if resp.hovered() {
                    ui.painter().rect_filled(rr, 5.0, skin::CARD);
                }
                if dragging == Some(*i) {
                    ui.painter().rect_stroke(rr, 5.0, Stroke::new(1.5, skin::ACCENT), egui::StrokeKind::Inside);
                }
                ui.painter().text(rr.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, "⠿", FontId::proportional(14.0), skin::WEAK);
                let clip = ui.painter().with_clip_rect(Rect::from_min_max(rr.min, egui::pos2(rr.right() - 26.0, rr.bottom())));
                clip.text(rr.left_top() + vec2(32.0, 14.0), Align2::LEFT_CENTER, &label, FontId::proportional(14.5), Color32::WHITE);
                clip.text(rr.left_top() + vec2(32.0, 33.0), Align2::LEFT_CENTER, &meta, FontId::proportional(11.5), skin::WEAK);
                if warn {
                    ui.painter().text(rr.right_center() - vec2(14.0, 0.0), Align2::CENTER_CENTER, "⚠", FontId::proportional(14.0), Color32::from_rgb(0xff, 0xc1, 0x07));
                }
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                if resp.drag_started() {
                    act = Some(Act::Select(*i));
                    app.ui.standard.assembly.structure.drag = Some(*i);
                } else if resp.clicked() {
                    act = Some(Act::Select(*i));
                }
                resp.context_menu(|ui| context_menu(app, ui, *i));
            }
            if idx.is_empty() && !(s == 0 && app.ui.standard.assembly.toc) {
                ui.horizontal(|ui| {
                    ui.add_space(40.0);
                    ui.label(RichText::new(tr(app, "Nothing here yet")).size(13.0).color(skin::WEAK));
                });
            }
        }
        ui.add_space(4.0);
        ui.separator();
    }
    let left: Vec<(usize, Entry)> = app.ui.standard.assembly.structure.left_out.iter().copied().enumerate().collect();
    if !left.is_empty() {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.label(RichText::new(format!("{} ({})", tr(app, "Left out of the book"), left.len())).size(14.5).strong().color(Color32::WHITE));
        });
        ui.horizontal_wrapped(|ui| {
            ui.add_space(12.0);
            ui.label(RichText::new(tr(app, "These are not assembled. The manuscript files are untouched; restore any of them.")).size(12.0).color(skin::WEAK));
        });
        let mut restore = None;
        for (k, e) in &left {
            let title = app.ui.standard.assembly.structure.title(e);
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                if ui.small_button(tr(app, "Restore")).clicked() {
                    restore = Some(*k);
                }
                ui.label(RichText::new(title).size(13.0).color(skin::TEXT));
            });
        }
        if let Some(k) = restore {
            let a = &mut app.ui.standard.assembly;
            a.structure.restore(k);
            a.assembled = None;
        }
    }
    // A drag in progress: the line where the entry would land, and the drop on release.
    if let Some(from) = dragging {
        let released = ui.ctx().input(|i| i.pointer.any_released());
        if let Some(p) = ui.ctx().pointer_interact_pos() {
            let target = drop_target(&rows, &heads, p);
            if let Some((section, pos, y)) = target {
                let x0 = ui.min_rect().left() + 10.0;
                let x1 = ui.min_rect().right() - 10.0;
                ui.painter().hline(x0..=x1, y, Stroke::new(2.5, skin::ACCENT));
                if released {
                    act = Some(Act::Move { from, section, pos });
                }
            }
        }
        if released {
            app.ui.standard.assembly.structure.drag = None;
        }
    }
    match act {
        Some(Act::Select(i)) => app.ui.standard.assembly.structure.selected = Some(i),
        Some(Act::Move { from, section, pos }) => {
            let a = &mut app.ui.standard.assembly;
            a.structure.move_to(from, section, pos);
            a.assembled = None;
        }
        None => {}
    }
}

/// Which section and place in it the pointer is over, and the y of the line to draw.
fn drop_target(rows: &[(Rect, usize, usize)], heads: &[(Rect, usize)], p: egui::Pos2) -> Option<(usize, usize, f32)> {
    for (n, (r, _, s)) in rows.iter().enumerate() {
        if r.y_range().contains(p.y) {
            let before = rows[..n].iter().filter(|(_, _, x)| x == s).count();
            return Some(if p.y < r.center().y { (*s, before, r.top()) } else { (*s, before + 1, r.bottom()) });
        }
    }
    for (r, s) in heads {
        if r.y_range().contains(p.y) {
            return Some((*s, 0, r.bottom()));
        }
    }
    None
}

fn static_row(ui: &mut Ui, text: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 31.0), Sense::hover());
    let r = r.shrink2(vec2(6.0, 0.0));
    ui.painter().text(r.left_center() + vec2(30.0, 0.0), Align2::LEFT_CENTER, "▤", FontId::proportional(14.0), skin::WEAK);
    ui.painter().text(r.left_center() + vec2(54.0, 0.0), Align2::LEFT_CENTER, text, FontId::proportional(14.0), skin::WEAK);
}

fn context_menu(app: &mut DesignApp, ui: &mut Ui, i: usize) {
    app.ui.standard.assembly.structure.selected = Some(i);
    for (s, name) in SECTIONS.iter().enumerate() {
        if ui.button(format!("{} {}", tr(app, "Move to"), tr(app, name))).clicked() {
            app.ui.standard.assembly.structure.set_section(i, s);
            app.ui.standard.assembly.assembled = None;
            ui.close();
        }
    }
    if ui.button(tr(app, "Remove from book")).clicked() {
        app.ui.standard.assembly.structure.remove(i);
        app.ui.standard.assembly.assembled = None;
        ui.close();
    }
}

/// The selected chapter: where it comes from, its section, how the file is read, and Remove.
fn selected_card(app: &mut DesignApp, ui: &mut Ui) {
    let Some(i) = app.ui.standard.assembly.structure.selected else { return };
    let Some(e) = app.ui.standard.assembly.structure.entries.get(i).copied() else { return };
    let (title, src) = {
        let st = &app.ui.standard.assembly.structure;
        (st.title(&e), st.sources[e.src].clone())
    };
    let mut set_section = None;
    let mut whole = None;
    let mut remove = false;
    ui.separator();
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(format!("{title}   ·   {}", src.name)).size(13.0).strong().color(Color32::WHITE));
            ui.horizontal(|ui| {
                let items: Vec<String> = SECTIONS.iter().map(|s| tr(app, s)).collect();
                let cur = skin::pick(ui, "asm_sel_section", &tr(app, "Section"), &items, e.section);
                if cur != e.section {
                    set_section = Some(cur);
                }
                if ui.button(tr(app, "Remove from book")).on_hover_text(tr(app, "The manuscript file is not deleted. The entry waits under Left out and can be restored.")).clicked() {
                    remove = true;
                }
            });
            if src.segs.len() > 1 {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr(app, "Read file as")).size(12.5));
                    if ui.selectable_label(src.whole, tr(app, "Complete manuscript")).clicked() {
                        whole = Some(true);
                    }
                    if ui.selectable_label(!src.whole, tr(app, "One chapter")).clicked() {
                        whole = Some(false);
                    }
                });
            }
        });
    });
    let a = &mut app.ui.standard.assembly;
    if let Some(s) = set_section {
        a.structure.set_section(i, s);
        a.assembled = None;
    }
    if let Some(w) = whole {
        a.structure.set_whole(e.src, w);
        a.assembled = None;
    }
    if remove {
        a.structure.remove(i);
        a.assembled = None;
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The manuscript preview (before assembly)

/// The selected chapter's own text, as the manuscript has it, before the book is composed.
pub fn manuscript_preview(app: &mut DesignApp, ui: &mut Ui) {
    let sel = app.ui.standard.assembly.structure.selected.and_then(|i| app.ui.standard.assembly.structure.entries.get(i).copied());
    let Some(e) = sel else {
        let r = ui.available_rect_before_wrap();
        let msg = if app.ui.standard.assembly.structure.is_empty() { "Import a manuscript (Word or Markdown), review its chapters, choose a theme and click Assemble Book.\nThe pages appear here." } else { "Select a chapter in Book Structure to preview its text." };
        let galley = ui.painter().layout(tr(app, msg), FontId::proportional(16.0), skin::WEAK, (r.width() - 48.0).max(120.0));
        ui.painter().galley(r.center() - galley.size() / 2.0, galley, skin::WEAK);
        return;
    };
    let (path, seg, title, warnings) = {
        let st = &app.ui.standard.assembly.structure;
        (st.sources[e.src].path.clone(), e.seg, st.title(&e), st.sources[e.src].warnings.clone())
    };
    let key = format!("{path}#{seg:?}");
    if app.ui.standard.assembly.preview_cache.as_ref().is_none_or(|(k, _)| *k != key) {
        let mut p = json!({"path": path});
        if let Some(sg) = seg {
            p["segment"] = json!(sg);
        }
        let v = app.run("publication.segmentPreview", p).unwrap_or_else(|e| json!({"title": title, "paragraphs": [{"style": "Error", "text": e}], "truncated": false}));
        app.ui.standard.assembly.preview_cache = Some((key, v));
    }
    let v = app.ui.standard.assembly.preview_cache.clone().map(|(_, v)| v).unwrap_or(Value::Null);
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        ui.label(RichText::new(format!("{}: {title}", tr(app, "Manuscript preview"))).size(14.5).color(skin::TEXT));
    });
    ui.horizontal_wrapped(|ui| {
        ui.add_space(12.0);
        ui.label(RichText::new(tr(app, "This is the manuscript's own text. Assemble Book composes it into pages with the theme.")).size(12.0).color(skin::WEAK));
    });
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(6.0);
        let page = Color32::from_rgb(0xf4, 0xf1, 0xea);
        let ink = Color32::from_rgb(0x22, 0x24, 0x28);
        egui::Frame::NONE.fill(page).inner_margin(egui::Margin::symmetric(36, 28)).corner_radius(3.0).show(ui, |ui| {
            ui.set_width((ui.available_width() - 8.0).min(760.0));
            for w in &warnings {
                ui.label(RichText::new(format!("⚠ {w}")).size(12.5).color(Color32::from_rgb(0x9a, 0x5b, 0x00)));
            }
            for p in v["paragraphs"].as_array().into_iter().flatten() {
                let text = p["text"].as_str().unwrap_or("");
                if let Some(t) = p["table"].as_object() {
                    let cols = t["columns"].as_u64().unwrap_or(1) as usize;
                    egui::Grid::new(ui.next_auto_id()).striped(true).min_col_width(40.0).show(ui, |ui| {
                        for (r, row) in t["cells"].as_array().into_iter().flatten().enumerate() {
                            for c in row.as_array().into_iter().flatten().take(cols) {
                                let txt = RichText::new(c.as_str().unwrap_or("")).size(12.0).color(ink);
                                ui.label(if r == 0 { txt.strong() } else { txt });
                            }
                            ui.end_row();
                        }
                    });
                    if t["rows"].as_u64().unwrap_or(0) > t["cells"].as_array().map_or(0, Vec::len) as u64 {
                        ui.label(RichText::new(format!("… {} rows in all", t["rows"])).size(11.5).color(Color32::GRAY));
                    }
                    ui.add_space(6.0);
                    continue;
                }
                if text.trim().is_empty() {
                    continue;
                }
                match p["level"].as_u64() {
                    Some(0) => ui.label(RichText::new(text).size(26.0).strong().color(ink)),
                    Some(1) => ui.label(RichText::new(text).size(22.0).strong().color(ink)),
                    Some(2) => ui.label(RichText::new(text).size(17.0).strong().color(ink)),
                    Some(_) => ui.label(RichText::new(text).size(14.0).strong().color(ink)),
                    None => ui.label(RichText::new(text).size(13.0).color(ink)),
                };
                ui.add_space(4.0);
            }
            if v["truncated"] == true {
                ui.label(RichText::new(tr(app, "The preview shows the start of a long chapter. Everything is kept when the book is assembled.")).size(12.0).color(Color32::GRAY));
            }
        });
    });
}
