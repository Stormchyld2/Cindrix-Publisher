//! The Cindrix look for Standard Mode: the palette, type sizes and small widgets the approved mockups in `mockups/` use.
//! Colours here are read off those mockups. Expert Mode never calls this, so the DesignCraft themes are untouched.

use egui::{Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, Ui, Vec2, vec2};

pub const BG: Color32 = Color32::from_rgb(0x15, 0x19, 0x20);
pub const NAV: Color32 = Color32::from_rgb(0x17, 0x1c, 0x24);
pub const PANEL: Color32 = Color32::from_rgb(0x1b, 0x20, 0x29);
pub const CARD: Color32 = Color32::from_rgb(0x1d, 0x23, 0x2c);
pub const CARD_HI: Color32 = Color32::from_rgb(0x25, 0x2b, 0x35);
pub const INPUT: Color32 = Color32::from_rgb(0x12, 0x16, 0x1c);
pub const BORDER: Color32 = Color32::from_rgb(0x34, 0x3f, 0x4f);
pub const BORDER_SOFT: Color32 = Color32::from_rgb(0x2a, 0x33, 0x40);
pub const TAB_FILL: Color32 = Color32::from_rgb(0x1f, 0x48, 0x7f);
pub const TAB_EDGE: Color32 = Color32::from_rgb(0x3d, 0x77, 0xc4);
pub const ACCENT: Color32 = Color32::from_rgb(0x2f, 0x8c, 0xff);
pub const PRIMARY: Color32 = Color32::from_rgb(0x12, 0x5f, 0xba);
pub const TEXT: Color32 = Color32::from_rgb(0xe8, 0xed, 0xf3);
pub const WEAK: Color32 = Color32::from_rgb(0x9b, 0xa7, 0xb8);
pub const LABEL: Color32 = Color32::from_rgb(0x5f, 0xb0, 0xf5);
pub const OK: Color32 = Color32::from_rgb(0x2f, 0xb3, 0x5a);

/// Standard Mode's egui visuals: charcoal surfaces, blue accents, 6 pt corners.
pub fn apply(ui: &mut Ui) {
    let v = &mut ui.style_mut().visuals;
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = INPUT;
    v.faint_bg_color = CARD;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = TAB_FILL;
    v.selection.stroke = Stroke::new(1.0, TAB_EDGE);
    v.hyperlink_color = ACCENT;
    let r = CornerRadius::same(6);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = r;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SOFT);
    v.widgets.inactive.bg_fill = CARD;
    v.widgets.inactive.weak_bg_fill = CARD;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.hovered.bg_fill = CARD_HI;
    v.widgets.hovered.weak_bg_fill = CARD_HI;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, TAB_EDGE);
    v.widgets.active.bg_fill = TAB_FILL;
    v.widgets.active.weak_bg_fill = TAB_FILL;
    ui.style_mut().spacing.item_spacing = vec2(8.0, 6.0);
    ui.style_mut().spacing.button_padding = vec2(12.0, 6.0);
}

fn texture(ctx: &egui::Context, key: &str, png: &[u8]) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique(("cindrix_tex", key));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(t);
    }
    let img = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok()?.to_rgba8();
    let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    let t = ctx.load_texture(key, ci, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    Some(t)
}

/// The Cindrix Publisher logo (provisional, cropped from the approved mockup; see ASSETS.md) at `height` points.
pub fn logo(ui: &mut Ui, height: f32) {
    let Some(t) = texture(ui.ctx(), "cindrix-logo", include_bytes!("../../../../assets/brand/cindrix-logo.png")) else { return };
    let s = t.size_vec2();
    let size = vec2(s.x * height / s.y, height);
    ui.add(egui::Image::new((t.id(), size)));
}

/// The Dashboard hero art (provisional), painted to fill `rect` keeping its aspect, anchored to the right edge.
pub fn hero(ui: &Ui, rect: Rect) {
    let Some(t) = texture(ui.ctx(), "cindrix-hero", include_bytes!("../../../../assets/brand/dashboard-hero.png")) else { return };
    let s = t.size_vec2();
    let k = (rect.height() / s.y).max(0.0);
    let w = (s.x * k).min(rect.width());
    let r = Rect::from_min_max(egui::pos2(rect.right() - w, rect.top()), rect.max);
    let uv = Rect::from_min_max(egui::pos2(1.0 - w / (s.x * k), 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(t.id(), r, uv, Color32::WHITE);
    // Fade the art's left edge into the page.
    let steps = 24;
    for i in 0..steps {
        let a = (255.0 * (1.0 - i as f32 / steps as f32)) as u8;
        let x0 = r.left() + r.width() * 0.45 * i as f32 / steps as f32;
        let x1 = r.left() + r.width() * 0.45 * (i + 1) as f32 / steps as f32;
        ui.painter().rect_filled(Rect::from_x_y_ranges(x0..=x1, r.y_range()), 0.0, Color32::from_rgba_unmultiplied(BG.r(), BG.g(), BG.b(), a));
    }
}

pub fn panel_frame() -> egui::Frame {
    egui::Frame::NONE.fill(PANEL).stroke(Stroke::new(1.0, BORDER_SOFT)).corner_radius(8.0).inner_margin(egui::Margin::same(12))
}

/// A small caps label in the accent colour: `PUBLICATION STUDIO`.
pub fn eyebrow(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text.to_uppercase()).size(11.0).color(LABEL).strong().extra_letter_spacing(1.5));
}

pub fn heading(ui: &mut Ui, text: &str, size: f32) {
    ui.label(RichText::new(text).size(size).strong().color(Color32::WHITE));
}

/// The filled blue primary button (Assemble Book, Publish).
pub fn primary(ui: &mut Ui, text: &str, size: Vec2) -> egui::Response {
    ui.add_sized(size, egui::Button::new(RichText::new(text).size(15.0).strong().color(Color32::WHITE)).fill(PRIMARY).stroke(Stroke::new(1.0, TAB_EDGE)))
}

/// A section title in a right-hand panel with a collapse chevron: returns whether it is open.
pub fn section(ui: &mut Ui, id: &str, title: &str, default_open: bool, body: impl FnOnce(&mut Ui)) {
    let open_id = ui.make_persistent_id(("cindrix_section", id));
    let mut open = ui.data_mut(|d| *d.get_persisted_mut_or_insert_with(open_id, || default_open));
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    ui.painter().text(r.left_center() + vec2(2.0, 0.0), egui::Align2::LEFT_CENTER, title, FontId::proportional(15.0), Color32::WHITE);
    ui.painter().text(r.right_center() - vec2(4.0, 0.0), egui::Align2::RIGHT_CENTER, if open { "⌃" } else { "⌄" }, FontId::proportional(14.0), WEAK);
    if resp.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_persisted(open_id, open));
    }
    if open {
        body(ui);
    }
}

/// A fixed-list dropdown (the suite's `Select`): shows `items[current]` and returns the chosen index.
pub fn pick(ui: &mut Ui, salt: &str, label: &str, items: &[String], current: usize) -> usize {
    use craft_ui_widgets::contract::{Bind, Entry, Props as _, Show as _};
    let entries: Vec<Entry<String>> = items.iter().enumerate().map(|(i, t)| Entry::new(t.clone(), i.to_string())).collect();
    let now = current.to_string();
    let out = craft_ui_widgets::pickers::Select::new(label.to_owned(), Bind::given(now.clone()), &entries).id_salt(salt.to_owned()).show(ui);
    let mut next = now;
    for event in out.events {
        event.apply(&mut next);
    }
    next.parse().unwrap_or(current)
}
