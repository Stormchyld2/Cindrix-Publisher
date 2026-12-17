//! The publication's saved working state. Standard Mode writes what the author arranged in Assembly (manuscript sources,
//! recognised chapters and their order, front and back matter, theme and version, publication settings) into the
//! document, so a saved book reopens with its Book Structure and settings and the manuscript need not be imported again.
//! The composed pages, artwork, layers and the manuscript revision baselines are part of the document itself.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::structure::{Entry, Source, Structure};
use crate::DesignApp;

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Record {
    v: u32,
    title: String,
    theme: String,
    theme_version: String,
    page_size: usize,
    layout: usize,
    pagination: bool,
    tables: bool,
    tables_cont: bool,
    toc: bool,
    openers: bool,
    headers: bool,
    styles: bool,
    sources: Vec<Source>,
    entries: Vec<Entry>,
    left_out: Vec<Entry>,
    selected: Option<usize>,
    pages: usize,
}

fn record_of(app: &DesignApp) -> Option<Record> {
    let a = &app.ui.standard.assembly;
    let (pages, _) = a.assembled.clone()?;
    Some(Record {
        v: VERSION,
        title: a.title.clone(),
        theme: a.theme.clone(),
        theme_version: a.theme_version(&a.theme),
        page_size: a.page_size,
        layout: a.layout,
        pagination: a.pagination,
        tables: a.tables,
        tables_cont: a.tables_cont,
        toc: a.toc,
        openers: a.openers,
        headers: a.headers,
        styles: a.styles,
        sources: a.structure.sources.clone(),
        entries: a.structure.entries.clone(),
        left_out: a.structure.left_out.clone(),
        selected: a.structure.selected,
        pages,
    })
}

/// Writes the book record into the open document when it differs from what is stored (called each frame in Standard Mode).
pub fn sync(app: &mut DesignApp) {
    let Some(rec) = record_of(app) else { return };
    let Ok(text) = serde_json::to_string(&rec) else { return };
    if app.ui.standard.assembly.record_cache.as_deref() == Some(text.as_str()) {
        return;
    }
    app.ui.standard.assembly.record_cache = Some(text.clone());
    let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let _ = app.run("publication.book", json!({"set": value}));
}

/// After a document is opened: rebuilds the Assembly screen from its book record. Returns whether one was found.
pub fn restore(app: &mut DesignApp) -> bool {
    let Ok(r) = app.run("publication.book", json!({})) else { return false };
    let Some(book) = r.get("book").filter(|b| !b.is_null()).cloned() else { return false };
    let Ok(rec) = serde_json::from_value::<Record>(book.clone()) else { return false };
    let a = &mut app.ui.standard.assembly;
    a.reset();
    a.title = rec.title;
    a.theme = rec.theme;
    a.page_size = rec.page_size;
    a.layout = rec.layout;
    a.pagination = rec.pagination;
    a.tables = rec.tables;
    a.tables_cont = rec.tables_cont;
    a.toc = rec.toc;
    a.openers = rec.openers;
    a.headers = rec.headers;
    a.styles = rec.styles;
    a.structure = Structure { sources: rec.sources, entries: rec.entries, left_out: rec.left_out, selected: rec.selected, ..Structure::default() };
    a.assembled = Some((rec.pages, a.theme.clone()));
    a.pages_view = true;
    super::assembly::after_restore(app);
    app.ui.standard.assembly.record_cache = record_of(app).and_then(|r| serde_json::to_string(&r).ok());
    true
}

/// Which open document the Assembly screen describes.
pub fn key_of(app: &DesignApp) -> Option<String> {
    app.session.doc().ok().map(|d| format!("{}:{}", d.uid, d.identity_epoch))
}

/// Each Standard Mode frame: when another document has become the active one, rebuilds Assembly from its saved book
/// record (or, if it has none, forgets the previous book so its record is never written into this document); then
/// keeps the stored record current.
pub fn track(app: &mut DesignApp) {
    let key = key_of(app);
    if app.ui.standard.assembly.doc_key == key {
        sync(app);
        return;
    }
    app.ui.standard.assembly.doc_key = key.clone();
    if key.is_none() {
        return;
    }
    if !restore(app) {
        let a = &mut app.ui.standard.assembly;
        a.assembled = None;
        a.record_cache = None;
    }
    app.ui.standard.assembly.doc_key = key;
}
