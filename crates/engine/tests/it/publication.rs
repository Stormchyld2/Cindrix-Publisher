//! Assemble Book: ordered manuscripts and a theme become one editable publication, with nothing lost, nothing silently
//! skipped, and themes that are folders anyone can add, copy and change.
use designcraft_doc::StoryId;
use designcraft_engine::Session;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("designcraft-pub-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn chapter(dir: &Path, name: &str, title: &str, marker: &str, paras: usize) -> String {
    let body = (0..paras).map(|i| format!("{marker} paragraph {i} runs long enough to wrap onto several lines of a narrow column of type.")).collect::<Vec<_>>().join("\n\n");
    let path = dir.join(name);
    std::fs::write(&path, format!("# {title}\n\n{body}\n")).unwrap();
    path.to_string_lossy().into_owned()
}

fn text(s: &Session, story: u64) -> String {
    s.doc().unwrap().doc.story(StoryId(story)).unwrap().text.clone()
}

#[test]
fn chapters_arrive_in_order_in_one_story_with_the_themes_styles_and_page_setup() {
    let dir = scratch("order");
    let files = [chapter(&dir, "b.md", "Beta Chapter", "BETA", 40), chapter(&dir, "a.md", "Alpha Chapter", "ALPHA", 40), chapter(&dir, "c.md", "Gamma Chapter", "GAMMA", 40)];
    let mut s = Session::new();
    let r = s.execute("publication.assemble", &json!({"files": files, "theme": "field-manual", "title": "Test Book", "themesDir": dir.join("none").to_string_lossy()})).unwrap();
    let t = text(&s, r["story"].as_u64().unwrap());
    // The order given is the order kept, whatever the file names say.
    let at = |m: &str| t.find(m).unwrap_or_else(|| panic!("{m} missing"));
    assert!(at("Beta Chapter") < at("Alpha Chapter") && at("Alpha Chapter") < at("Gamma Chapter"));
    // No manuscript text is dropped.
    for (m, n) in [("BETA", 40), ("ALPHA", 40), ("GAMMA", 40)] {
        assert_eq!(t.matches(&format!("{m} paragraph")).count(), n, "{m}");
    }
    // The book is a real publication: several pages, two columns, the theme's styles defined.
    assert!(r["pages"].as_u64().unwrap() > 3);
    let st = s.doc().unwrap();
    assert_eq!(st.doc.styles.paragraph.iter().filter(|p| p.name == "Chapter Title" || p.name == "Section Head").count(), 2);
    assert_eq!(st.doc.pages().next().map(|(_, _, p)| p.columns.count), Some(2));
    // Chapters start on a new page: no page holds the first words of two chapters.
    let first_words = |m: &str| t.find(m).unwrap();
    assert_ne!(first_words("Alpha Chapter"), first_words("Gamma Chapter"));
}

#[test]
fn a_missing_file_or_theme_is_an_error_before_anything_is_built() {
    let dir = scratch("missing");
    let ok = chapter(&dir, "a.md", "A", "AAA", 3);
    let mut s = Session::new();
    let err = s.execute("publication.assemble", &json!({"files": [ok.clone(), dir.join("gone.md").to_string_lossy()]})).unwrap_err().to_string();
    assert!(err.contains("gone.md") && err.contains("nothing was built"), "{err}");
    assert!(s.doc().is_err(), "a refused assembly must not leave a half-built document");
    let err = s.execute("publication.assemble", &json!({"files": [ok], "theme": "no-such-theme"})).unwrap_err().to_string();
    assert!(err.contains("no-such-theme"), "{err}");
}

#[test]
fn a_theme_folder_is_added_duplicated_and_used_without_recompiling() {
    let dir = scratch("themes");
    let themes = dir.join("themes");
    // Duplicate a built-in theme, customise the copy's manifest, and the copy is what assembles.
    let mut s = Session::new();
    let dup = s.execute("publication.theme.duplicate", &json!({"theme": "classic-book", "name": "My Novel", "themesDir": themes.to_string_lossy()})).unwrap();
    assert_eq!(dup["id"], "my-novel");
    let manifest = themes.join("my-novel/theme.json");
    let mut t: Value = serde_json::from_str(&std::fs::read_to_string(&manifest).unwrap()).unwrap();
    t["page"]["width"] = json!(300);
    t["page"]["height"] = json!(400);
    std::fs::write(&manifest, serde_json::to_string(&t).unwrap()).unwrap();
    let listed = s.execute("publication.themes", &json!({"themesDir": themes.to_string_lossy()})).unwrap();
    assert!(listed["themes"].as_array().unwrap().iter().any(|x| x["id"] == "my-novel" && x["source"] == "folder"));
    let file = chapter(&dir, "m.md", "One", "TXT", 5);
    s.execute("publication.assemble", &json!({"files": [file], "theme": "my-novel", "themesDir": themes.to_string_lossy()})).unwrap();
    let st = s.doc().unwrap();
    let (_, _, page) = st.doc.pages().next().unwrap();
    assert!((page.width - 300.0).abs() < 0.01 && (page.height - 400.0).abs() < 0.01, "{}x{}", page.width, page.height);
    // Importing a theme from another folder; an invalid one is refused and nothing is copied.
    let src = dir.join("src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(src.join("theme.json"), r#"{"format":"cindrix-theme/1","name":"Broken","styleMap":{"Normal":"Missing"}}"#).unwrap();
    let err = s.execute("publication.theme.import", &json!({"path": src.to_string_lossy(), "themesDir": themes.to_string_lossy()})).unwrap_err().to_string();
    assert!(err.contains("Missing"), "{err}");
    assert!(!themes.join("broken").exists());
}

#[test]
fn a_table_too_wide_for_a_column_is_set_across_the_columns() {
    let dir = scratch("table");
    let path = dir.join("t.md");
    let cells = |c: &str| (0..4).map(|i| format!("{c}{i}longword")).collect::<Vec<_>>().join(" | ");
    std::fs::write(&path, format!("# Tables\n\nIntro text.\n\n| {} |\n|{}|\n| {} |\n", cells("H"), ["---"; 4].join("|"), cells("R"))).unwrap();
    let mut s = Session::new();
    let r = s.execute("publication.assemble", &json!({"files": [path.to_string_lossy()], "theme": "field-manual"})).unwrap();
    assert_eq!(r["tablesSpanned"], 1);
    let pf = s.execute("preflight.run", &json!({})).unwrap();
    assert!(pf["issues"].as_array().unwrap().iter().all(|i| i["kind"] != "tableTooNarrow"), "{pf}");
}

#[test]
fn the_assembled_publication_saves_reopens_and_exports() {
    let dir = scratch("save");
    let file = chapter(&dir, "a.md", "Saved", "SAVED", 30);
    let mut s = Session::new();
    s.execute("publication.assemble", &json!({"files": [file]})).unwrap();
    let out = dir.join("book.designcraft");
    s.execute("file.saveAs", &json!({"path": out.to_string_lossy()})).unwrap();
    let mut s2 = Session::new();
    s2.execute("file.open", &json!({"path": out.to_string_lossy()})).unwrap();
    let story = s2.doc().unwrap().doc.stories.keys().next().copied().unwrap();
    assert_eq!(text(&s2, story.0).matches("SAVED paragraph").count(), 30);
    let pdf = dir.join("book.pdf");
    s2.execute("file.exportPdf", &json!({"path": pdf.to_string_lossy()})).unwrap();
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF-"));
}

#[test]
fn every_chapter_heading_stays_its_own_styled_paragraph_and_reaches_the_contents() {
    let dir = scratch("glue");
    let files = [
        chapter(&dir, "a.md", "Alpha Chapter", "ALPHA", 6),
        chapter(&dir, "b.md", "Beta Chapter", "BETA", 6),
        chapter(&dir, "c.md", "Gamma Chapter", "GAMMA", 6),
    ];
    let mut s = Session::new();
    let r = s.execute("publication.assemble", &json!({"files": files, "theme": "field-manual", "toc": true, "themesDir": dir.join("none").to_string_lossy()})).unwrap();
    let story = s.doc().unwrap().doc.story(StoryId(r["story"].as_u64().unwrap())).unwrap();
    // A chapter heading is a paragraph of its own, in the chapter style, not the tail of the chapter before it.
    for title in ["Alpha Chapter", "Beta Chapter", "Gamma Chapter"] {
        let at = story.text.find(title).unwrap();
        assert!(at == 0 || story.text[..at].ends_with('\n'), "{title} was glued onto the paragraph before it");
        let para = story.para_ranges().into_iter().position(|rg| rg.contains(&at)).unwrap();
        assert_eq!(story.paras[para].style, "Chapter Title", "{title}");
    }
    // And all three are in the table of contents.
    let toc = s.doc().unwrap().doc.stories.values().filter(|st| st.text.starts_with("Contents")).map(|st| st.text.clone()).collect::<String>();
    for title in ["Alpha Chapter", "Beta Chapter", "Gamma Chapter"] {
        assert!(toc.contains(title), "{title} missing from the contents: {toc}");
    }
}

#[test]
fn preflight_flags_a_contents_that_no_longer_matches_the_headings() {
    let dir = scratch("stale");
    let files = [chapter(&dir, "a.md", "Alpha Chapter", "ALPHA", 6), chapter(&dir, "b.md", "Beta Chapter", "BETA", 6)];
    let mut s = Session::new();
    let r = s.execute("publication.assemble", &json!({"files": files, "theme": "field-manual", "toc": true, "themesDir": dir.join("none").to_string_lossy()})).unwrap();
    let stale = |s: &mut Session| s.execute("preflight.run", &json!({})).unwrap()["issues"].as_array().unwrap().iter().any(|i| i["kind"] == "staleToc");
    assert!(!stale(&mut s), "a freshly generated contents is current");
    let story = r["story"].as_u64().unwrap();
    let at = text(&s, story).find("Beta Chapter").unwrap();
    s.execute("story.replaceRange", &json!({"story": story, "start": at, "end": at + 4, "text": "Gamma"})).unwrap();
    assert!(stale(&mut s), "a renamed heading makes the contents stale");
    s.execute("toc.update", &json!({})).unwrap();
    assert!(!stale(&mut s), "updating the contents clears it");
}

#[test]
fn artwork_that_wraps_text_but_covers_a_table_is_a_preflight_error() {
    let dir = scratch("cover");
    let md = format!("# Rules\n\n{}\n\n| Roll | Result |\n|---|---|\n| 1-2 | Setback |\n| 3-4 | Mixed |\n\n{}\n", "Body text that fills the column. ".repeat(10), "More body text. ".repeat(40));
    let path = dir.join("t.md");
    std::fs::write(&path, md).unwrap();
    let png = dir.join("p.png");
    let mut img = image::RgbImage::new(40, 40);
    img.pixels_mut().for_each(|p| *p = image::Rgb([200, 120, 40]));
    img.save(&png).unwrap();
    let mut s = Session::new();
    let r = s.execute("publication.assemble", &json!({"files": [path.to_string_lossy()], "theme": "classic-book", "themesDir": dir.join("none").to_string_lossy()})).unwrap();
    let covered = |s: &mut Session| s.execute("preflight.run", &json!({})).unwrap()["issues"].as_array().unwrap().iter().any(|i| i["kind"] == "tableOverlapsArtwork");
    assert!(!covered(&mut s));
    // Where the table is set, on the spread.
    let story = StoryId(r["story"].as_u64().unwrap());
    let doc = &s.doc().unwrap().doc;
    let cs = designcraft_compose::compose_story(doc, story, &designcraft_compose::ComposeOptions::default());
    let (spread, rect) = doc
        .spreads
        .iter()
        .enumerate()
        .find_map(|(i, sp)| {
            sp.items.iter().find_map(|it| {
                let ft = cs.frame(it.id)?;
                let frag = ft.tables.first()?;
                Some((i, doc.text_xf(it).transform_rect_bbox(frag.rect)))
            })
        })
        .expect("the assembled book has a table");
    // Artwork that sits there and does not wrap is a design choice; once it wraps text it covers the table by accident.
    s.execute("file.place", &json!({"path": png.to_string_lossy(), "spread": spread, "x": rect.x0, "y": rect.y0, "width": rect.width().max(30.0), "link": false})).unwrap();
    s.execute("object.textWrap", &json!({"mode": "none"})).unwrap();
    assert!(!covered(&mut s), "artwork that doesn't wrap text may sit over a table on purpose");
    s.execute("object.textWrap", &json!({"mode": "boundingBox", "offset": 0})).unwrap();
    assert!(covered(&mut s), "wrapping artwork over a table must be reported");
}

#[test]
fn placed_artwork_is_sized_to_the_column_wraps_text_and_loses_no_text() {
    let dir = scratch("art");
    let files = [chapter(&dir, "a.md", "Alpha Chapter", "ALPHA", 30)];
    let png = dir.join("p.png");
    let mut img = image::RgbImage::new(300, 200);
    img.pixels_mut().for_each(|p| *p = image::Rgb([200, 120, 40]));
    img.save(&png).unwrap();
    let mut s = Session::new();
    let r = s.execute("publication.assemble", &json!({"files": files, "theme": "field-manual", "themesDir": dir.join("none").to_string_lossy()})).unwrap();
    let story = r["story"].as_u64().unwrap();
    let before = text(&s, story).matches("ALPHA paragraph").count();
    // Dropped wider than a column, at the left of the second page's text.
    let placed = s.execute("publication.placeArtwork", &json!({"path": png.to_string_lossy(), "spread": 1, "x": 100.0, "y": 150.0, "width": 900.0})).unwrap();
    let col = placed["width"].as_f64().unwrap();
    assert!(col < 300.0, "the picture is sized to a column, not the width asked: {col}");
    let st = s.doc().unwrap();
    let item = st.doc.item(designcraft_doc::ItemId(placed["item"].as_u64().unwrap())).unwrap();
    assert!(item.wrap.mode != designcraft_doc::WrapMode::None, "text wrap is on");
    assert_eq!(text(&s, story).matches("ALPHA paragraph").count(), before, "no manuscript text is lost");
    let pf = s.execute("preflight.run", &json!({})).unwrap();
    assert_eq!(pf["errors"], 0, "{pf}");
    assert!(s.execute("publication.placeArtwork", &json!({"path": dir.join("gone.png").to_string_lossy()})).is_err());
}
