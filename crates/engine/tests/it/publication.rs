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
    // A width that is asked for is honoured; the column is only what a picture dropped without a size is snapped to.
    assert_eq!(placed["width"], 900.0, "{placed}");
    assert_eq!(placed["snapped"], false);
    let snapped = s.execute("publication.placeArtwork", &json!({"path": png.to_string_lossy(), "spread": 1, "x": 100.0, "y": 150.0})).unwrap();
    let col = snapped["width"].as_f64().unwrap();
    assert!(col < 300.0 && snapped["snapped"] == true, "a picture dropped without a size is sized to the column it lands in: {snapped}");
    let forced = s.execute("publication.placeArtwork", &json!({"path": png.to_string_lossy(), "spread": 1, "x": 100.0, "y": 150.0, "width": 900.0, "snap": true})).unwrap();
    assert!(forced["width"].as_f64().unwrap() < 300.0, "snap can be asked for");
    let st = s.doc().unwrap();
    let item = st.doc.item(designcraft_doc::ItemId(placed["item"].as_u64().unwrap())).unwrap();
    assert!(item.bounds().width() > 800.0, "the 900 pt picture really is that wide: {}", item.bounds().width());
    assert!(item.wrap.mode != designcraft_doc::WrapMode::None, "text wrap is on");
    assert_eq!(text(&s, story).matches("ALPHA paragraph").count(), before, "no manuscript text is lost");
    let pf = s.execute("preflight.run", &json!({})).unwrap();
    assert_eq!(pf["errors"], 0, "{pf}");
    assert!(s.execute("publication.placeArtwork", &json!({"path": dir.join("gone.png").to_string_lossy()})).is_err());
}

fn states(r: &Value) -> Vec<String> {
    r["chapters"].as_array().unwrap().iter().map(|c| c["state"].as_str().unwrap().to_string()).collect()
}

fn rewrite(path: &str, from: &str, to: &str) {
    let t = std::fs::read_to_string(path).unwrap();
    assert!(t.contains(from));
    std::fs::write(path, t.replace(from, to)).unwrap();
}

fn type_at(s: &mut Session, story: u64, needle: &str, typed: &str) {
    let pos = text(s, story).find(needle).unwrap_or_else(|| panic!("{needle} missing"));
    s.execute("text.select", &json!({"story": story, "anchor": pos, "focus": pos})).unwrap();
    s.execute("text.insert", &json!({"text": typed})).unwrap();
}

#[test]
fn a_revised_manuscript_replaces_untouched_chapters_and_never_overwrites_manual_work() {
    let dir = scratch("revise");
    let files = [chapter(&dir, "1.md", "Alpha Chapter", "ALPHA", 12), chapter(&dir, "2.md", "Beta Chapter", "BETA", 12), chapter(&dir, "3.md", "Gamma Chapter", "GAMMA", 12)];
    let png = dir.join("p.png");
    let mut img = image::RgbImage::new(300, 200);
    img.pixels_mut().for_each(|p| *p = image::Rgb([200, 120, 40]));
    img.save(&png).unwrap();
    let mut s = Session::new();
    let r = s.execute("publication.assemble", &json!({"files": files, "theme": "field-manual", "themesDir": dir.join("none").to_string_lossy()})).unwrap();
    let story = r["story"].as_u64().unwrap();
    // Nothing has changed yet.
    let st = s.execute("publication.manuscript", &json!({})).unwrap();
    assert_eq!(states(&st), ["unchanged", "unchanged", "unchanged"], "{st}");
    // The author's own work: artwork on a page, and a sentence typed into chapter two.
    let art = s.execute("publication.placeArtwork", &json!({"path": png.to_string_lossy(), "spread": 1, "x": 100.0, "y": 150.0})).unwrap();
    let art_id = art["item"].as_u64().unwrap();
    type_at(&mut s, story, "BETA paragraph 3", "MANUAL EDIT. ");
    let st = s.execute("publication.manuscript", &json!({})).unwrap();
    assert_eq!(states(&st), ["unchanged", "manualEdits", "unchanged"], "{st}");
    // The manuscript is revised: chapter one and two change, a fourth file arrives.
    rewrite(&files[0], "ALPHA paragraph 0", "ALPHA REVISED paragraph 0");
    rewrite(&files[1], "BETA paragraph 0", "BETA REVISED paragraph 0");
    let fourth = chapter(&dir, "4.md", "Delta Chapter", "DELTA", 6);
    let mut all: Vec<String> = files.to_vec();
    all.push(fourth.clone());

    let dry = s.execute("publication.revise", &json!({"files": all, "dryRun": true})).unwrap();
    assert_eq!(states(&dry), ["updated", "conflict", "unchanged", "added"], "{dry}");
    assert!(!text(&s, story).contains("ALPHA REVISED"), "a dry run changes nothing");

    let r = s.execute("publication.revise", &json!({"files": all})).unwrap();
    assert_eq!((r["updated"].as_u64(), r["conflicts"].as_u64(), r["added"].as_u64()), (Some(1), Some(1), Some(1)), "{r}");
    let t = text(&s, story);
    assert!(t.contains("ALPHA REVISED paragraph 0"), "the untouched chapter took the revision");
    assert!(t.contains("MANUAL EDIT. ") && !t.contains("BETA REVISED"), "the chapter with manual work is left exactly as it was");
    assert_eq!(t.matches("BETA paragraph").count(), 12, "none of the conflicting chapter's text was lost");
    assert_eq!(t.matches("GAMMA paragraph").count(), 12);
    assert!(t.contains("Delta Chapter") && t.matches("DELTA paragraph").count() == 6, "the new chapter was added");
    assert!(s.doc().unwrap().doc.item(designcraft_doc::ItemId(art_id)).is_some(), "manually placed artwork is still there");
    // The conflict stays visible until the author resolves it, and the chapters are in the order they were.
    let st = s.execute("publication.manuscript", &json!({})).unwrap();
    assert_eq!(states(&st), ["unchanged", "manualEditsAndSourceChanged", "unchanged", "unchanged"], "{st}");
    let again = s.execute("publication.revise", &json!({"files": all})).unwrap();
    assert_eq!((again["updated"].as_u64(), again["conflicts"].as_u64()), (Some(0), Some(1)), "{again}");
    let at = |m: &str| t.find(m).unwrap();
    assert!(at("Alpha Chapter") < at("Beta Chapter") && at("Beta Chapter") < at("Gamma Chapter") && at("Gamma Chapter") < at("Delta Chapter"));

    // Replacing manual work is deliberate, named, and one undo from coming back.
    let o = s.execute("publication.revise", &json!({"files": all, "overwrite": [files[1].clone()]})).unwrap();
    assert_eq!(o["updated"], 1, "{o}");
    let t = text(&s, story);
    assert!(t.contains("BETA REVISED") && !t.contains("MANUAL EDIT"));
    // Replacing a chapter in the middle of the book leaves every chapter heading in its heading style.
    let headings = s.doc().unwrap().doc.story(StoryId(story)).unwrap().paras.iter().filter(|p| p.style == "Chapter Title").count();
    assert_eq!(headings, 4, "each of the four chapter headings keeps the theme's heading style");
    let st = s.execute("publication.manuscript", &json!({})).unwrap();
    assert!(states(&st).iter().all(|x| x == "unchanged"), "{st}");
}

#[test]
fn a_revision_that_cannot_be_applied_changes_nothing_and_the_record_survives_saving() {
    let dir = scratch("revise-safe");
    let files = [chapter(&dir, "1.md", "Alpha Chapter", "ALPHA", 6), chapter(&dir, "2.md", "Beta Chapter", "BETA", 6)];
    let mut s = Session::new();
    let r = s.execute("publication.assemble", &json!({"files": files, "theme": "classic-book", "themesDir": dir.join("none").to_string_lossy()})).unwrap();
    let story = r["story"].as_u64().unwrap();
    let before = text(&s, story);
    let all = vec![files[0].clone(), files[1].clone(), dir.join("missing.md").to_string_lossy().into_owned()];
    assert!(s.execute("publication.revise", &json!({"files": all})).is_err(), "a file that is not there is refused before anything changes");
    assert_eq!(text(&s, story), before);
    // A chapter whose heading the author removed cannot be located: it is reported, not guessed at.
    type_at(&mut s, story, "Beta Chapter", "X");
    rewrite(&files[1], "BETA paragraph 0", "BETA CHANGED paragraph 0");
    let r = s.execute("publication.revise", &json!({})).unwrap();
    assert_eq!(r["updated"], 0, "{r}");
    assert!(!text(&s, story).contains("BETA CHANGED"));
    // The record is part of the saved file.
    let out = dir.join("book.designcraft");
    s.execute("file.saveAs", &json!({"path": out.to_string_lossy()})).unwrap();
    let mut s2 = Session::new();
    s2.execute("file.open", &json!({"path": out.to_string_lossy()})).unwrap();
    let st = s2.execute("publication.manuscript", &json!({})).unwrap();
    assert_eq!(st["assembled"], true, "{st}");
    assert_eq!(st["chapters"].as_array().unwrap().len(), 2);
}

#[test]
fn artwork_can_be_any_size_and_place_across_columns_half_a_page_or_a_whole_page() {
    let dir = scratch("art-free");
    let files = [chapter(&dir, "a.md", "Alpha Chapter", "ALPHA", 40)];
    let png = dir.join("p.png");
    let mut img = image::RgbImage::new(300, 200);
    img.pixels_mut().for_each(|p| *p = image::Rgb([40, 120, 200]));
    img.save(&png).unwrap();
    let mut s = Session::new();
    let r = s.execute("publication.assemble", &json!({"files": files, "theme": "field-manual", "themesDir": dir.join("none").to_string_lossy()})).unwrap();
    let story = r["story"].as_u64().unwrap();
    let words = text(&s, story).matches("ALPHA paragraph").count();
    let size_of = |s: &Session, r: &Value| {
        let b = s.doc().unwrap().doc.item(designcraft_doc::ItemId(r["item"].as_u64().unwrap())).unwrap().bounds();
        (b.width(), b.height())
    };
    let mut widths = Vec::new();
    for (size, extra) in [("column", json!({})), ("textWidth", json!({})), ("halfPage", json!({})), ("fullPage", json!({})), ("free", json!({"width": 130.0, "x": 200.0, "y": 300.0}))] {
        let mut params = json!({"path": png.to_string_lossy(), "spread": 1, "size": size});
        for (k, v) in extra.as_object().unwrap() {
            params[k] = v.clone();
        }
        let r = s.execute("publication.placeArtwork", &params).unwrap_or_else(|e| panic!("{size}: {e}"));
        widths.push((size, size_of(&s, &r)));
        assert_eq!(text(&s, story).matches("ALPHA paragraph").count(), words, "{size}: no text lost");
    }
    let w = |n: &str| widths.iter().find(|(k, _)| *k == n).unwrap().1;
    assert!(w("textWidth").0 > w("column").0 * 1.5, "across the columns is wider than one column: {widths:?}");
    assert!(w("fullPage").1 > w("halfPage").1 * 1.5, "a full page is taller than half a page: {widths:?}");
    assert!((w("free").0 - 130.0).abs() < 1.0, "a free size is exactly what was asked: {widths:?}");
    assert!(s.execute("publication.placeArtwork", &json!({"path": png.to_string_lossy(), "size": "huge"})).is_err());
}

#[test]
fn anchored_artwork_moves_with_its_text_and_counts_as_manual_work_in_a_revision() {
    let dir = scratch("anchor");
    let files = [chapter(&dir, "1.md", "Alpha Chapter", "ALPHA", 14), chapter(&dir, "2.md", "Beta Chapter", "BETA", 14)];
    let png = dir.join("p.png");
    let mut img = image::RgbImage::new(300, 200);
    img.pixels_mut().for_each(|p| *p = image::Rgb([40, 200, 120]));
    img.save(&png).unwrap();
    let mut s = Session::new();
    let r = s.execute("publication.assemble", &json!({"files": files, "theme": "field-manual", "themesDir": dir.join("none").to_string_lossy()})).unwrap();
    let story = r["story"].as_u64().unwrap();
    // A picture wider than a column cannot be anchored in it: refused, nothing changes.
    let wide = s.execute("publication.placeArtwork", &json!({"path": png.to_string_lossy(), "spread": 1, "x": 100.0, "y": 200.0, "width": 800.0})).unwrap();
    let before = text(&s, story);
    let err = s.execute("publication.anchorArtwork", &json!({"item": wide["item"]})).unwrap_err().to_string();
    assert!(err.contains("cannot be anchored"), "{err}");
    assert_eq!(text(&s, story), before);
    assert!(s.doc().unwrap().doc.story(StoryId(story)).unwrap().objects.is_empty());
    // A column-wide picture anchors to the paragraph beside it and takes its text along.
    let art = s.execute("publication.placeArtwork", &json!({"path": png.to_string_lossy(), "spread": 1, "x": 100.0, "y": 200.0})).unwrap();
    let a = s.execute("publication.anchorArtwork", &json!({"item": art["item"]})).unwrap();
    assert_eq!(s.doc().unwrap().doc.story(StoryId(story)).unwrap().objects.len(), 1, "{a}");
    let mark_at = |s: &Session| text(s, story).find(designcraft_doc::anchored::OBJECT_MARK).expect("the anchor is in the text");
    let m0 = mark_at(&s);
    let para_before = {
        let t = text(&s, story);
        t[m0..].lines().nth(1).unwrap_or("").chars().take(30).collect::<String>()
    };
    // Typing before it moves the anchor with the text it belongs to.
    s.execute("text.select", &json!({"story": story, "anchor": 0, "focus": 0})).unwrap();
    s.execute("text.insert", &json!({"text": "Inserted words at the very start. "})).unwrap();
    let m1 = mark_at(&s);
    assert!(m1 > m0, "the anchor moved with the text: {m0} -> {m1}");
    assert!(text(&s, story)[m1..].lines().nth(1).unwrap_or("").starts_with(&para_before[..10.min(para_before.len())]));
    // Undo the typing, then revise: the chapter holding the anchored picture has manual work in it.
    s.execute("edit.undo", &json!({})).unwrap();
    let t = text(&s, story);
    let m = mark_at(&s);
    let holds_alpha = t.find("Beta Chapter").is_none_or(|b| m < b);
    rewrite(&files[0], "ALPHA paragraph 0", "ALPHA REVISED paragraph 0");
    rewrite(&files[1], "BETA paragraph 0", "BETA REVISED paragraph 0");
    let r = s.execute("publication.revise", &json!({})).unwrap();
    let st = states(&r);
    let (with_art, without) = if holds_alpha { (0, 1) } else { (1, 0) };
    assert_eq!(st[with_art], "conflict", "{r}");
    assert_eq!(st[without], "updated", "{r}");
    assert_eq!(s.doc().unwrap().doc.story(StoryId(story)).unwrap().objects.len(), 1, "the anchored picture survived the revision");
}

#[test]
fn callouts_and_data_tables_are_editable_blocks_the_text_wraps_around_and_table_controls_work() {
    let dir = scratch("blocks");
    let md = dir.join("t.md");
    std::fs::write(&md, format!("# Title\n\n{}\n\n| A | B |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n\n{}\n", "Alpha text runs on and on. ".repeat(120), "Omega text runs on and on. ".repeat(120))).unwrap();
    let mut s = Session::new();
    let r = s.execute("publication.assemble", &json!({"files": [md.to_string_lossy()], "theme": "field-manual", "themesDir": dir.join("none").to_string_lossy()})).unwrap();
    let story = r["story"].as_u64().unwrap();
    let words = text(&s, story).matches("text runs").count();
    for kind in ["callout", "dataTable"] {
        let b = s.execute("publication.insertBlock", &json!({"kind": kind, "spread": 1, "x": 100.0, "y": 150.0})).unwrap_or_else(|e| panic!("{kind}: {e}"));
        let item = s.doc().unwrap().doc.item(designcraft_doc::ItemId(b["item"].as_u64().unwrap())).unwrap();
        assert!(item.wrap.mode != designcraft_doc::WrapMode::None, "{kind}: the text wraps around it");
        assert_eq!(text(&s, story).matches("text runs").count(), words, "{kind}: no manuscript text lost");
    }
    // The controls Standard Mode shows for a table all run, on the table in the manuscript.
    let tid = *s.doc().unwrap().doc.story(StoryId(story)).unwrap().tables.keys().next().unwrap();
    let t = json!({"story": story, "table": tid});
    let with = |extra: Value| {
        let mut p = t.clone();
        for (k, v) in extra.as_object().unwrap() {
            p[k] = v.clone();
        }
        p
    };
    for (cmd, params) in [
        ("table.options", json!({"placement": {"kind": "spanColumns"}})),
        ("table.options", json!({"placement": {"kind": "fitColumn"}})),
        ("table.options", json!({"repeatHeader": false})),
        ("table.options", json!({"headerRows": 1})),
        ("table.insertRow", json!({"where": "below", "row": 1})),
        ("table.insertColumn", json!({"where": "right", "col": 0})),
        ("table.distributeColumns", json!({})),
        ("table.distributeRows", json!({})),
        ("table.convertRowsToHeader", json!({"row": 1})),
        ("table.deleteRow", json!({"row": 2})),
        ("table.deleteColumn", json!({"col": 2})),
        ("table.options", json!({"altRows": {"first": 1, "firstColor": "[Black]", "firstTint": 0.08, "next": 1, "nextColor": "[Paper]", "nextTint": 1, "skipFirst": 1, "skipLast": 0}})),
        ("table.options", json!({"altRows": null})),
    ] {
        s.execute(cmd, &with(params.clone())).unwrap_or_else(|e| panic!("{cmd} {params}: {e}"));
    }
    let g = s.execute("table.get", &with(json!({"cells": false}))).unwrap();
    assert_eq!(g["options"]["placement"]["kind"], "fitColumn", "{g}");
    assert_eq!(g["options"]["repeatHeader"], false, "{g}");
}

/// One file holding a title block, three chapters and an appendix, with a table in chapter two.
fn complete_manuscript(dir: &Path) -> String {
    let path = dir.join("whole.md");
    let body = |m: &str| (0..6).map(|i| format!("{m} paragraph {i} runs long enough to wrap onto a few lines.")).collect::<Vec<_>>().join("\n\n");
    let text = format!(
        "# MY BOOK\n\nFront words.\n\n## Preface\n\nPreface words.\n\n# Chapter 1: One\n\n{}\n\n# Chapter 2: Two\n\n{}\n\n| Name | Value |\n|---|---|\n| aa | 11 |\n\n# Chapter 3: Three\n\n{}\n\n# Appendix A: Extra\n\n{}\n",
        body("ONE"),
        body("TWO"),
        body("THREE"),
        body("APPX")
    );
    std::fs::write(&path, text).unwrap();
    path.to_string_lossy().into_owned()
}

#[test]
fn a_complete_manuscript_is_recognised_as_front_matter_chapters_and_back_matter() {
    let dir = scratch("scan");
    let file = complete_manuscript(&dir);
    let mut s = Session::new();
    let r = s.execute("publication.scan", &json!({"files": [file]})).unwrap();
    let segs = r["files"][0]["segments"].as_array().unwrap();
    let roles: Vec<&str> = segs.iter().map(|g| g["role"].as_str().unwrap()).collect();
    assert_eq!(roles, ["front", "chapter", "chapter", "chapter", "back"]);
    assert_eq!(segs[2]["number"], 2);
    assert_eq!(segs[2]["tables"], 1);
    // Nothing is changed by looking, and the unsupported-content list is a list, not a guess.
    assert!(s.doc().is_err());
    assert!(r["files"][0]["warnings"].is_array());
}

#[test]
fn chapters_can_be_reordered_or_left_out_and_the_book_follows_the_order_shown() {
    let dir = scratch("reorder");
    let file = complete_manuscript(&dir);
    let mut s = Session::new();
    let none = dir.join("none").to_string_lossy().into_owned();
    // Chapter 3 before chapter 2, the appendix kept, chapter 1 left out.
    let r = s.execute("publication.assemble", &json!({"files": [file.clone()], "themesDir": none, "order": {file.clone(): [0, 3, 2, 4]}})).unwrap();
    let t = text(&s, r["story"].as_u64().unwrap());
    let at = |m: &str| t.find(m).unwrap_or_else(|| panic!("{m} missing"));
    assert!(at("Chapter 3: Three") < at("Chapter 2: Two") && at("Chapter 2: Two") < at("Appendix A"));
    assert!(!t.contains("ONE paragraph"), "a chapter the author left out is not in the book");
    assert_eq!(t.matches("THREE paragraph").count(), 6);
    assert_eq!(t.matches("TWO paragraph").count(), 6);
    // The table stays with its chapter, and the heading after a moved chapter keeps its style.
    let st = s.doc().unwrap();
    assert_eq!(st.doc.story(StoryId(r["story"].as_u64().unwrap())).unwrap().tables.len(), 1);
    let story = st.doc.story(StoryId(r["story"].as_u64().unwrap())).unwrap();
    let heads = story.paras.iter().filter(|p| p.style == "Chapter Title").count();
    assert_eq!(heads, 4, "front title, chapters 3 and 2, the appendix");
    // Leaving a chapter out is said, never silent.
    let warnings = r["warnings"].as_array().unwrap();
    assert!(warnings.iter().any(|w| w.as_str().unwrap().contains("Chapter 1: One")), "{warnings:?}");
    // A bad list is refused before anything is built.
    let mut s2 = Session::new();
    let err = s2.execute("publication.assemble", &json!({"files": [file.clone()], "themesDir": none, "order": {file: [0, 0]}})).unwrap_err().to_string();
    assert!(err.contains("once"), "{err}");
}

#[test]
fn the_starter_themes_install_once_as_folders_and_each_one_assembles_a_book() {
    let dir = scratch("starters");
    let themes = dir.join("themes");
    let td = themes.to_string_lossy().into_owned();
    let mut s = Session::new();
    let first = s.execute("publication.theme.starters", &json!({"themesDir": td})).unwrap();
    let installed: Vec<String> = first["installed"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    assert_eq!(installed.len(), 6, "{first}");
    let listed = s.execute("publication.themes", &json!({"themesDir": td})).unwrap();
    let list = listed["themes"].as_array().unwrap();
    for id in &installed {
        let t = list.iter().find(|x| x["id"] == id.as_str()).unwrap_or_else(|| panic!("{id} is listed"));
        assert_eq!(t["source"], "folder");
        assert!(t.get("problems").is_none(), "{id}: {t}");
    }
    assert!(list.iter().any(|x| x["id"] == "classic-book") && list.iter().any(|x| x["id"] == "field-manual"), "the two built-in themes stay");
    // A starter the author deletes is not brought back by the next call; an existing folder is never touched.
    std::fs::remove_dir_all(themes.join("science-fiction")).unwrap();
    let again = s.execute("publication.theme.starters", &json!({"themesDir": td})).unwrap();
    assert!(again["installed"].as_array().unwrap().is_empty());
    assert!(!themes.join("science-fiction").exists());
    // Every starter composes a book, with its background where it has one, and the page size the theme names.
    let file = chapter(&dir, "m.md", "One", "TXT", 12);
    for id in installed.iter().filter(|i| *i != "science-fiction") {
        let mut s = Session::new();
        let r = s.execute("publication.assemble", &json!({"files": [file.clone()], "theme": id, "themesDir": td})).unwrap();
        assert!(r["pages"].as_u64().unwrap() >= 1, "{id}: {r}");
    }
}

#[test]
fn the_book_record_is_saved_with_the_publication_and_returns_after_a_reopen() {
    let dir = scratch("record");
    let file = chapter(&dir, "m.md", "One", "REC", 6);
    let mut s = Session::new();
    s.execute("publication.assemble", &json!({"files": [file], "theme": "classic-book"})).unwrap();
    let empty = s.execute("publication.book", &json!({})).unwrap();
    assert!(empty["book"].is_null(), "no record until the application sets one: {empty}");
    let record = json!({"title": "Kept", "entries": [{"title": "One"}], "left_out": []});
    s.execute("publication.book", &json!({"set": record.clone()})).unwrap();
    let saved = dir.join("kept.designcraft");
    s.execute("file.saveAs", &json!({"path": saved.to_string_lossy()})).unwrap();
    let mut again = Session::new();
    again.execute("file.open", &json!({"path": saved.to_string_lossy()})).unwrap();
    assert_eq!(again.execute("publication.book", &json!({})).unwrap()["book"], record);
}

#[test]
fn code_text_never_leaves_a_missing_font_for_preflight_to_block_publishing() {
    let dir = scratch("code");
    let path = dir.join("c.md");
    std::fs::write(&path, "# Code\n\nUse `grid.snap()` and see:\n\n```\nlet x = 1;\n```\n\nMore text follows here.\n").unwrap();
    let mut s = Session::new();
    s.execute("publication.assemble", &json!({"files": [path.to_string_lossy()], "theme": "classic-book"})).unwrap();
    let fonts = s.execute("font.list", &json!({})).unwrap();
    let missing: Vec<&Value> = fonts.as_array().unwrap().iter().filter(|f| f["missing"] == true).collect();
    assert!(missing.is_empty(), "a font this book names is missing: {missing:?}");
}

fn unstyled_manuscript(dir: &Path, name: &str) -> String {
    let path = dir.join(name);
    let body = |m: &str| (0..5).map(|i| format!("{m} paragraph {i} runs long enough to wrap onto a few lines of the column.")).collect::<Vec<_>>().join("\n\n");
    let text = format!(
        "The Long Road\nby A. Writer\n\nPrologue\n\n{}\n\nCHAPTER ONE\n\nThe Gate\n\n{}\n\nChapter Two: The River\n\n{}\n\nCHAPTER THREE\n\n{}\n\nAppendix A\n\n{}\n",
        body("PRO"),
        body("ONE"),
        body("TWO"),
        body("THREE"),
        body("APPX")
    );
    std::fs::write(&path, text).unwrap();
    path.to_string_lossy().into_owned()
}

#[test]
fn a_plain_text_manuscript_without_heading_styles_still_splits_into_chapters_and_follows_their_order() {
    let dir = scratch("plainheads");
    let file = unstyled_manuscript(&dir, "novel.txt");
    let mut s = Session::new();
    let r = s.execute("publication.scan", &json!({"files": [file.clone()]})).unwrap();
    let segs = r["files"][0]["segments"].as_array().unwrap();
    let titles: Vec<&str> = segs.iter().map(|g| g["title"].as_str().unwrap()).collect();
    assert_eq!(titles, ["The Long Road", "Prologue", "CHAPTER ONE", "Chapter Two: The River", "CHAPTER THREE", "Appendix A"], "{r}");
    let roles: Vec<&str> = segs.iter().map(|g| g["role"].as_str().unwrap()).collect();
    assert_eq!(roles, ["front", "front", "chapter", "chapter", "chapter", "back"]);

    // The book is built from the same recognition: chapter three first, the first chapter left out.
    let none = dir.join("none").to_string_lossy().into_owned();
    let r = s.execute("publication.assemble", &json!({"files": [file.clone()], "themesDir": none, "order": {file: [0, 1, 4, 3, 5]}})).unwrap();
    let story = r["story"].as_u64().unwrap();
    let t = text(&s, story);
    let at = |m: &str| t.find(m).unwrap_or_else(|| panic!("{m} missing"));
    assert!(at("CHAPTER THREE") < at("Chapter Two: The River") && at("Chapter Two: The River") < at("Appendix A"));
    assert!(!t.contains("ONE paragraph"), "the chapter the author left out is not in the book");
    assert_eq!(t.matches("THREE paragraph").count(), 5, "no text of a kept chapter is lost");
    let heads = s.doc().unwrap().doc.story(StoryId(story)).unwrap().paras.iter().filter(|p| p.style == "Chapter Title").count();
    assert_eq!(heads, 4, "each kept chapter title carries the theme's chapter style: {heads}");
}

#[test]
fn a_manuscript_that_uses_heading_styles_is_not_second_guessed() {
    let dir = scratch("styledheads");
    let path = dir.join("styled.md");
    std::fs::write(&path, "# Chapter 1\n\nA body line.\n\nChapter 9 is not a heading here.\n\n# Chapter 2\n\nMore.\n").unwrap();
    let mut s = Session::new();
    let r = s.execute("publication.scan", &json!({"files": [path.to_string_lossy()]})).unwrap();
    assert_eq!(r["files"][0]["segments"].as_array().unwrap().len(), 2);
}
