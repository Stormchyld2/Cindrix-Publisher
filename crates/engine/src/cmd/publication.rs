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
            "{files: [manuscript paths in chapter order: .md, .txt, .docx, .rtf], theme?: id (default classic-book), title?, width?, height? (override the theme's page size, points), columns?, tableSpan?, tableContinue?, toc?, runningLines?, chapterOpeners?, themeStyles? (switches, true unless noted; toc is false), themesDir?} → {title, theme, pages, chapters, warnings} builds a new editable publication in the active window. A missing file or unknown theme is an error before anything is built; no manuscript text is dropped.",
            always,
            assemble
        ),
        cmd!(
            "publication.placeArtwork",
            "Place Artwork in Book",
            ["File", "Publication"],
            None,
            "{path (an image file), spread?: index (0), x?, y? (spread coordinates of the drop point; default the top left of the text), width? (points; default and maximum: the column), span? (the full text width, across the columns), wrap? (true), gap? (points of space between artwork and text, 8)} → {item, story, width, pagesBefore, pagesAfter} places the picture at the point, sized and snapped to the text column it lands in so it never covers a table or runs off the page, turns text wrap on so the manuscript flows around it, and repaginates the story. The image file is linked, never changed.",
            has_doc,
            place_artwork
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
            Some(f) if f.join(bg).is_file() => {}
            Some(_) => out.push(format!("background `{bg}` is not in the theme folder")),
            None => out.push("a built-in theme cannot name a background file".into()),
        }
    }
    out
}

fn read_theme(folder: &Path) -> std::result::Result<Theme, String> {
    let text = std::fs::read_to_string(folder.join("theme.json")).map_err(|e| format!("theme.json: {e}"))?;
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
    let Ok(entries) = std::fs::read_dir(dir) else { return out };
    let mut folders: Vec<PathBuf> = entries.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.join("theme.json").is_file()).collect();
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
            let mut v = json!({"id": f.id, "name": f.theme.name, "description": f.theme.description, "source": if f.folder.is_some() { "folder" } else { "builtIn" }});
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
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if e.file_type()?.is_dir() {
            copy_dir(&src, &dst)?;
        } else {
            std::fs::copy(&src, &dst)?;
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
    if dest.exists() {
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
    if dest.exists() {
        return Err(bad(ID, format!("`{id}` already exists")));
    }
    match &found.folder {
        Some(f) => copy_dir(f, &dest).map_err(|e| bad(ID, format!("copying the theme: {e}")))?,
        None => std::fs::create_dir_all(&dest).map_err(|e| bad(ID, e.to_string()))?,
    }
    let mut theme = found.theme;
    theme.name = name.to_string();
    let text = serde_json::to_string_pretty(&theme).map_err(|e| bad(ID, e.to_string()))?;
    std::fs::write(dest.join("theme.json"), text).map_err(|e| bad(ID, format!("writing theme.json: {e}")))?;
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
    let missing: Vec<String> = files.iter().filter(|f| !f.is_file()).map(|f| f.display().to_string()).collect();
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
        let mut params = json!({"path": file.to_string_lossy(), "styleMap": style_map, "styleConflicts": "useExisting"});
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
        let now = s.doc()?.doc.story(designcraft_doc::StoryId(story)).map(|st| st.text.len()).unwrap_or(0);
        if now <= expected_len {
            return Err(bad(ID, format!("{} added no text to the publication; the build stopped rather than drop it", file.display())));
        }
        expected_len = now;
    }
    // A table whose columns can't hold their longest words in one column of text is set across the columns, the
    // way a designer would, instead of shrinking the type or breaking words (tables that fit stay in their column).
    let mut spanned = 0usize;
    if on("tableSpan") && theme.page.columns > 1 {
        let tw = theme.page.width - theme.page.margins.inside - theme.page.margins.outside;
        let col_w = (tw - theme.page.gutter * f64::from(theme.page.columns - 1)) / f64::from(theme.page.columns);
        let narrow: Vec<u64> = s.doc()?.doc.story(designcraft_doc::StoryId(story)).map(|st| st.tables.iter().filter(|(_, t)| !t.columns_fit_words(col_w)).map(|(id, _)| *id).collect()).unwrap_or_default();
        for id in narrow {
            run(s, "table.options", json!({"story": story, "table": id, "placement": {"kind": "spanColumns"}}))?;
            spanned += 1;
        }
    }
    // Header rows repeat when a table runs onto another page (the switch can turn that off).
    let all_tables: Vec<u64> = s.doc()?.doc.story(designcraft_doc::StoryId(story)).map(|st| st.tables.keys().copied().collect()).unwrap_or_default();
    for id in all_tables {
        run(s, "table.options", json!({"story": story, "table": id, "repeatHeader": on("tableContinue")}))?;
    }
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
    let pages = s.doc()?.doc.spreads.iter().map(|sp| sp.pages.len()).sum::<usize>();
    Ok(json!({"title": title, "theme": want, "pages": pages, "chapters": files.len(), "story": story, "tablesSpanned": spanned, "warnings": warnings}))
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
    if !std::path::Path::new(path).is_file() {
        return Err(bad(ID, format!("{path} is not a file; nothing was placed")));
    }
    let num = |k: &str| p.get(k).and_then(Value::as_f64).filter(|v| v.is_finite());
    let spread = p.get("spread").and_then(Value::as_u64).unwrap_or(0) as usize;
    let wrap = p.get("wrap").and_then(Value::as_bool).unwrap_or(true);
    let gap = num("gap").unwrap_or(8.0).max(0.0);
    let (story, area, cols, gutter) =
        frame_at(&s.doc()?.doc, spread, num("x"), num("y")).ok_or_else(|| bad(ID, "that spread has no text frame to place the artwork beside; nothing was placed"))?;
    let col_w = ((area.width() - gutter * f64::from(cols - 1)) / f64::from(cols)).max(10.0);
    let span = p.get("span").and_then(Value::as_bool).unwrap_or(false);
    let (x, width) = if span {
        (area.x0, area.width())
    } else {
        let at = num("x").unwrap_or(area.x0);
        let col = (((at - area.x0) / (col_w + gutter)).floor().max(0.0) as u32).min(cols - 1);
        (area.x0 + f64::from(col) * (col_w + gutter), num("width").map_or(col_w, |w| w.min(col_w)).max(10.0))
    };
    let y = num("y").unwrap_or(area.y0).clamp(area.y0, area.y1);
    let pages_before = s.doc()?.doc.pages().count();
    let placed = run(s, "file.place", json!({"path": path, "spread": spread, "x": x, "y": y, "width": width, "link": true}))?;
    let item = placed.get("id").and_then(Value::as_u64).ok_or_else(|| bad(ID, "the picture was not placed"))?;
    if wrap {
        run(s, "object.textWrap", json!({"ids": [item], "mode": "boundingBox", "offset": gap}))?;
    }
    run(s, "text.repaginate", json!({"story": story.0}))?;
    let pages_after = s.doc()?.doc.pages().count();
    Ok(json!({"item": item, "story": story.0, "width": width, "x": x, "y": y, "pagesBefore": pages_before, "pagesAfter": pages_after}))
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
