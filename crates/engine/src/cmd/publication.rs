//! `publication.*`: publication themes and Assemble Book.
//!
//! A publication theme is a self-contained folder: `theme.json` (the manifest: page size, margins, columns, paragraph
//! styles, how manuscript styles map onto them, running heads and folios, chapter openers, a background) and whatever
//! assets the manifest names (a background image, a template). Themes are found in the user's `PublicationThemes`
//! folder, so one is added, copied or customised by putting a folder there, never by changing the program. Two themes
//! are built in. Application appearance themes are a different thing and live elsewhere.
//!
//! `publication.assemble` builds a new native document from ordered manuscript files and a theme by running the
//! engine's own commands (file.new, style.paragraph.create, frame.create on the parent page, file.place, text.repaginate),
//! so the result is an ordinary editable DesignCraft document, not a generated artifact. Nothing here hardcodes a
//! genre: a rulebook, a novel and a cookbook differ only in their theme and manuscript.

use crate::cmd::has_doc;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use designcraft_doc::Content;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{CommandSpec, always, bad, cmd};
use crate::{Result, Session};

const FORMAT: &str = "cindrix-theme/1";
const DEFAULT_THEME: &str = "classic-book";
const PAGE_NUMBER: char = '\u{E000}';

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Margins {
    pub top: f64,
    pub bottom: f64,
    pub inside: f64,
    pub outside: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ThemePage {
    pub width: f64,
    pub height: f64,
    pub facing: bool,
    pub columns: u32,
    pub gutter: f64,
    pub margins: Margins,
    pub bleed: f64,
}

impl Default for ThemePage {
    fn default() -> Self {
        Self { width: 432.0, height: 648.0, facing: true, columns: 1, gutter: 14.0, margins: Margins { top: 54.0, bottom: 54.0, inside: 60.0, outside: 45.0 }, bleed: 9.0 }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ThemeStyle {
    pub name: String,
    pub based_on: Option<String>,
    pub para: Value,
    pub chars: Value,
}

/// A running head or folio line: its text (`{title}` is the publication title, `{page}` the page number), its style.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RunningLine {
    pub text: String,
    pub style: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChapterOpener {
    /// The theme style the manuscript's chapter headings map to; chapters start on a new page when `start` says so.
    pub style: String,
    /// `anywhere`, `nextPage`, `nextOddPage` (a right-hand page) or `nextEvenPage`.
    pub start: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Theme {
    pub format: String,
    pub name: String,
    pub description: String,
    pub version: String,
    pub author: String,
    pub page: ThemePage,
    pub styles: Vec<ThemeStyle>,
    /// Manuscript style name (as the importer reports it: `Normal`, `Heading 1`…) to a style of this theme.
    pub style_map: BTreeMap<String, String>,
    pub header: Option<RunningLine>,
    pub footer: Option<RunningLine>,
    pub chapter_opener: ChapterOpener,
    /// An image in the theme folder drawn behind every page (a parent-page item).
    pub background: Option<String>,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            format: FORMAT.into(),
            name: String::new(),
            description: String::new(),
            version: "1.0".into(),
            author: String::new(),
            page: ThemePage::default(),
            styles: Vec::new(),
            style_map: BTreeMap::new(),
            header: None,
            footer: None,
            chapter_opener: ChapterOpener::default(),
            background: None,
        }
    }
}

const CLASSIC_BOOK: &str = r#"{
  "format": "cindrix-theme/1", "name": "Classic Book", "version": "1.0", "author": "Cindrix",
  "description": "A single-column book: serif text, a new page for every chapter, running heads and folios.",
  "page": {"width": 432, "height": 648, "facing": true, "columns": 1, "gutter": 14, "bleed": 9,
           "margins": {"top": 60, "bottom": 66, "inside": 63, "outside": 49}},
  "styles": [
    {"name": "Body", "para": {"spaceAfter": 0, "firstLineIndent": 14, "align": "leftJustified"},
     "chars": {"fontFamily": "Source Serif 4", "fontStyle": "Regular", "size": 10.5, "leading": {"kind": "points", "value": 14.5}}},
    {"name": "Chapter Title", "para": {"spaceBefore": 90, "spaceAfter": 24, "align": "center"},
     "chars": {"fontFamily": "Source Sans 3", "fontStyle": "Regular", "size": 26, "leading": {"kind": "points", "value": 30}}},
    {"name": "Section Head", "para": {"spaceBefore": 14, "spaceAfter": 6},
     "chars": {"fontFamily": "Source Sans 3", "fontStyle": "Regular", "size": 13, "leading": {"kind": "points", "value": 16}}},
    {"name": "Subsection Head", "para": {"spaceBefore": 10, "spaceAfter": 4},
     "chars": {"fontFamily": "Source Sans 3", "fontStyle": "Regular", "size": 11, "leading": {"kind": "points", "value": 14}}}
  ],
  "styleMap": {"Normal": "Body", "Heading 1": "Chapter Title", "Heading 2": "Section Head", "Heading 3": "Subsection Head"},
  "header": {"text": "{title}", "style": "Running Head"},
  "footer": {"text": "{page}", "style": "Folio"},
  "chapterOpener": {"style": "Chapter Title", "start": "nextOddPage"}
}"#;

const FIELD_MANUAL: &str = r#"{
  "format": "cindrix-theme/1", "name": "Field Manual", "version": "1.0", "author": "Cindrix",
  "description": "A two-column reference book: compact text, heading hierarchy for rules and tables, chapters on a new page.",
  "page": {"width": 432, "height": 648, "facing": true, "columns": 2, "gutter": 14, "bleed": 9,
           "margins": {"top": 54, "bottom": 54, "inside": 54, "outside": 45}},
  "styles": [
    {"name": "Body", "para": {"spaceAfter": 6, "firstLineIndent": 0, "align": "leftJustified"},
     "chars": {"fontFamily": "Source Serif 4", "fontStyle": "Regular", "size": 9.5, "leading": {"kind": "points", "value": 12.5}}},
    {"name": "Chapter Title", "para": {"spaceBefore": 0, "spaceAfter": 14},
     "chars": {"fontFamily": "Source Sans 3", "fontStyle": "Regular", "size": 22, "leading": {"kind": "points", "value": 26}}},
    {"name": "Section Head", "para": {"spaceBefore": 10, "spaceAfter": 4},
     "chars": {"fontFamily": "Source Sans 3", "fontStyle": "Regular", "size": 12, "leading": {"kind": "points", "value": 15}}},
    {"name": "Subsection Head", "para": {"spaceBefore": 8, "spaceAfter": 3},
     "chars": {"fontFamily": "Source Sans 3", "fontStyle": "Regular", "size": 10, "leading": {"kind": "points", "value": 13}}}
  ],
  "styleMap": {"Normal": "Body", "Heading 1": "Chapter Title", "Heading 2": "Section Head", "Heading 3": "Subsection Head"},
  "header": {"text": "{title}", "style": "Running Head"},
  "footer": {"text": "{page}", "style": "Folio"},
  "chapterOpener": {"style": "Chapter Title", "start": "nextPage"}
}"#;


/// The starter themes shipped as folders in the repository's `themes/`: (id, theme.json, README, optional background).
const STARTERS: &[(&str, &str, &str, Option<&[u8]>)] = &[
    ("modern-ttrpg", include_str!("../../../../themes/modern-ttrpg/theme.json"), include_str!("../../../../themes/modern-ttrpg/README.txt"), None),
    ("fantasy-ttrpg", include_str!("../../../../themes/fantasy-ttrpg/theme.json"), include_str!("../../../../themes/fantasy-ttrpg/README.txt"), Some(include_bytes!("../../../../themes/fantasy-ttrpg/background.png"))),
    ("science-fiction", include_str!("../../../../themes/science-fiction/theme.json"), include_str!("../../../../themes/science-fiction/README.txt"), Some(include_bytes!("../../../../themes/science-fiction/background.png"))),
    ("post-apocalyptic", include_str!("../../../../themes/post-apocalyptic/theme.json"), include_str!("../../../../themes/post-apocalyptic/README.txt"), Some(include_bytes!("../../../../themes/post-apocalyptic/background.png"))),
    ("modern-nonfiction", include_str!("../../../../themes/modern-nonfiction/theme.json"), include_str!("../../../../themes/modern-nonfiction/README.txt"), None),
    ("blank-custom", include_str!("../../../../themes/blank-custom/theme.json"), include_str!("../../../../themes/blank-custom/README.txt"), None),
];

/// Marks a themes folder whose starter themes were installed once; a starter the author then deletes stays deleted.
const STARTERS_MARK: &str = ".starter-themes-installed";

/// Writes the starter themes as ordinary theme folders into `dir`. A folder that exists is never touched.
fn install_starters(dir: &Path, force: bool) -> std::result::Result<(Vec<String>, Vec<String>), String> {
    let mark = dir.join(STARTERS_MARK);
    if !force && crate::io::exists(&mark) {
        return Ok((Vec::new(), STARTERS.iter().map(|s| s.0.to_string()).collect()));
    }
    crate::io::create_dir_all(dir)?;
    let (mut installed, mut kept) = (Vec::new(), Vec::new());
    for (id, json, readme, bg) in STARTERS {
        let dest = dir.join(id);
        if crate::io::exists(&dest) {
            kept.push((*id).to_string());
            continue;
        }
        crate::io::create_dir_all(&dest)?;
        crate::io::write_file(dest.join("theme.json"), json.as_bytes())?;
        crate::io::write_file(dest.join("README.txt"), readme.as_bytes())?;
        if let Some(bytes) = bg {
            crate::io::write_file(dest.join("background.png"), bytes)?;
        }
        installed.push((*id).to_string());
    }
    crate::io::write_file(mark, b"Starter themes were installed here once. Delete this file to install any that are missing again.\n")?;
    Ok((installed, kept))
}

fn starter_themes(s: &mut Session, p: &Value) -> Result<Value> {
    let _ = s;
    const ID: &str = "publication.theme.starters";
    let dir = themes_dir(p).ok_or_else(|| bad(ID, "no themes folder is available here"))?;
    let force = p.get("force").and_then(Value::as_bool).unwrap_or(false);
    let (installed, kept) = install_starters(&dir, force).map_err(|e| bad(ID, e))?;
    Ok(json!({"folder": dir.to_string_lossy(), "installed": installed, "kept": kept}))
}

/// `publication.book`: reads the book record the application keeps in the document, or replaces it.
fn book_record(s: &mut Session, p: &Value) -> Result<Value> {
    if let Some(v) = p.get("set") {
        let v = if v.is_null() { None } else { Some(v.clone()) };
        s.edit(|d, _| {
            if d.book != v {
                d.book = v;
            }
            Ok(())
        })?;
    }
    let book = s.doc()?.doc.book.clone();
    Ok(json!({"book": book}))
}

fn theme_folder(s: &mut Session, p: &Value) -> Result<Value> {
    let _ = s;
    const ID: &str = "publication.theme.folder";
    let dir = themes_dir(p).ok_or_else(|| bad(ID, "no themes folder is available here"))?;
    crate::io::create_dir_all(&dir).map_err(|e| bad(ID, e))?;
    Ok(json!({"folder": dir.to_string_lossy()}))
}

const BUILT_IN: &[(&str, &str)] = &[("classic-book", CLASSIC_BOOK), ("field-manual", FIELD_MANUAL)];

/// A theme and where it came from (its folder, for the assets it names).
struct Found {
    id: String,
    theme: Theme,
    folder: Option<PathBuf>,
}

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "publication.themes",
            "Publication Themes",
            ["File", "Publication"],
            None,
            "{themesDir?} → {themes: [{id, name, description, source: builtIn|folder, path?, problems?}]} the publication themes available: the built-in ones and every folder with a theme.json in the user's PublicationThemes folder (or `themesDir`)",
            always,
            themes
        ),
        cmd!(
            "publication.theme.import",
            "Import Publication Theme…",
            ["File", "Publication"],
            None,
            "{path (a theme folder holding theme.json), themesDir?} → {id, name} copies the folder into the user's themes folder; a theme that fails validation is refused and nothing is copied",
            always,
            import_theme
        ),
        cmd!(
            "publication.theme.starters",
            "Install Starter Themes",
            ["File", "Publication"],
            None,
            "{themesDir?, force?} → {folder, installed: [id], kept: [id]} writes the starter themes (Modern TTRPG, Fantasy TTRPG, Science fiction, Post-apocalyptic, Modern nonfiction, Blank / custom) into the themes folder as ordinary theme folders, once; a folder that exists is never changed, and a starter you delete stays deleted unless `force` is true",
            always,
            starter_themes
        ),
        cmd!(
            "publication.book",
            "Publication Book Record",
            ["File", "Publication"],
            None,
            "{set?: object | null} → {book} reads (or replaces) the record of how the book was arranged in Assembly: sources, chapters and their order, theme and settings. It is saved with the document",
            has_doc,
            book_record
        ),
        cmd!(
            "publication.theme.folder",
            "Publication Themes Folder",
            ["File", "Publication"],
            None,
            "{themesDir?} → {folder} the folder publication themes are installed in (created if it is missing): copy a theme folder into it and refresh the list",
            always,
            theme_folder
        ),
        cmd!(
            "publication.theme.duplicate",
            "Duplicate Publication Theme",
            ["File", "Publication"],
            None,
            "{theme (id), name, themesDir?} → {id, name} a customisable copy of a built-in or installed theme, in the user's themes folder",
            always,
            duplicate_theme
        ),
        cmd!(
            "publication.assemble",
            "Assemble Book…",
            ["File", "Publication"],
            None,
            "{files: [manuscript paths in chapter order: .md, .txt, .docx, .rtf], order?: {path: [chapter numbers from publication.scan, in book order; a number left out leaves that chapter out and says so in warnings]}, theme?: id (default classic-book), title?, width?, height? (override the theme's page size, points), columns?, tableSpan?, tableContinue?, toc?, runningLines?, chapterOpeners?, themeStyles? (switches, true unless noted; toc is false), themesDir?} → {title, theme, pages, chapters, warnings} builds a new editable publication in the active window. A missing file or unknown theme is an error before anything is built; no manuscript text is dropped.",
            always,
            assemble
        ),
        cmd!(
            "publication.placeArtwork",
            "Place Artwork in Book",
            ["File", "Publication"],
            None,
            "{path (an image file), spread?: index (0), x?, y? (spread coordinates of the drop point; default the top left of the text), width? (points; honoured exactly), size? (column | free | textWidth (across the columns) | halfPage | fullPage: the text area, the picture fills it), snap? (snap to the text column; default true only when no width or size is asked for), span? (same as size textWidth), wrap? (true), gap? (points of space between artwork and text, 8)} → {item, story, width, height, snapped, pagesBefore, pagesAfter} places the picture at the point, turns text wrap on so the manuscript flows around it, and repaginates the story. Snapping to a column is only a convenience: any position and size can be asked for, and preflight reports artwork that covers a table. The image file is linked, never changed.",
            has_doc,
            place_artwork
        ),
        cmd!(
            "publication.insertBlock",
            "Insert Block in Book",
            ["File", "Publication"],
            None,
            "{kind: callout | dataTable, spread?: index (0), x?, y? (spread coordinates; default the top left of the text), width? (points; default the column), height? (callout; points, 90), rows?, cols? (dataTable: 4 and 2), text? (callout: its text), snap? (snap to the column; default true only without a width), gap? (wrap gap, 8)} → {item, story, width, pagesBefore, pagesAfter} adds an editable boxed text frame to the page (a tinted callout, or a bordered frame holding a table) that the manuscript text wraps around, then repaginates",
            has_doc,
            insert_block
        ),
        cmd!(
            "publication.anchorArtwork",
            "Anchor Artwork to Text",
            ["File", "Publication"],
            None,
            "{item (a picture on a page), position?: aboveLine (default) | inline} → {story, pos, index, pagesBefore, pagesAfter} anchors the picture to the paragraph it sits beside, so it moves with that text when the manuscript reflows. A picture wider than the column cannot be anchored in it and is refused with nothing changed. `anchored.release` puts it back on the page.",
            has_doc,
            anchor_artwork
        ),
    ]
}

// ---------------------------------------------------------------------------------------------------------------
// Theme folders

fn themes_dir(p: &Value) -> Option<PathBuf> {
    p.get("themesDir").and_then(Value::as_str).map(PathBuf::from).or_else(|| crate::profile::settings_dir().map(|d| d.join("PublicationThemes")))
}

fn slug(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
}

/// Why a theme can't be used: one line each. An empty list is a usable theme.
pub fn validate(t: &Theme, folder: Option<&Path>) -> Vec<String> {
    let mut out = Vec::new();
    if t.format != FORMAT {
        out.push(format!("format is `{}`, expected `{FORMAT}`", t.format));
    }
    if t.name.trim().is_empty() {
        out.push("name is empty".into());
    }
    let pg = &t.page;
    if !(pg.width.is_finite() && pg.height.is_finite()) || pg.width < 72.0 || pg.height < 72.0 || pg.width > 5000.0 || pg.height > 5000.0 {
        out.push("page size must be between 72 and 5000 points".into());
    }
    if !(1..=12).contains(&pg.columns) {
        out.push("columns must be 1 to 12".into());
    }
    let m = &pg.margins;
    if [m.top, m.bottom, m.inside, m.outside, pg.gutter, pg.bleed].iter().any(|v| !v.is_finite() || *v < 0.0) || m.inside + m.outside >= pg.width || m.top + m.bottom >= pg.height {
        out.push("margins leave no room for text".into());
    }
    let names: Vec<&str> = t.styles.iter().map(|s| s.name.as_str()).collect();
    if names.iter().any(|n| n.trim().is_empty()) {
        out.push("a style has no name".into());
    }
    for (from, to) in &t.style_map {
        if !names.contains(&to.as_str()) {
            out.push(format!("styleMap maps `{from}` to `{to}`, which the theme does not define"));
        }
    }
    if let Some(bg) = &t.background {
        match folder {
            Some(f) if crate::io::is_file(f.join(bg)) => {}
            Some(_) => out.push(format!("background `{bg}` is not in the theme folder")),
            None => out.push("a built-in theme cannot name a background file".into()),
        }
    }
    out
}

fn read_theme(folder: &Path) -> std::result::Result<Theme, String> {
    let text = crate::io::read_to_string(folder.join("theme.json")).map_err(|e| format!("theme.json: {e}"))?;
    serde_json::from_str::<Theme>(&text).map_err(|e| format!("theme.json: {e}"))
}

/// Every theme: built in first, then the folders (a folder named like a built-in theme replaces it, so a built-in
/// theme can be customised in place by duplicating it).
fn find_all(dir: Option<&Path>) -> Vec<(Found, Vec<String>)> {
    let mut out: Vec<(Found, Vec<String>)> = BUILT_IN
        .iter()
        .filter_map(|(id, json)| serde_json::from_str::<Theme>(json).ok().map(|theme| (Found { id: (*id).to_string(), theme, folder: None }, Vec::new())))
        .collect();
    let Some(dir) = dir else { return out };
    let Ok(entries) = crate::io::read_dir(dir) else { return out };
    let mut folders: Vec<PathBuf> = entries.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| crate::io::is_file(p.join("theme.json"))).collect();
    folders.sort();
    for f in folders {
        let id = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let (theme, mut problems) = match read_theme(&f) {
            Ok(t) => (t, Vec::new()),
            Err(e) => (Theme { name: id.clone(), ..Theme::default() }, vec![e]),
        };
        if problems.is_empty() {
            problems = validate(&theme, Some(&f));
        }
        out.retain(|(o, _)| o.id != id);
        out.push((Found { id, theme, folder: Some(f) }, problems));
    }
    out
}

fn themes(s: &mut Session, p: &Value) -> Result<Value> {
    let _ = s;
    let list: Vec<Value> = find_all(themes_dir(p).as_deref())
        .into_iter()
        .map(|(f, problems)| {
            let mut v = json!({"id": f.id, "name": f.theme.name, "description": f.theme.description, "version": f.theme.version, "source": if f.folder.is_some() { "folder" } else { "builtIn" }});
            if let Some(path) = &f.folder {
                v["path"] = json!(path.to_string_lossy());
            }
            if !problems.is_empty() {
                v["problems"] = json!(problems);
            }
            v
        })
        .collect();
    Ok(json!({ "themes": list }))
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    crate::io::create_dir_all(to).map_err(std::io::Error::other)?;
    for e in crate::io::read_dir(from)? {
        let e = e?;
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if crate::io::is_dir(&src) {
            copy_dir(&src, &dst)?;
        } else {
            let bytes = crate::io::read(&src)?;
            crate::io::write_file(&dst, &bytes).map_err(std::io::Error::other)?;
        }
    }
    Ok(())
}

fn import_theme(s: &mut Session, p: &Value) -> Result<Value> {
    let _ = s;
    const ID: &str = "publication.theme.import";
    let src = PathBuf::from(p.get("path").and_then(Value::as_str).ok_or_else(|| bad(ID, "`path` is required"))?);
    let theme = read_theme(&src).map_err(|e| bad(ID, e))?;
    let problems = validate(&theme, Some(&src));
    if !problems.is_empty() {
        return Err(bad(ID, format!("not a usable theme: {}", problems.join("; "))));
    }
    let dir = themes_dir(p).ok_or_else(|| bad(ID, "no themes folder is available here"))?;
    let id = slug(&theme.name);
    if id.is_empty() {
        return Err(bad(ID, "the theme's name has no letters or digits"));
    }
    let dest = dir.join(&id);
    if crate::io::exists(&dest) {
        return Err(bad(ID, format!("a theme `{id}` is already installed; duplicate it under another name or remove the folder first")));
    }
    copy_dir(&src, &dest).map_err(|e| bad(ID, format!("copying the theme: {e}")))?;
    Ok(json!({"id": id, "name": theme.name}))
}

fn duplicate_theme(s: &mut Session, p: &Value) -> Result<Value> {
    let _ = s;
    const ID: &str = "publication.theme.duplicate";
    let dir = themes_dir(p).ok_or_else(|| bad(ID, "no themes folder is available here"))?;
    let want = p.get("theme").and_then(Value::as_str).ok_or_else(|| bad(ID, "`theme` is required"))?;
    let name = p.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()).ok_or_else(|| bad(ID, "`name` is required"))?;
    let (found, _) = find_all(Some(&dir)).into_iter().find(|(f, _)| f.id == want).ok_or_else(|| bad(ID, format!("no theme `{want}`")))?;
    let id = slug(name);
    if id.is_empty() {
        return Err(bad(ID, "the name has no letters or digits"));
    }
    let dest = dir.join(&id);
    if crate::io::exists(&dest) {
        return Err(bad(ID, format!("`{id}` already exists")));
    }
    match &found.folder {
        Some(f) => copy_dir(f, &dest).map_err(|e| bad(ID, format!("copying the theme: {e}")))?,
        None => crate::io::create_dir_all(&dest).map_err(|e| bad(ID, e))?,
    }
    let mut theme = found.theme;
    theme.name = name.to_string();
    let text = serde_json::to_string_pretty(&theme).map_err(|e| bad(ID, e.to_string()))?;
    crate::io::write_file(dest.join("theme.json"), text.as_bytes()).map_err(|e| bad(ID, format!("writing theme.json: {e}")))?;
    Ok(json!({"id": id, "name": name}))
}

// ---------------------------------------------------------------------------------------------------------------
// Assemble Book

fn run(s: &mut Session, name: &str, params: Value) -> Result<Value> {
    s.execute(name, &params)
}

fn create_style(s: &mut Session, st: &ThemeStyle) -> Result<()> {
    let mut p = json!({"name": st.name});
    if let Some(b) = &st.based_on {
        p["basedOn"] = json!(b);
    }
    if !st.para.is_null() {
        p["para"] = st.para.clone();
    }
    if !st.chars.is_null() {
        p["chars"] = st.chars.clone();
    }
    // A document starts with a few styles of its own; a theme that redefines one edits it.
    if s.execute("style.paragraph.create", &p).is_err() {
        s.execute("style.paragraph.edit", &p)?;
    }
    Ok(())
}

fn fill(text: &str, title: &str) -> String {
    text.replace("{title}", title).replace("{page}", &PAGE_NUMBER.to_string())
}

/// A running line on parent page 0: one text frame per page of the parent spread, set in `style`.
fn add_running_line(s: &mut Session, line: &RunningLine, title: &str, page: &ThemePage, top: bool) -> Result<()> {
    let m = &page.margins;
    let (y0, y1) = if top { ((m.top - 30.0).max(6.0), (m.top - 12.0).max(18.0)) } else { (page.height - m.bottom + 14.0, page.height - m.bottom + 32.0) };
    let sides: Vec<(f64, f64, &str)> = if page.facing {
        vec![(m.outside, page.width - m.inside, "left"), (page.width + m.inside, 2.0 * page.width - m.outside, "right")]
    } else {
        vec![(m.inside, page.width - m.outside, "right")]
    };
    for (x0, x1, side) in sides {
        let made = run(s, "frame.create", json!({"spread": {"kind": "parent", "index": 0}, "rect": [x0, y0, x1, y1], "content": "text", "text": fill(&line.text, title)}))?;
        let Some(id) = made.get("id").and_then(Value::as_u64) else { continue };
        // The outside edge: left-aligned on a left page, right-aligned on a right page.
        let style = format!("{} {}", if line.style.is_empty() { "Running Line" } else { &line.style }, if side == "left" { "Left" } else { "Right" });
        run(s, "selection.set", json!({"ids": [id]}))?;
        s.execute("style.paragraph.apply", &json!({"name": style}))?;
    }
    Ok(())
}

fn first_text_frame(s: &Session) -> Option<u64> {
    s.doc().ok()?.doc.spreads.first()?.items.iter().find(|i| matches!(i.content, Content::Text(_))).map(|i| i.id.0)
}

fn assemble(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "publication.assemble";
    let files: Vec<PathBuf> = p
        .get("files")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| bad(ID, "`files` must list at least one manuscript file"))?
        .iter()
        .map(|v| v.as_str().map(PathBuf::from).ok_or_else(|| bad(ID, "`files` holds only paths")))
        .collect::<Result<_>>()?;
    let missing: Vec<String> = files.iter().filter(|f| !crate::io::is_file(f)).map(|f| f.display().to_string()).collect();
    if !missing.is_empty() {
        return Err(bad(ID, format!("manuscript files not found, nothing was built: {}", missing.join(", "))));
    }
    let want = p.get("theme").and_then(Value::as_str).unwrap_or(DEFAULT_THEME);
    let all = find_all(themes_dir(p).as_deref());
    let (found, problems) = all.into_iter().find(|(f, _)| f.id == want).ok_or_else(|| bad(ID, format!("no publication theme `{want}`")))?;
    if !problems.is_empty() {
        return Err(bad(ID, format!("theme `{want}` is not usable: {}", problems.join("; "))));
    }
    let mut theme = found.theme.clone();
    let title = p
        .get("title")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| files.first().and_then(|f| f.file_stem()).map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "Untitled".into());
    if let Some(w) = p.get("width").and_then(Value::as_f64).filter(|w| w.is_finite() && *w >= 72.0) {
        theme.page.width = w;
    }
    if let Some(h) = p.get("height").and_then(Value::as_f64).filter(|h| h.is_finite() && *h >= 72.0) {
        theme.page.height = h;
    }
    if let Some(c) = p.get("columns").and_then(Value::as_u64).filter(|c| (1..=12).contains(c)) {
        theme.page.columns = c as u32;
    }
    // The Automatic Composition switches (all on unless the author turns one off).
    let on = |k: &str| p.get(k).and_then(Value::as_bool).unwrap_or(true);
    if !on("runningLines") {
        theme.header = None;
        theme.footer = None;
    }
    if !on("chapterOpeners") {
        theme.chapter_opener.start.clear();
    }
    if !on("themeStyles") {
        theme.style_map.clear();
    }
    let problems = validate(&theme, found.folder.as_deref());
    if !problems.is_empty() {
        return Err(bad(ID, format!("the page size does not suit this theme: {}", problems.join("; "))));
    }

    // The chapter style starts chapters where the theme says (never the importer's guess).
    let opener = theme.chapter_opener.clone();
    if !opener.style.is_empty()
        && !opener.start.is_empty()
        && opener.start != "anywhere"
        && let Some(st) = theme.styles.iter_mut().find(|st| st.name == opener.style)
    {
        if !st.para.is_object() {
            st.para = json!({});
        }
        st.para["startParagraph"] = json!(opener.start);
    }

    let pg = &theme.page;
    run(
        s,
        "file.new",
        json!({"width": pg.width, "height": pg.height, "pages": 1, "facingPages": pg.facing, "columns": pg.columns, "gutter": pg.gutter,
               "margins": {"top": pg.margins.top, "bottom": pg.margins.bottom, "inside": pg.margins.inside, "outside": pg.margins.outside},
               "bleed": pg.bleed, "title": title, "primaryTextFrame": true}),
    )?;
    // A manuscript's symbols (arrows, bullets, check marks) must not print as empty boxes where the theme's font lacks
    // them: the book draws them from other fonts, and Preflight still names any character no font has.
    run(s, "document.preferences", json!({"glyphFallback": true}))?;
    for st in &theme.styles {
        create_style(s, st)?;
    }
    // The alignment pairs the running lines need, built from the theme's own style when it has one.
    for base in [theme.header.as_ref(), theme.footer.as_ref()].into_iter().flatten() {
        let name = if base.style.is_empty() { "Running Line".to_string() } else { base.style.clone() };
        let own = theme.styles.iter().find(|st| st.name == name).cloned();
        for (side, align) in [("Left", "left"), ("Right", "right")] {
            let mut st = own.clone().unwrap_or_else(|| ThemeStyle {
                name: name.clone(),
                chars: json!({"fontFamily": "Source Sans 3", "fontStyle": "Regular", "size": 8, "leading": {"kind": "points", "value": 10}}),
                ..ThemeStyle::default()
            });
            st.name = format!("{name} {side}");
            if !st.para.is_object() {
                st.para = json!({});
            }
            st.para["align"] = json!(align);
            create_style(s, &st)?;
        }
    }
    let mut warnings: Vec<String> = Vec::new();
    if let (Some(bg), Some(folder)) = (&theme.background, &found.folder) {
        let w = if pg.facing { 2.0 * pg.width } else { pg.width };
        let made = run(s, "frame.create", json!({"spread": {"kind": "parent", "index": 0}, "rect": [0.0, 0.0, w, pg.height], "content": "graphic"}))?;
        if let Some(id) = made.get("id").and_then(Value::as_u64) {
            run(s, "file.place", json!({"path": folder.join(bg).to_string_lossy(), "frame": id}))?;
            run(s, "object.fit", json!({"mode": "fillProportionally", "ids": [id]}))?;
        }
    }
    if let Some(h) = &theme.header {
        add_running_line(s, h, &title, pg, true)?;
    }
    if let Some(f) = &theme.footer {
        add_running_line(s, f, &title, pg, false)?;
    }

    let frame = first_text_frame(s).ok_or_else(|| bad(ID, "the new document has no text frame to flow the manuscript into"))?;
    let style_map = json!(theme.style_map);
    let mut story = 0u64;
    let mut expected_len = 0usize;
    // Where each chapter starts in the story, for the manuscript record.
    let mut starts: Vec<usize> = Vec::new();
    for (i, file) in files.iter().enumerate() {
        if i > 0 {
            // The next chapter goes on the end of the same story, so the text threads and paginates as one book.
            let (mut end, open) = s
                .doc()?
                .doc
                .story(designcraft_doc::StoryId(story))
                .map(|st| (st.text.len(), !st.text.ends_with('\n')))
                .unwrap_or((0, false));
            run(s, "text.select", json!({"story": story, "anchor": end, "focus": end}))?;
            if open {
                // A file that doesn't end in a line break would otherwise take the next chapter's first heading into
                // its last paragraph, losing the heading's style (and its place in the contents).
                run(s, "text.insert", json!({"text": "\n"}))?;
                end += 1;
                run(s, "text.select", json!({"story": story, "anchor": end, "focus": end}))?;
            }
        }
        starts.push(if i == 0 { 0 } else { s.doc()?.doc.story(designcraft_doc::StoryId(story)).map(|st| st.text.len()).unwrap_or(0) });
        let mut params = json!({"path": file.to_string_lossy(), "styleMap": style_map, "styleConflicts": "useExisting", "detectHeadings": true});
        if i == 0 {
            params["frame"] = json!(frame);
        }
        let placed = run(s, "file.place", params).map_err(|e| bad(ID, format!("{}: {e}", file.display())))?;
        if let Some(st) = placed.get("story").and_then(Value::as_u64) {
            story = st;
        }
        if let Some(w) = placed.get("warnings").and_then(Value::as_array) {
            warnings.extend(w.iter().filter_map(Value::as_str).map(|w| format!("{}: {w}", file.display())));
        }
        let order = p.get("order").and_then(|o| o.get(file.to_string_lossy().as_ref())).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).map(|n| n as usize).collect::<Vec<_>>());
        if let Some(order) = order {
            let begin = starts.last().copied().unwrap_or(0);
            warnings.extend(super::outline::apply_order(s, story, begin, file, &order, &found.theme.style_map)?);
        }
        let now = s.doc()?.doc.story(designcraft_doc::StoryId(story)).map(|st| st.text.len()).unwrap_or(0);
        if now <= expected_len {
            return Err(bad(ID, format!("{} added no text to the publication; the build stopped rather than drop it", file.display())));
        }
        expected_len = now;
    }
    // Code and Word's default faces arrive by name. Where this computer lacks one, the bundled family of the same kind
    // stands in, so Preflight has no font to block publishing.
    warnings.extend(bundle_fallback_fonts(s)?);
    let spanned = set_tables(s, story, &theme.page, on("tableSpan"), on("tableContinue"))?;
    let paginated = run(s, "text.repaginate", json!({"story": story}))?;
    if paginated.get("overset").and_then(Value::as_bool) == Some(true) {
        warnings.push("some text did not fit even after adding pages".into());
    }
    let toc_styles: Vec<&str> = ["Heading 1", "Heading 2"].iter().filter_map(|h| found.theme.style_map.get(*h)).map(String::as_str).collect();
    if p.get("toc").and_then(Value::as_bool).unwrap_or(false)
        && let Err(e) = s.execute("toc.generate", &json!({"styles": toc_styles}))
    {
        warnings.push(format!("the table of contents was not generated: {e}"));
    }
    record_manuscript(s, &files, &starts, story, &theme, on("tableSpan"), on("tableContinue"));
    let pages = s.doc()?.doc.spreads.iter().map(|sp| sp.pages.len()).sum::<usize>();
    Ok(json!({"title": title, "theme": want, "pages": pages, "chapters": files.len(), "story": story, "tablesSpanned": spanned, "warnings": warnings}))
}

/// Replaces a missing well-known office or typewriter face (Times New Roman, Calibri, Courier New and their kin) with the
/// bundled family of the same kind, so Preflight has no font to block publishing and the pages look the same wherever
/// the book is opened. Any other missing font is the author's choice: it is left alone and Preflight names it.
fn bundle_fallback_fonts(s: &mut Session) -> Result<Vec<String>> {
    const KINDS: [(&str, &[&str]); 3] = [
        ("JetBrains Mono", &["Courier New", "Courier", "Consolas", "Lucida Console"]),
        ("Source Serif 4", &["Times New Roman", "Times", "Cambria", "Georgia", "Garamond", "Book Antiqua", "Palatino Linotype"]),
        ("Source Sans 3", &["Calibri", "Arial", "Helvetica", "Verdana", "Segoe UI", "Tahoma", "Trebuchet MS"]),
    ];
    let listed = run(s, "font.list", json!({}))?;
    let mut notes: Vec<String> = Vec::new();
    let mut done: Vec<String> = Vec::new();
    for f in listed.as_array().map(Vec::as_slice).unwrap_or_default() {
        let family = f.get("family").and_then(Value::as_str).unwrap_or_default();
        if f.get("missing").and_then(Value::as_bool) != Some(true) || done.iter().any(|d| d == family) {
            continue;
        }
        let Some((to, _)) = KINDS.iter().find(|(_, names)| names.contains(&family)) else { continue };
        run(s, "font.replace", json!({"family": family, "toFamily": to}))?;
        done.push(family.to_string());
        notes.push(format!("{family} is not installed here; its text uses the bundled {to}."));
    }
    Ok(notes)
}

/// A table whose columns can't hold their longest words in one column of text is set across the columns, the way a
/// designer would, instead of shrinking the type or breaking words (tables that fit stay in their column). Header rows
/// repeat when a table runs onto another page. Returns how many tables were set across the columns.
fn set_tables(s: &mut Session, story: u64, page: &ThemePage, span: bool, repeat: bool) -> Result<usize> {
    let sid = designcraft_doc::StoryId(story);
    let mut spanned = 0usize;
    if span && page.columns > 1 {
        let tw = page.width - page.margins.inside - page.margins.outside;
        let col_w = (tw - page.gutter * f64::from(page.columns - 1)) / f64::from(page.columns);
        let narrow: Vec<u64> = s.doc()?.doc.story(sid).map(|st| st.tables.iter().filter(|(_, t)| !t.columns_fit_words(col_w)).map(|(id, _)| *id).collect()).unwrap_or_default();
        for id in narrow {
            run(s, "table.options", json!({"story": story, "table": id, "placement": {"kind": "spanColumns"}}))?;
            spanned += 1;
        }
    }
    let all: Vec<u64> = s.doc()?.doc.story(sid).map(|st| st.tables.keys().copied().collect()).unwrap_or_default();
    for id in all {
        run(s, "table.options", json!({"story": story, "table": id, "repeatHeader": repeat}))?;
    }
    Ok(spanned)
}

/// Keeps what the book was assembled from, so a revised manuscript can be brought in without overwriting manual work
/// (`publication.revise`). A chapter's fingerprint is taken now, after the tables were set, so only later edits change it.
fn record_manuscript(s: &mut Session, files: &[PathBuf], starts: &[usize], story: u64, theme: &Theme, span: bool, repeat: bool) {
    let (pg, style_map) = (&theme.page, &theme.style_map);
    let Ok(st) = s.doc() else { return };
    let Some(sty) = st.doc.story(designcraft_doc::StoryId(story)) else { return };
    let total = sty.text.len();
    let tw = pg.width - pg.margins.inside - pg.margins.outside;
    let col_w = (tw - pg.gutter * f64::from(pg.columns.saturating_sub(1))) / f64::from(pg.columns.max(1));
    let mut chapters = Vec::new();
    for (i, file) in files.iter().enumerate() {
        let a = starts.get(i).copied().unwrap_or(0);
        let b = starts.get(i + 1).copied().unwrap_or(total);
        let head = sty.text.get(a..b).and_then(|t| t.lines().next()).unwrap_or("").chars().take(200).collect::<String>();
        chapters.push(designcraft_doc::manuscript::ManuscriptChapter {
            source: file.to_string_lossy().into_owned(),
            source_hash: crate::io::read(file).map(|b| designcraft_doc::manuscript::fingerprint(&b)).unwrap_or(0),
            head,
            len: b - a,
            sig: designcraft_doc::manuscript::chapter_signature(sty, a..b),
        });
    }
    let rec = designcraft_doc::manuscript::Manuscript { story, chapters, style_map: style_map.clone(), span_tables: span, column_width: col_w, repeat_header: repeat };
    let _ = s.edit(|d, _| {
        d.manuscript = Some(rec);
        Ok(())
    });
}

/// The text frame of spread `spread` that holds the point (or the first one), with its text area on the spread, its
/// column count and gutter.
fn frame_at(d: &designcraft_doc::Document, spread: usize, x: Option<f64>, y: Option<f64>) -> Option<(designcraft_doc::StoryId, designcraft_geom::Rect, u32, f64)> {
    let sp = d.spreads.get(spread)?;
    let frames: Vec<_> = sp
        .items
        .iter()
        .filter_map(|it| {
            let tf = it.text_frame()?;
            Some((tf.story, d.text_xf(it).transform_rect_bbox(it.text_area()), tf.options.columns.max(1), tf.options.gutter))
        })
        .collect();
    let hit = |r: &designcraft_geom::Rect| matches!((x, y), (Some(x), Some(y)) if x >= r.x0 && x <= r.x1 && y >= r.y0 && y <= r.y1);
    frames.iter().find(|f| hit(&f.1)).or_else(|| frames.first()).copied()
}

fn place_artwork(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "publication.placeArtwork";
    let path = p.get("path").and_then(Value::as_str).ok_or_else(|| bad(ID, "`path`: the image file"))?;
    if !crate::io::is_file(path) {
        return Err(bad(ID, format!("{path} is not a file; nothing was placed")));
    }
    let num = |k: &str| p.get(k).and_then(Value::as_f64).filter(|v| v.is_finite());
    let spread = p.get("spread").and_then(Value::as_u64).unwrap_or(0) as usize;
    let wrap = p.get("wrap").and_then(Value::as_bool).unwrap_or(true);
    let gap = num("gap").unwrap_or(8.0).max(0.0);
    let (story, area, cols, gutter) =
        frame_at(&s.doc()?.doc, spread, num("x"), num("y")).ok_or_else(|| bad(ID, "that spread has no text frame to place the artwork beside; nothing was placed"))?;
    let col_w = ((area.width() - gutter * f64::from(cols - 1)) / f64::from(cols)).max(10.0);
    // How the picture is sized. Snapping to the column is a convenience for a picture dropped without a size: a size
    // asked for (`width`, `size`) is always honoured exactly, and `snap` turns the convenience on or off explicitly.
    let size = p.get("size").and_then(Value::as_str).unwrap_or(if p.get("span").and_then(Value::as_bool) == Some(true) { "textWidth" } else { "" });
    if !["", "column", "free", "textWidth", "halfPage", "fullPage"].contains(&size) {
        return Err(bad(ID, format!("unknown size `{size}` (column, free, textWidth, halfPage, fullPage)")));
    }
    let snap = p.get("snap").and_then(Value::as_bool).unwrap_or(size.is_empty() && num("width").is_none() || size == "column");
    let at_x = num("x").unwrap_or(area.x0);
    let col_x = {
        let col = (((at_x - area.x0) / (col_w + gutter)).floor().max(0.0) as u32).min(cols - 1);
        area.x0 + f64::from(col) * (col_w + gutter)
    };
    // (x, y, width, height?) in spread coordinates; a height means the picture fills that frame (cropped, not squashed).
    let (x, y, width, height) = match size {
        "textWidth" => (area.x0, num("y").unwrap_or(area.y0).clamp(area.y0, area.y1), area.width(), None),
        "halfPage" => (area.x0, num("y").unwrap_or(area.y0).clamp(area.y0, area.y1 - area.height() / 2.0), area.width(), Some(area.height() / 2.0)),
        "fullPage" => (area.x0, area.y0, area.width(), Some(area.height())),
        _ if snap => (col_x, num("y").unwrap_or(area.y0).clamp(area.y0, area.y1), num("width").map_or(col_w, |w| w.min(col_w)).max(10.0), None),
        _ => (at_x, num("y").unwrap_or(area.y0), num("width").unwrap_or(col_w).max(10.0), None),
    };
    let pages_before = s.doc()?.doc.pages().count();
    let item = if let Some(h) = height {
        let made = run(s, "frame.create", json!({"spread": spread, "rect": [x, y, x + width, y + h], "content": "graphic"}))?;
        let id = made.get("id").and_then(Value::as_u64).ok_or_else(|| bad(ID, "the picture frame was not made"))?;
        run(s, "file.place", json!({"path": path, "frame": id, "link": true}))?;
        run(s, "object.fit", json!({"mode": "fillProportionally", "ids": [id]}))?;
        id
    } else {
        let placed = run(s, "file.place", json!({"path": path, "spread": spread, "x": x, "y": y, "width": width, "link": true}))?;
        placed.get("id").and_then(Value::as_u64).ok_or_else(|| bad(ID, "the picture was not placed"))?
    };
    if wrap {
        run(s, "object.textWrap", json!({"ids": [item], "mode": "boundingBox", "offset": gap}))?;
    }
    run(s, "text.repaginate", json!({"story": story.0}))?;
    let pages_after = s.doc()?.doc.pages().count();
    Ok(json!({"item": item, "story": story.0, "width": width, "height": height, "snapped": snap, "x": x, "y": y, "pagesBefore": pages_before, "pagesAfter": pages_after}))
}

fn insert_block(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "publication.insertBlock";
    let kind = p.get("kind").and_then(Value::as_str).unwrap_or("");
    if kind != "callout" && kind != "dataTable" {
        return Err(bad(ID, "`kind` is callout or dataTable"));
    }
    let num = |k: &str| p.get(k).and_then(Value::as_f64).filter(|v| v.is_finite());
    let spread = p.get("spread").and_then(Value::as_u64).unwrap_or(0) as usize;
    let gap = num("gap").unwrap_or(8.0).max(0.0);
    let (story, area, cols, gutter) =
        frame_at(&s.doc()?.doc, spread, num("x"), num("y")).ok_or_else(|| bad(ID, "that spread has no text to place the block beside; nothing was added"))?;
    let col_w = ((area.width() - gutter * f64::from(cols - 1)) / f64::from(cols)).max(10.0);
    let snap = p.get("snap").and_then(Value::as_bool).unwrap_or(num("width").is_none());
    let at_x = num("x").unwrap_or(area.x0);
    let (x, w) = if snap {
        let col = (((at_x - area.x0) / (col_w + gutter)).floor().max(0.0) as u32).min(cols - 1);
        (area.x0 + f64::from(col) * (col_w + gutter), num("width").map_or(col_w, |w| w.min(col_w)).max(20.0))
    } else {
        (at_x, num("width").unwrap_or(col_w).max(20.0))
    };
    let y = num("y").unwrap_or(area.y0);
    let h = num("height").unwrap_or(if kind == "callout" { 90.0 } else { 100.0 }).max(20.0);
    let pages_before = s.doc()?.doc.pages().count();
    let made = run(s, "frame.create", json!({"spread": spread, "rect": [x, y, x + w, y + h], "content": "text"}))?;
    let id = made.get("id").and_then(Value::as_u64).ok_or_else(|| bad(ID, "the block was not made"))?;
    let block_story = s.doc()?.doc.item(designcraft_doc::ItemId(id)).and_then(|it| it.text_frame().map(|t| t.story.0)).ok_or_else(|| bad(ID, "the block has no text"))?;
    run(s, "object.textFrameOptions", json!({"ids": [id], "inset": 8.0, "autoSize": "heightOnly"}))?;
    run(s, "text.select", json!({"story": block_story, "anchor": 0, "focus": 0}))?;
    if kind == "callout" {
        run(s, "object.fill", json!({"ids": [id], "swatch": "[Black]", "tint": 0.08}))?;
        run(s, "object.stroke", json!({"ids": [id], "swatch": "[Black]", "weight": 1.0}))?;
        let text = p.get("text").and_then(Value::as_str).unwrap_or("Callout: type here.");
        run(s, "text.insert", json!({"text": text}))?;
    } else {
        let rows = p.get("rows").and_then(Value::as_u64).unwrap_or(4).clamp(1, 500);
        let cols = p.get("cols").and_then(Value::as_u64).unwrap_or(2).clamp(1, 20);
        run(s, "table.insert", json!({"rows": rows, "cols": cols, "width": w - 16.0}))?;
    }
    run(s, "object.textWrap", json!({"ids": [id], "mode": "boundingBox", "offset": gap}))?;
    run(s, "text.repaginate", json!({"story": story.0}))?;
    let pages_after = s.doc()?.doc.pages().count();
    Ok(json!({"item": id, "story": story.0, "blockStory": block_story, "width": w, "x": x, "y": y, "pagesBefore": pages_before, "pagesAfter": pages_after}))
}

fn anchor_artwork(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "publication.anchorArtwork";
    let id = designcraft_doc::ItemId(p.get("item").and_then(Value::as_u64).ok_or_else(|| bad(ID, "`item`: the picture to anchor"))?);
    let position = p.get("position").and_then(Value::as_str).unwrap_or("aboveLine").to_string();
    let (story, pos, pages_before) = {
        let d = &s.doc()?.doc;
        let loc = d.find(id).ok_or_else(|| bad(ID, format!("no item {}", id.0)))?;
        let item = d.item(id).filter(|it| it.graphic().is_some()).ok_or_else(|| bad(ID, "that item is not a picture"))?;
        let designcraft_doc::SpreadRef::Doc(spread) = loc.spread else { return Err(bad(ID, "only artwork on a page can be anchored")) };
        let b = item.bounds();
        let (x, y) = (b.x0, b.y0);
        let sp = d.spreads.get(spread).ok_or_else(|| bad(ID, "no such spread"))?;
        let frames: Vec<&designcraft_doc::Item> = sp.items.iter().map(|it| &**it).filter(|it| it.text_frame().is_some()).collect();
        let inside = |it: &&designcraft_doc::Item| {
            let r = d.text_xf(it).transform_rect_bbox(it.text_area());
            x >= r.x0 && x <= r.x1 && y >= r.y0 && y <= r.y1
        };
        let frame = frames.iter().find(|it| inside(it)).or_else(|| frames.first()).copied().ok_or_else(|| bad(ID, "the page has no text to anchor the picture to"))?;
        let tf = frame.text_frame().ok_or_else(|| bad(ID, "no text frame"))?;
        let area = d.text_xf(frame).transform_rect_bbox(frame.text_area());
        let (cols, gutter) = (tf.options.columns.max(1), tf.options.gutter);
        let col_w = ((area.width() - gutter * f64::from(cols - 1)) / f64::from(cols)).max(10.0);
        if b.width() > col_w + 0.5 {
            return Err(bad(ID, format!("the picture is {:.0} pt wide and a column {:.0} pt; it cannot be anchored in the text, so nothing was changed. Make it narrower or keep it free on the page.", b.width(), col_w)));
        }
        let cs = designcraft_compose::compose_story(d, tf.story, &designcraft_compose::ComposeOptions::default());
        let fi = cs.frames.iter().position(|f| f.frame == frame.id).ok_or_else(|| bad(ID, "the text frame has no composed text"))?;
        let inner = d.text_xf(frame).inverse() * designcraft_geom::Point::new(x, y);
        let at = designcraft_compose::hit(&cs, fi, inner).ok_or_else(|| bad(ID, "no text at that place"))?;
        let st = d.story(tf.story).ok_or_else(|| bad(ID, "no story"))?;
        let para = st.para_ranges().into_iter().find(|r| r.start <= at && at < r.end.max(r.start + 1)).map_or(at, |r| r.start);
        (tf.story, para, d.pages().count())
    };
    let r = run(s, "anchored.insert", json!({"ids": [id.0], "story": story.0, "pos": pos, "position": position}))?;
    run(s, "text.repaginate", json!({"story": story.0}))?;
    let pages_after = s.doc()?.doc.pages().count();
    let index = s.doc()?.doc.story(story).map(|st| st.objects.len().saturating_sub(1)).unwrap_or(0);
    Ok(json!({"story": story.0, "pos": r.get("pos"), "index": index, "pagesBefore": pages_before, "pagesAfter": pages_after}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_themes_are_valid() {
        for (id, json) in BUILT_IN {
            let t: Theme = serde_json::from_str(json).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert_eq!(validate(&t, None), Vec::<String>::new(), "{id}");
        }
    }

    #[test]
    fn a_broken_theme_says_what_is_wrong() {
        let mut t: Theme = serde_json::from_str(CLASSIC_BOOK).unwrap();
        t.style_map.insert("Quote".into(), "Nope".into());
        t.page.margins.inside = 400.0;
        t.background = Some("x.png".into());
        let problems = validate(&t, None);
        assert!(problems.iter().any(|p| p.contains("`Nope`")) && problems.iter().any(|p| p.contains("margins")) && problems.iter().any(|p| p.contains("background")), "{problems:?}");
    }

    #[test]
    fn names_make_safe_folder_ids() {
        assert_eq!(slug("My Theme: 2nd Ed."), "my-theme-2nd-ed");
        assert_eq!(slug("../etc"), "etc");
    }
}
