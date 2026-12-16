//! Imported tables fit the column they are set in, never run into the next column's text or off
//! the page, and preflight says so when one does: the overlap and clipping seen in a two-column
//! manuscript whose Markdown tables were set 300 pt wide in 160 pt columns.
use designcraft_doc::StoryId;
use designcraft_engine::Session;
use serde_json::{Value, json};

const PROSE: &str = "Each operative rolls a die and adds their Signal score. A character who is out of rations takes one point of Strain at dawn. On a failure, the scene escalates and the Warden spends one Threat.";

fn table_md(cols: usize, rows: usize, cell: &str) -> String {
    let row = |f: &dyn Fn(usize) -> String| format!("| {} |\n", (0..cols).map(f).collect::<Vec<_>>().join(" | "));
    let mut out = row(&|c| format!("Col{c}"));
    out += &format!("|{}\n", "---|".repeat(cols));
    for r in 0..rows {
        out += &row(&|c| if c == cols - 1 { format!("{cell} {r}") } else { format!("r{r}c{c}") });
    }
    out
}

/// A two-column, 432 x 648 pt document with `md` placed into its primary text frame.
fn manuscript(md: &str) -> (Session, u64) {
    let dir = std::env::temp_dir().join(format!("designcraft-tables-{}-{}", std::process::id(), md.len()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("m.md");
    std::fs::write(&path, md).unwrap();
    let mut s = Session::new();
    s.execute(
        "file.new",
        &json!({"width": 432, "height": 648, "pages": 1, "facingPages": false, "columns": 2, "gutter": 14, "margins": 54, "primaryTextFrame": true}),
    )
    .unwrap();
    let frame = s.doc().unwrap().doc.spreads[0]
        .items
        .iter()
        .find(|i| matches!(i.content, designcraft_doc::Content::Text(_)))
        .map(|i| i.id.0)
        .expect("the primary text frame");
    let r = s.execute("file.place", &json!({"path": path.to_string_lossy(), "frame": frame})).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let story = r["story"].as_u64().unwrap();
    (s, story)
}

fn issues(s: &mut Session) -> Vec<Value> {
    s.execute("preflight.run", &json!({})).unwrap()["issues"].as_array().unwrap().clone()
}

fn table_issues(s: &mut Session, severity: &str) -> Vec<String> {
    issues(s).iter().filter(|i| i["severity"] == severity && i["kind"].as_str().unwrap().starts_with("table")).map(|i| i["kind"].as_str().unwrap().to_owned()).collect()
}

/// Every table fragment: (frame's column rects, the fragment's rect).
fn fragments(s: &Session, story: u64) -> Vec<(Vec<designcraft_geom::Rect>, designcraft_compose::TableFrag)> {
    let st = s.doc().unwrap();
    let cs = s.cache.get(&st.doc, StoryId(story), None);
    cs.frames.iter().flat_map(|f| f.tables.iter().map(|t| (f.columns.clone(), t.clone()))).collect()
}

fn table_id(s: &Session, story: u64) -> u64 {
    *s.doc().unwrap().doc.story(StoryId(story)).unwrap().tables.keys().next().unwrap()
}

fn cell_texts(s: &Session, story: u64) -> Vec<String> {
    let st = s.doc().unwrap();
    st.doc.story(StoryId(story)).unwrap().tables.values().flat_map(|t| t.cells.iter().map(|c| c.text.text.clone())).collect()
}

#[test]
fn an_imported_table_fits_the_column_it_is_set_in() {
    let md = format!("{PROSE}\n\n{}\n{PROSE}\n", table_md(3, 4, "Succeed, choose two boons"));
    let (mut s, story) = manuscript(&md);
    let frags = fragments(&s, story);
    assert!(!frags.is_empty(), "the table is placed");
    for (cols, frag) in &frags {
        let col = cols[frag.column as usize];
        assert!(frag.rect.x1 <= col.x1 + 0.5 && frag.rect.x0 >= col.x0 - 0.5, "inside its column: {:?} in {:?}", frag.rect, col);
        assert!(frag.rect.width() > col.width() * 0.9, "and uses it: {} of {}", frag.rect.width(), col.width());
    }
    assert_eq!(table_issues(&mut s, "error"), Vec::<String>::new(), "{:?}", issues(&mut s));
    // Nothing of the table is lost: every cell, in reading order.
    let cells = cell_texts(&s, story);
    assert_eq!(cells.len(), 15);
    assert_eq!(cells[0], "Col0");
    assert_eq!(cells[14], "Succeed, choose two boons 3");
}

#[test]
fn a_table_set_wider_than_its_column_is_reported_not_exported_silently() {
    let (mut s, story) = manuscript(&format!("{PROSE}\n\n{}\n{}", table_md(3, 4, "Gain one Strain"), format!("{PROSE}\n\n").repeat(14)));
    let t = table_id(&s, story);
    // The old behaviour: three 100 pt columns as set, in a column about 160 pt wide.
    s.execute("table.options", &json!({"story": story, "table": t, "placement": {"kind": "asSet"}, "autoWidths": false, "rows": [0, 4], "cols": [0, 2]})).unwrap();
    s.execute("table.setColumnWidth", &json!({"story": story, "table": t, "width": 100, "rows": [0, 4], "cols": [0, 2]})).unwrap();
    let (cols, frag) = fragments(&s, story).remove(0);
    assert!(frag.rect.width() > cols[frag.column as usize].width() * 1.5, "the defect is reproduced: {:?}", frag.rect);
    let errors = table_issues(&mut s, "error");
    assert!(errors.contains(&"tableOverflowsColumn".to_owned()), "{errors:?}");
    assert!(errors.contains(&"tableOverlapsText".to_owned()), "{errors:?}");
    // Putting it back to fit clears every one of them.
    s.execute("table.options", &json!({"story": story, "table": t, "placement": {"kind": "fitColumn"}, "rows": [0, 4], "cols": [0, 2]})).unwrap();
    assert_eq!(table_issues(&mut s, "error"), Vec::<String>::new(), "{:?}", issues(&mut s));
}

#[test]
fn the_placement_modes_set_the_table_as_asked_and_undo_restores_it() {
    let (mut s, story) = manuscript(&format!("{PROSE}\n\n{}\n{PROSE}\n", table_md(5, 4, "Succeed with a boon")));
    let t = table_id(&s, story);
    let set = |s: &mut Session, placement: Value| s.execute("table.options", &json!({"story": story, "table": t, "placement": placement, "rows": [0, 4], "cols": [0, 4]})).unwrap();
    let (cols, fit) = fragments(&s, story).remove(0);
    let column = cols[fit.column as usize].width();

    set(&mut s, json!({"kind": "spanColumns"}));
    let (cols, span) = fragments(&s, story).remove(0);
    let frame = cols.last().unwrap().x1 - cols.first().unwrap().x0;
    assert!(span.rect.width() > column * 1.5, "set across the columns: {} against one column of {column}", span.rect.width());
    assert!(span.rect.x1 <= cols.last().unwrap().x1 + 0.5 && span.rect.x0 >= cols[0].x0 - 0.5, "and inside the frame ({frame})");
    assert_eq!(table_issues(&mut s, "error"), Vec::<String>::new(), "{:?}", issues(&mut s));

    set(&mut s, json!({"kind": "custom", "width": 100.0, "offset": 20.0}));
    let (cols, custom) = fragments(&s, story).remove(0);
    assert!((custom.rect.width() - 100.0).abs() < 1.0, "{}", custom.rect.width());
    assert!((custom.rect.x0 - (cols[custom.column as usize].x0 + 20.0)).abs() < 1.0);

    set(&mut s, json!({"kind": "ownPage"}));
    let (_, own) = fragments(&s, story).remove(0);
    assert!(own.rect.width() > column * 1.5);
    // The text after it goes on after the table's frame: nothing is lost.
    assert_eq!(table_issues(&mut s, "error"), Vec::<String>::new());
    let st = s.doc().unwrap();
    assert!(!s.cache.get(&st.doc, StoryId(story), None).is_overset(), "the manuscript still fits");

    // One undo per change, back to the column fit.
    for _ in 0..3 {
        s.execute("edit.undo", &json!({})).unwrap();
    }
    let (_, back) = fragments(&s, story).remove(0);
    assert!((back.rect.width() - fit.rect.width()).abs() < 0.5, "undone: {} against {}", back.rect.width(), fit.rect.width());
    s.execute("edit.redo", &json!({})).unwrap();
    let (_, again) = fragments(&s, story).remove(0);
    assert!(again.rect.width() > column * 1.5, "redone: set across the columns");
}

#[test]
fn a_table_too_wide_to_read_in_a_column_says_so_instead_of_shrinking_its_type() {
    let (mut s, _) = manuscript(&format!("{PROSE}\n\n{}\n", table_md(9, 3, "Incendiary")));
    let warnings = table_issues(&mut s, "warning");
    assert!(warnings.contains(&"tableTooNarrow".to_owned()), "{warnings:?}: {:?}", issues(&mut s));
    assert_eq!(table_issues(&mut s, "error"), Vec::<String>::new(), "it still fits the column");
}

#[test]
fn a_long_table_continues_across_columns_and_pages_with_its_header_repeated() {
    let (mut s, story) = manuscript(&table_md(3, 120, "Gain one Strain"));
    let frags = fragments(&s, story);
    assert!(frags.len() > 3, "the table runs over several columns and pages: {}", frags.len());
    assert!(frags[0].1.repeated_rows.is_empty() && frags[0].1.first);
    assert!(frags[1..].iter().all(|(_, f)| !f.repeated_rows.is_empty()), "every continuation repeats the header row");
    let shown: usize = frags.iter().map(|(_, f)| f.rows.len()).sum();
    assert_eq!(shown, 121, "every row appears once");
    assert_eq!(table_issues(&mut s, "error"), Vec::<String>::new());
    assert!(!s.cache.get(&s.doc().unwrap().doc, StoryId(story), None).is_overset());
}

#[test]
fn placement_and_widths_survive_save_and_reopen() {
    let (mut s, story) = manuscript(&format!("{PROSE}\n\n{}\n", table_md(3, 3, "Gain one Strain")));
    let t = table_id(&s, story);
    s.execute("table.options", &json!({"story": story, "table": t, "placement": {"kind": "custom", "width": 120.0, "offset": 5.0}, "rows": [0, 3], "cols": [0, 2]})).unwrap();
    let before = fragments(&s, story).remove(0).1.rect;
    let path = std::env::temp_dir().join(format!("designcraft-tables-save-{}.designcraft", std::process::id()));
    s.execute("file.saveAs", &json!({"path": path.to_string_lossy()})).unwrap();
    let mut reopened = Session::new();
    reopened.execute("file.open", &json!({"path": path.to_string_lossy()})).unwrap();
    let _ = std::fs::remove_file(&path);
    let after = fragments(&reopened, story).remove(0).1.rect;
    assert!((after.width() - before.width()).abs() < 0.01 && (after.x0 - before.x0).abs() < 0.01, "{before:?} then {after:?}");
    assert!((after.width() - 120.0).abs() < 1.0);
}

#[test]
fn a_problem_with_one_table_on_one_page_is_reported_once() {
    // A six-column table in a 160 pt column: too narrow to keep words whole, and long enough to continue into the
    // second column and onto further pages. Each page gets the warning once, not once per fragment.
    let md = format!("{PROSE}\n\n{}\n{PROSE}\n", table_md(6, 40, "Succeed, choose two boons from the list"));
    let (mut s, _story) = manuscript(&md);
    let warnings: Vec<_> = issues(&mut s).into_iter().filter(|i| i["kind"] == "tableTooNarrow").collect();
    assert!(!warnings.is_empty(), "the narrow table is reported");
    let mut seen = std::collections::HashSet::new();
    for w in &warnings {
        assert!(seen.insert((w["item"].clone(), w["page"].clone(), w["message"].clone())), "reported twice: {w}");
    }
}

#[test]
fn a_spanning_table_that_runs_on_goes_to_the_next_frame_not_over_itself() {
    // Long enough to need several frames. Set across the columns, each frame holds one fragment of it: a
    // second fragment in the same frame (in its "second column") was drawn over the first, so the cells'
    // text of two different rows printed on top of each other.
    let (mut s, story) = manuscript(&format!("{PROSE}\n\n{}\n{PROSE}\n", table_md(5, 60, "Succeed with a boon")));
    let t = table_id(&s, story);
    s.execute("table.options", &json!({"story": story, "table": t, "placement": {"kind": "spanColumns"}, "rows": [0, 60], "cols": [0, 4]})).unwrap();
    let st = s.doc().unwrap();
    let cs = s.cache.get(&st.doc, StoryId(story), None);
    let counts: Vec<usize> = cs.frames.iter().map(|f| f.tables.len()).collect();
    assert!(counts.iter().filter(|&&n| n > 0).count() >= 2, "the table runs over several frames: {counts:?}");
    assert!(counts.iter().all(|&n| n <= 1), "no frame holds two fragments of one spanning table: {counts:?}");
}
