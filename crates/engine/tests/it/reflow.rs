//! Artwork over flowing text: adding, moving, resizing, cropping, re-wrapping and removing artwork
//! reflows the text around it without losing or reordering any of it, without deleting or detaching the artwork
//! (its identity, wrap setting and placement survive), and each step is one undo step that puts everything back.
use designcraft_doc::{Content, StoryId};
use designcraft_engine::Session;
use designcraft_engine::cmd::base64_encode;
use serde_json::{Value, json};

fn png() -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(32, 32, image::Rgba([60, 90, 160, 255])).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn prose() -> String {
    (0..60).map(|i| format!("Paragraph {i} reads on across the page, with enough words that it fills several lines of a column.")).collect::<Vec<_>>().join("\n\n")
}

/// A two-column page of flowing text (the story's id, the frame's id), no artwork yet.
fn manuscript() -> (Session, u64) {
    let dir = std::env::temp_dir().join(format!("designcraft-reflow-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("m.md");
    std::fs::write(&path, prose()).unwrap();
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 432, "height": 648, "pages": 1, "facingPages": false, "columns": 2, "gutter": 14, "margins": 54, "primaryTextFrame": true})).unwrap();
    let frame = s.doc().unwrap().doc.spreads[0].items.iter().find(|i| matches!(i.content, Content::Text(_))).map(|i| i.id.0).unwrap();
    let r = s.execute("file.place", &json!({"path": path.to_string_lossy(), "frame": frame})).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    (s, r["story"].as_u64().unwrap())
}

fn story_text(s: &Session, story: u64) -> String {
    s.doc().unwrap().doc.story(StoryId(story)).unwrap().text.clone()
}

/// How many lines the story sets, and the first line's text per frame, a fingerprint of where text falls.
fn lines(s: &Session, story: u64) -> Vec<usize> {
    let st = s.doc().unwrap();
    s.cache.get(&st.doc, StoryId(story), None).frames.iter().map(|f| f.lines.len()).collect()
}

fn place_art(s: &mut Session, x: f64, y: f64, w: f64) -> Value {
    let placed = s.execute("file.place", &json!({"base64": base64_encode(&png()), "name": "art.png", "x": x, "y": y, "width": w})).unwrap();
    let id = placed["id"].clone();
    s.execute("object.textWrap", &json!({"ids": [id], "mode": "boundingBox", "offsets": [6, 6, 6, 6]})).unwrap();
    id
}

fn art_exists(s: &Session, id: &Value) -> bool {
    let id = serde_json::from_value(id.clone()).unwrap();
    s.doc().unwrap().doc.item(id).is_some_and(|it| matches!(it.content, Content::Graphic(_)))
}

fn wrap_mode(s: &Session, id: &Value) -> String {
    let id = serde_json::from_value(id.clone()).unwrap();
    format!("{:?}", s.doc().unwrap().doc.item(id).unwrap().wrap.mode)
}

#[test]
fn artwork_reflows_the_text_around_it_and_never_changes_the_text() {
    let (mut s, story) = manuscript();
    let text = story_text(&s, story);
    let before = lines(&s, story);

    // Artwork dropped into the column pushes lines aside; every word is still there, in order.
    let art = place_art(&mut s, 60.0, 100.0, 150.0);
    assert_eq!(story_text(&s, story), text, "adding artwork leaves the text exactly as it was");
    let wrapped = lines(&s, story);
    assert_ne!(wrapped, before, "the text flows around the artwork: {before:?} → {wrapped:?}");

    // Moving the artwork out of the way brings the lines back; moving it back reflows them again.
    s.execute("selection.set", &json!({"ids": [art]})).unwrap();
    s.execute("transform.move", &json!({"dx": 2000, "dy": 0})).unwrap();
    assert_eq!(lines(&s, story), before, "artwork off the text: the text sets as it did");
    s.execute("transform.move", &json!({"dx": -2000, "dy": 0})).unwrap();
    assert_eq!(lines(&s, story), wrapped, "moved back: the same reflow");
    assert_eq!(story_text(&s, story), text);
}

#[test]
fn resizing_cropping_and_changing_the_wrap_each_reflow_and_undo_in_one_step() {
    let (mut s, story) = manuscript();
    let text = story_text(&s, story);
    let art = place_art(&mut s, 60.0, 100.0, 150.0);
    s.execute("selection.set", &json!({"ids": [art]})).unwrap();
    let wrapped = lines(&s, story);

    // Crop the artwork to half its width: the wrap follows the smaller window.
    s.execute("image.crop", &json!({"ids": [art], "rect": [60, 100, 135, 250]})).unwrap();
    let cropped = lines(&s, story);
    assert_ne!(cropped, wrapped, "a smaller window leaves more room for text");
    assert!(art_exists(&s, &art) && story_text(&s, story) == text);
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(lines(&s, story), wrapped, "one undo restores the crop and the reflow with it");
    s.execute("edit.redo", &json!({})).unwrap();
    assert_eq!(lines(&s, story), cropped, "redo reapplies both");
    s.execute("image.crop", &json!({"ids": [art], "reset": true})).unwrap();
    assert_eq!(lines(&s, story), wrapped, "reset opens the window again: the same wrap as before the crop");

    // Resize the artwork larger.
    let before_resize = lines(&s, story);
    s.execute("transform.resize", &json!({"from": [60, 100, 210, 250], "to": [60, 100, 300, 400]})).unwrap();
    assert_ne!(lines(&s, story), before_resize, "bigger artwork, more text pushed aside");
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(lines(&s, story), before_resize);

    // Turn the wrap off and on.
    s.execute("object.textWrap", &json!({"ids": [art], "mode": "none"})).unwrap();
    let unwrapped = lines(&s, story);
    assert_ne!(unwrapped, wrapped, "no wrap: text runs under the artwork");
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(lines(&s, story), wrapped);
    assert_eq!(wrap_mode(&s, &art), "BoundingBox", "the placement intent (wrap) survives every step");
    assert_eq!(story_text(&s, story), text, "and the text never changed");
}

#[test]
fn removing_artwork_returns_the_text_and_undo_returns_the_artwork_itself() {
    let (mut s, story) = manuscript();
    let text = story_text(&s, story);
    let plain = lines(&s, story);
    let art = place_art(&mut s, 60.0, 100.0, 150.0);
    let wrapped = lines(&s, story);
    s.execute("selection.set", &json!({"ids": [art]})).unwrap();
    s.execute("edit.clear", &json!({})).unwrap();
    assert!(!art_exists(&s, &art));
    assert_eq!(lines(&s, story), plain, "the text sets as if the artwork had never been there");
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(art_exists(&s, &art), "undo brings back the same object (the same id)");
    assert_eq!(wrap_mode(&s, &art), "BoundingBox");
    assert_eq!(lines(&s, story), wrapped);
    assert_eq!(story_text(&s, story), text);
}

#[test]
fn artwork_moved_and_cropped_over_a_long_story_never_detaches_or_loses_text() {
    let (mut s, story) = manuscript();
    let text = story_text(&s, story);
    let art = place_art(&mut s, 60.0, 100.0, 150.0);
    s.execute("selection.set", &json!({"ids": [art]})).unwrap();
    s.execute("transform.move", &json!({"dx": 30, "dy": 40})).unwrap();
    s.execute("image.crop", &json!({"ids": [art], "aspect": 1.0})).unwrap();
    assert!(art_exists(&s, &art), "the artwork is still the same object after a move and a crop");
    assert_eq!(story_text(&s, story), text, "the text is whole and in order");
    // Undo everything: back to a plain manuscript.
    for _ in 0..4 {
        let _ = s.execute("edit.undo", &json!({}));
    }
    assert_eq!(story_text(&s, story), text);
}

fn item_top(s: &Session, id: &Value) -> f64 {
    let id = serde_json::from_value(id.clone()).unwrap();
    let it = s.doc().unwrap().doc.item(id).unwrap();
    it.xf.transform_rect_bbox(it.inner_bounds()).y0
}

/// The three ways artwork can sit with text, and what each does when the text above it grows. These are the foundations for
/// a placement choice (move with the text, stay on the page, sit behind it); each is built from the commands the engine
/// already has, and none of them detaches or deletes the artwork.
#[test]
fn the_three_placements_follow_the_text_stay_on_the_page_or_sit_behind_it() {
    // Stay on the page: a page object keeps its place when text is added above; the text reflows around it.
    let (mut s, story) = manuscript();
    let art = place_art(&mut s, 60.0, 300.0, 100.0);
    let top = item_top(&s, &art);
    s.execute("text.select", &json!({"story": story, "anchor": 0, "focus": 0})).unwrap();
    s.execute("text.insert", &json!({"text": "A new paragraph at the top.\n\n"})).unwrap();
    assert_eq!(item_top(&s, &art), top, "stay on the page: typing above does not move it");
    assert!(art_exists(&s, &art));

    // Move with the text: anchored in the story, the object is in the text and travels with its line.
    let (mut s, story) = manuscript();
    let anchored = place_art(&mut s, 60.0, 300.0, 100.0);
    s.execute("anchored.insert", &json!({"ids": [anchored], "story": story, "pos": 400, "position": "aboveLine"})).unwrap();
    let listed = s.execute("anchored.list", &json!({"story": story})).unwrap();
    assert_eq!(listed.as_array().unwrap().len(), 1, "one anchored object");
    let at = listed[0]["pos"].as_u64().unwrap();
    s.execute("text.select", &json!({"story": story, "anchor": 0, "focus": 0})).unwrap();
    s.execute("text.insert", &json!({"text": "Words typed above the anchor. "})).unwrap();
    let after = s.execute("anchored.list", &json!({"story": story})).unwrap();
    assert_eq!(after.as_array().unwrap().len(), 1, "typing never loses the anchored object");
    assert!(after[0]["pos"].as_u64().unwrap() > at, "move with the text: the anchor rides along with the words it follows");

    // Sit behind: artwork sent to the back with no wrap leaves the text exactly as it was, and is below the text frame.
    let (mut s, story) = manuscript();
    let plain = lines(&s, story);
    let art = place_art(&mut s, 0.0, 0.0, 432.0);
    s.execute("object.textWrap", &json!({"ids": [art], "mode": "none"})).unwrap();
    s.execute("selection.set", &json!({"ids": [art]})).unwrap();
    s.execute("object.sendToBack", &json!({})).unwrap();
    assert_eq!(lines(&s, story), plain, "a background does not push the text");
    let order: Vec<_> = s.doc().unwrap().doc.spreads[0].items.iter().map(|i| i.id.0).collect();
    let (a, t) = (order.iter().position(|id| *id == art.as_u64().unwrap()).unwrap(), order.iter().position(|id| matches!(s.doc().unwrap().doc.item(designcraft_doc::ItemId(*id)).unwrap().content, Content::Text(_))).unwrap());
    assert!(a < t, "the artwork is behind the text frame: {order:?}");
}

/// Lines whose slot overlaps the artwork's current bounding box (spread coordinates; the text frame is untransformed and its lines are already in spread space).
fn lines_hitting(s: &Session, story: u64, art: &Value) -> usize {
    let st = s.doc().unwrap();
    let id = serde_json::from_value(art.clone()).unwrap();
    let b = st.doc.item(id).unwrap().bounds();
    let cs = s.cache.get(&st.doc, StoryId(story), None);
    cs.frames[0]
        .lines
        .iter()
        .filter(|l| {
            let (x0, x1) = (l.x0, l.x1);
            let (y0, y1) = (l.baseline - l.ascent, l.baseline + l.descent);
            x0 < b.x1 && x1 > b.x0 && y0 < b.y1 && y1 > b.y0
        })
        .count()
}

#[test]
fn transforming_artwork_recomposes_the_text_around_its_new_shape() {
    for (cmd, params) in [
        ("transform.rotate", json!({"angle": 35})),
        ("transform.shear", json!({"angle": 25})),
        ("transform.scale", json!({"x": 1.8, "y": 1.8})),
        ("transform.flip", json!({"axis": "horizontal"})),
    ] {
        let (mut s, story) = manuscript();
        let text = story_text(&s, story);
        let art = place_art(&mut s, 60.0, 100.0, 120.0);
        s.execute("selection.set", &json!({"ids": [art]})).unwrap();
        let before = lines(&s, story);
        s.execute(cmd, &params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
        assert_eq!(lines_hitting(&s, story, &art), 0, "{cmd}: text runs through the transformed artwork");
        assert_eq!(story_text(&s, story), text, "{cmd}: no text lost");
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(lines(&s, story), before, "{cmd}: undo restores the composition");
    }
}

#[test]
fn replacing_an_image_keeps_the_frame_its_placement_and_its_adjustments() {
    let (mut s, story) = manuscript();
    let art = place_art(&mut s, 60.0, 100.0, 120.0);
    s.execute("object.imageAdjust", &json!({"ids": [art], "contrast": 20, "saturation": -10})).unwrap();
    s.execute("object.gradientFeather", &json!({"ids": [art], "on": true, "angle": 90, "start": 100, "end": 0})).unwrap();
    s.execute("selection.set", &json!({"ids": [art]})).unwrap();
    s.execute("transform.rotate", &json!({"angle": 20})).unwrap();
    let asset_of = |s: &Session| match &s.doc().unwrap().doc.item(serde_json::from_value(art.clone()).unwrap()).unwrap().content {
        Content::Graphic(g) => (g.asset, g.adjust.is_some()),
        _ => panic!("not a graphic"),
    };
    let (old_asset, _) = asset_of(&s);
    let before = lines(&s, story);
    let other = {
        let mut out = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(48, 24, image::Rgba([200, 60, 40, 255])).write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    };
    let dir = std::env::temp_dir().join(format!("designcraft-replace-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("other.png");
    std::fs::write(&path, other).unwrap();
    s.execute("file.place", &json!({"path": path.to_string_lossy(), "frame": art})).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let (new_asset, adjusted) = asset_of(&s);
    assert_ne!(new_asset, old_asset, "the picture changed");
    assert!(adjusted, "the adjustments stayed with the frame");
    assert!(art_exists(&s, &art), "the same frame, not a new object");
    assert_eq!(wrap_mode(&s, &art), "BoundingBox", "its text wrap stayed");
    assert!(lines(&s, story) != Vec::<usize>::new());
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(asset_of(&s).0, old_asset, "undo puts the old picture back");
    assert_eq!(lines(&s, story), before);
}
