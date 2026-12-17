//! The Publication Library behind the Dashboard: the publications the author has opened or saved, with what the
//! cards show (first-page preview, page count, modified time) and the author's own status and collection labels.
//! The labels live in `Library.json` beside the other settings; the publications themselves are never touched.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

pub const STATUSES: [&str; 3] = ["Draft", "In Development", "Published"];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Label {
    status: String,
    collection: String,
    /// Page count and the modified time (seconds) it was counted at.
    pages: Option<usize>,
    counted_at: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Saved {
    labels: BTreeMap<String, Label>,
    collections: Vec<String>,
}

/// One card.
#[derive(Clone)]
pub struct Entry {
    pub path: String,
    pub title: String,
    pub status: String,
    pub collection: String,
    pub pages: Option<usize>,
    pub modified: Option<SystemTime>,
    pub cover: Option<egui::TextureHandle>,
    /// Index in the preferences' recent list, for `app.openRecent`.
    pub recent_index: usize,
}

#[derive(Clone)]
pub struct Library {
    saved: Saved,
    pub entries: Vec<Entry>,
    snapshot: Vec<String>,
    loaded: bool,
    pub search: String,
    pub grid: bool,
    /// The collection being viewed (`None`: the whole library).
    pub collection: Option<String>,
    pub new_collection: Option<String>,
    /// The New Book dialog while open: the title and the theme id typed so far.
    pub new_book: Option<(String, String)>,
    /// Open Library: the Dashboard shows only the library.
    pub focus: bool,
}

impl std::fmt::Debug for Library {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Library").field("entries", &self.entries.len()).finish()
    }
}

fn file() -> Option<PathBuf> {
    designcraft_engine::profile::settings_dir().map(|d| d.join("Library.json"))
}

fn secs(t: SystemTime) -> u64 {
    t.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Default for Library {
    fn default() -> Self {
        Self { saved: Saved::default(), entries: Vec::new(), snapshot: Vec::new(), loaded: false, search: String::new(), grid: true, collection: None, new_collection: None, new_book: None, focus: false }
    }
}

impl Library {
    fn load_saved(&mut self) {
        if let Some(text) = file().and_then(|p| std::fs::read_to_string(p).ok()) {
            self.saved = serde_json::from_str(&text).unwrap_or_default();
        }
        self.loaded = true;
    }

    fn store(&self) {
        let Some(p) = file() else { return };
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Ok(text) = serde_json::to_string_pretty(&self.saved) {
            let _ = std::fs::write(p, text);
        }
    }

    pub fn collections(&self) -> &[String] {
        &self.saved.collections
    }

    pub fn add_collection(&mut self, name: &str) {
        let name = name.trim();
        if !name.is_empty() && !self.saved.collections.iter().any(|c| c == name) {
            self.saved.collections.push(name.to_string());
            self.store();
        }
    }

    pub fn set_status(&mut self, path: &str, status: &str) {
        self.saved.labels.entry(path.to_string()).or_default().status = status.to_string();
        self.store();
        self.snapshot.clear();
    }

    pub fn set_collection(&mut self, path: &str, collection: &str) {
        self.saved.labels.entry(path.to_string()).or_default().collection = collection.to_string();
        self.store();
        self.snapshot.clear();
    }

    /// Rebuilds the cards when the recent list changed. Reads each file once to count its pages (cached by modified time).
    pub fn refresh(&mut self, ctx: &egui::Context, recent: &[String]) {
        if !self.loaded {
            self.load_saved();
        }
        if self.snapshot == recent {
            return;
        }
        self.snapshot = recent.to_vec();
        let mut counted = false;
        let mut entries = Vec::new();
        for (i, path) in recent.iter().enumerate() {
            let meta = std::fs::metadata(path).ok();
            let modified = meta.and_then(|m| m.modified().ok());
            let label = self.saved.labels.entry(path.clone()).or_default();
            let bytes = std::fs::read(path).ok();
            if bytes.is_some() && (label.pages.is_none() || label.counted_at != modified.map_or(0, secs)) {
                label.pages = bytes.as_deref().and_then(|b| designcraft_format::load(b).ok()).map(|d| d.pages().count());
                label.counted_at = modified.map_or(0, secs);
                counted = true;
            }
            let cover = bytes.as_deref().and_then(|b| designcraft_format::read_preview(std::io::Cursor::new(b))).and_then(|png| {
                let img = image::load_from_memory_with_format(&png, image::ImageFormat::Png).ok()?.to_rgba8();
                let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                Some(ctx.load_texture(format!("cover-{path}"), ci, egui::TextureOptions::LINEAR))
            });
            let title = std::path::Path::new(path).file_stem().map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
            entries.push(Entry {
                path: path.clone(),
                title,
                status: if label.status.is_empty() { STATUSES[0].to_string() } else { label.status.clone() },
                collection: label.collection.clone(),
                pages: label.pages,
                modified,
                cover,
                recent_index: i,
            });
        }
        self.entries = entries;
        if counted {
            self.store();
        }
    }

    /// The cards the search box and the collection filter leave.
    pub fn visible(&self) -> Vec<&Entry> {
        let q = self.search.trim().to_lowercase();
        self.entries
            .iter()
            .filter(|e| q.is_empty() || e.title.to_lowercase().contains(&q) || e.collection.to_lowercase().contains(&q))
            .filter(|e| self.collection.as_ref().is_none_or(|c| &e.collection == c))
            .collect()
    }
}

/// "Today, 10:24 AM", "Yesterday, 4:17 PM", "Oct 28, 2025" in local-agnostic UTC-free form from the file's own clock.
pub fn modified_text(t: Option<SystemTime>, now: SystemTime) -> String {
    let Some(t) = t else { return "—".into() };
    let to_days = |s: SystemTime| secs(s) / 86_400;
    let (hms, d) = (secs(t) % 86_400, to_days(t));
    let clock = {
        let (h, m) = (hms / 3600, hms % 3600 / 60);
        format!("{}:{m:02} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" })
    };
    match to_days(now).saturating_sub(d) {
        0 => format!("Today, {clock}"),
        1 => format!("Yesterday, {clock}"),
        _ => {
            let c = chrono::DateTime::<chrono::Utc>::from(t);
            c.format("%b %-d, %Y").to_string()
        }
    }
}
