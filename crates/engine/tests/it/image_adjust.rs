//! Non-destructive image adjustments: `object.imageAdjust` changes what a placed image looks like on
//! the canvas and in the exported PDF (the same way in both), keeps the asset's own pixels as they were,
//! and is undoable, switchable, resettable and saved with the document.
use designcraft_doc::Content;
use designcraft_engine::Session;
use designcraft_engine::cmd::{base64_decode, base64_encode};
use designcraft_render::Renderer;
use serde_json::{Value, json};

const BASE: [u8; 3] = [90, 120, 150];

fn png() -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(24, 24, image::Rgba([BASE[0], BASE[1], BASE[2], 255])).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

/// A 100 × 100 pt page with the flat-colour image placed over all of it; the placed frame is selected.
fn session() -> (Session, Value) {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 100, "height": 100, "pages": 1})).unwrap();
    let placed = s.execute("file.place", &json!({"base64": base64_encode(&png()), "name": "flat.png", "x": 0, "y": 0, "width": 100})).unwrap();
    (s, placed["id"].clone())
}

fn canvas(s: &Session) -> [u8; 3] {
    let img = Renderer::new().render_page(&s.doc().unwrap().doc, &s.cache, 0, 1.0, false, &Default::default()).unwrap();
    let p = img.pixel(50, 50);
    [p[0], p[1], p[2]]
}

fn pdf(s: &mut Session) -> [u8; 3] {
    let report = s.execute("file.exportPdf", &json!({"compress": false})).unwrap();
    let bytes = base64_decode(report["base64"].as_str().unwrap());
    let img = designcraft_render::render_pdf_page(&bytes, 0, 100).expect("the exported PDF reads back");
    let p = img.data()[usize::from(img.width()) * 50 + 50];
    [p.r, p.g, p.b]
}

fn near(a: [u8; 3], b: [u8; 3], tolerance: u8) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= tolerance)
}

fn graphic_adjust(s: &Session, id: &Value) -> Option<Box<designcraft_color::image_adjust::ImageAdjust>> {
    let id = serde_json::from_value(id.clone()).unwrap();
    match &s.doc().unwrap().doc.item(id).unwrap().content {
        Content::Graphic(g) => g.adjust.clone(),
        _ => panic!("not a graphic"),
    }
}

#[test]
fn adjustments_show_on_the_canvas_and_in_the_pdf_and_the_original_is_untouched() {
    let (mut s, id) = session();
    let (c0, p0) = (canvas(&s), pdf(&mut s));
    assert!(near(c0, BASE, 3) && near(p0, BASE, 8), "an unadjusted image shows its own colour: canvas {c0:?}, PDF {p0:?}");
    let asset_before: Vec<_> = s.doc().unwrap().doc.assets.values().map(|a| a.data.key()).collect();

    s.execute("object.imageAdjust", &json!({"ids": [id], "brightness": 40, "saturation": -100})).unwrap();
    let (c1, p1) = (canvas(&s), pdf(&mut s));
    assert!(c1.iter().all(|v| *v > c0[0]) && c1[0].abs_diff(c1[2]) <= 2, "lighter and grey on the canvas: {c1:?}");
    assert!(near(c1, p1, 8), "the PDF agrees with the canvas: canvas {c1:?}, PDF {p1:?}");

    let asset_after: Vec<_> = s.doc().unwrap().doc.assets.values().map(|a| a.data.key()).collect();
    assert_eq!(asset_before, asset_after, "the asset's own pixels are never replaced");
}

#[test]
fn adjustments_undo_switch_off_reset_and_save() {
    let (mut s, id) = session();
    let plain = canvas(&s);
    s.execute("object.imageAdjust", &json!({"ids": [id], "exposure": 1.0, "hue": 90})).unwrap();
    let adjusted = canvas(&s);
    assert!(!near(adjusted, plain, 6), "{adjusted:?} vs {plain:?}");

    s.execute("edit.undo", &json!({})).unwrap();
    assert!(near(canvas(&s), plain, 2) && graphic_adjust(&s, &id).is_none(), "undo brings the image back");
    s.execute("edit.redo", &json!({})).unwrap();
    assert!(near(canvas(&s), adjusted, 2), "redo applies it again");

    // Off keeps the values; on shows them again.
    s.execute("object.imageAdjust", &json!({"ids": [id], "enabled": false})).unwrap();
    assert!(near(canvas(&s), plain, 2), "switched off, the image is as it was");
    assert_eq!(graphic_adjust(&s, &id).unwrap().exposure, 1.0, "and the values are kept");
    s.execute("object.imageAdjust", &json!({"ids": [id], "enabled": true})).unwrap();
    assert!(near(canvas(&s), adjusted, 2));

    // Saved with the document, applied again when it is reopened.
    let dir = std::env::temp_dir().join(format!("designcraft-adjust-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.designcraft");
    s.execute("file.saveAs", &json!({"path": path.to_string_lossy()})).unwrap();
    let mut reopened = Session::new();
    reopened.execute("file.open", &json!({"path": path.to_string_lossy()})).unwrap();
    assert!(near(canvas(&reopened), adjusted, 2), "the reopened document shows the adjusted image");
    let first = reopened.doc().unwrap().doc.spreads[0].items.iter().find(|i| matches!(i.content, Content::Graphic(_))).unwrap().id;
    assert!(matches!(&reopened.doc().unwrap().doc.item(first).unwrap().content, Content::Graphic(g) if g.adjust.as_ref().is_some_and(|a| a.exposure == 1.0 && a.hue == 90.0)));

    s.execute("object.imageAdjust", &json!({"ids": [id], "reset": true})).unwrap();
    assert!(graphic_adjust(&s, &id).is_none() && near(canvas(&s), plain, 2), "reset removes every adjustment");
}

#[test]
fn a_bad_value_is_refused_and_changes_nothing() {
    let (mut s, id) = session();
    for bad in [json!({"brightness": 500}), json!({"exposure": "bright"}), json!({"levels": {"inBlack": 0.9, "inWhite": 0.1}}), json!({"curve": [[0, 2]]})] {
        let mut p = bad.clone();
        p["ids"] = json!([id]);
        assert!(s.execute("object.imageAdjust", &p).is_err(), "{bad} should be refused");
    }
    assert!(graphic_adjust(&s, &id).is_none());
}

// ---- Crop ----

fn frame_and_image(s: &Session, id: &Value) -> (designcraft_geom::Rect, designcraft_geom::Rect) {
    let id = serde_json::from_value(id.clone()).unwrap();
    let it = s.doc().unwrap().doc.item(id).unwrap();
    let Content::Graphic(g) = &it.content else { panic!("not a graphic") };
    (it.inner_bounds(), g.xf.transform_rect_bbox(designcraft_geom::Rect::new(0.0, 0.0, g.size.0, g.size.1)))
}

#[test]
fn crop_moves_the_window_not_the_picture_and_reset_brings_it_all_back() {
    let (mut s, id) = session();
    let (full, image) = frame_and_image(&s, &id);
    assert!(full.width() > 99.0 && image.width() > 99.0);

    s.execute("image.crop", &json!({"ids": [id], "rect": [20, 10, 80, 60]})).unwrap();
    let (window, image_after) = frame_and_image(&s, &id);
    assert!(window.width() < full.width() && window.height() < full.height(), "the window is smaller: {window:?}");
    assert!((window.width() - 60.0).abs() < 0.01 && (window.height() - 50.0).abs() < 0.01, "{window:?}");
    assert_eq!(image_after, image, "the picture did not move or change size");
    // Outside the picture there is nothing to show: a window asked for beyond it stops at its edge.
    s.execute("image.crop", &json!({"ids": [id], "rect": [-50, -50, 500, 500]})).unwrap();
    let (widest, _) = frame_and_image(&s, &id);
    assert!(widest.x0 >= image.x0 - 0.01 && widest.x1 <= image.x1 + 0.01 && widest.width() > 99.0, "{widest:?}");

    s.execute("image.crop", &json!({"ids": [id], "rect": [20, 10, 80, 60]})).unwrap();
    s.execute("image.crop", &json!({"ids": [id], "aspect": 1.0})).unwrap();
    let (square, _) = frame_and_image(&s, &id);
    assert!((square.width() - square.height()).abs() < 0.01, "held to a square: {square:?}");
    s.execute("image.crop", &json!({"ids": [id], "reset": true})).unwrap();
    let (reset, _) = frame_and_image(&s, &id);
    assert_eq!(reset, image, "reset opens the window to the whole picture");

    s.execute("image.crop", &json!({"ids": [id], "rect": [20, 10, 80, 60]})).unwrap();
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(frame_and_image(&s, &id).0, image, "one undo step undoes a crop");
}

#[test]
fn sliding_the_picture_inside_the_window_keeps_it_covering_the_window() {
    let (mut s, id) = session();
    s.execute("image.crop", &json!({"ids": [id], "rect": [30, 30, 70, 70]})).unwrap();
    let (window, image) = frame_and_image(&s, &id);
    s.execute("image.crop", &json!({"ids": [id], "move": [10, -5]})).unwrap();
    let (window2, image2) = frame_and_image(&s, &id);
    assert_eq!(window2, window, "sliding leaves the window as it is");
    assert!((image2.x0 - image.x0 - 10.0).abs() < 0.01 && (image2.y0 - image.y0 + 5.0).abs() < 0.01, "{image:?} → {image2:?}");
    // A slide that would uncover the window stops where the picture reaches its edge.
    s.execute("image.crop", &json!({"ids": [id], "move": [1000, 1000]})).unwrap();
    let (_, image3) = frame_and_image(&s, &id);
    assert!(image3.x0 <= window.x0 + 0.01 && image3.y0 <= window.y0 + 0.01, "{image3:?} still covers {window:?}");
    assert!(s.execute("image.crop", &json!({"ids": [id]})).is_err(), "a call that asks for nothing is refused");
    assert!(s.execute("image.crop", &json!({"ids": [id], "aspect": -1})).is_err());
}

#[test]
fn a_cropped_image_shows_only_the_window_on_the_canvas_and_in_the_pdf() {
    let (mut s, id) = session();
    s.execute("image.crop", &json!({"ids": [id], "rect": [0, 0, 50, 100]})).unwrap();
    let inside = |p: [u8; 3]| near(p, BASE, 8);
    let img = Renderer::new().render_page(&s.doc().unwrap().doc, &s.cache, 0, 1.0, false, &Default::default()).unwrap();
    let (l, r) = (img.pixel(25, 50), img.pixel(75, 50));
    assert!(inside([l[0], l[1], l[2]]), "the window shows the picture: {l:?}");
    assert!(r[..3].iter().all(|v| *v > 240) || r[3] == 0, "the cropped half shows the page, not the picture: {r:?}");
    let report = s.execute("file.exportPdf", &json!({"compress": false})).unwrap();
    let bytes = base64_decode(report["base64"].as_str().unwrap());
    let page = designcraft_render::render_pdf_page(&bytes, 0, 100).expect("the exported PDF reads back");
    let at = |x: usize| page.data()[usize::from(page.width()) * 50 + x];
    let (l, r) = (at(25), at(75));
    assert!(inside([l.r, l.g, l.b]) && l.a == 255, "the PDF shows the window: {l:?}");
    assert!(r.a == 0 || (r.r > 240 && r.g > 240 && r.b > 240), "and not the cropped half: {r:?}");
}
