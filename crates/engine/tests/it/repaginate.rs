//! A story flowed with autoflow does not repaginate when its text changes; `text.repaginate`
//! brings its pages in line, growing and shrinking, without touching other content.
use designcraft_engine::Session;
use serde_json::json;

fn flowed() -> (Session, u64) {
    let dir = std::env::temp_dir().join(format!("designcraft-repaginate-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("long.txt");
    std::fs::write(&path, vec!["Lorem ipsum dolor sit amet, consectetur adipiscing elit. ".repeat(12); 40].join("\n")).unwrap();
    let mut s = Session::new();
    s.execute("file.new", &json!({"pages": 1, "facingPages": false, "width": 400, "height": 500, "margins": 36})).unwrap();
    let r = s.execute("file.place", &json!({"path": path.to_string_lossy(), "autoflow": true})).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    (s, r["story"].as_u64().unwrap())
}

fn pages(s: &Session) -> usize {
    s.doc().unwrap().doc.page_count()
}

#[test]
fn a_flowed_story_grows_and_shrinks_with_its_text() {
    let (mut s, story) = flowed();
    let base = pages(&s);
    assert!(base > 2, "the text should need several pages: {base}");
    let len = s.doc().unwrap().doc.story(designcraft_doc::StoryId(story)).unwrap().len();

    // Text added: the story is overset and the page count does not follow by itself.
    let extra = "More revised paragraph text that did not fit before. ".repeat(400);
    s.execute("story.replaceRange", &json!({"story": story, "start": 0, "end": 0, "text": extra})).unwrap();
    assert_eq!(pages(&s), base, "autoflow does not repaginate on its own");
    let r = s.execute("text.repaginate", &json!({"story": story})).unwrap();
    assert!(r["pagesAdded"].as_u64().unwrap() > 0, "{r}");
    assert_eq!(r["overset"], false, "{r}");
    assert!(pages(&s) > base);

    // Text removed: the pages that hold only empty frames of the story go.
    s.execute("story.replaceRange", &json!({"story": story, "start": 0, "end": extra.len(), "text": ""})).unwrap();
    let r = s.execute("text.repaginate", &json!({"story": story})).unwrap();
    assert!(r["pagesRemoved"].as_u64().unwrap() > 0, "{r}");
    assert_eq!(pages(&s), base, "back to the original page count");
    assert_eq!(s.doc().unwrap().doc.story(designcraft_doc::StoryId(story)).unwrap().len(), len);

    // Nothing to do when the text already fits.
    let r = s.execute("text.repaginate", &json!({"story": story})).unwrap();
    assert_eq!((r["pagesAdded"].as_u64(), r["pagesRemoved"].as_u64()), (Some(0), Some(0)), "{r}");
    assert!(s.execute("text.repaginate", &json!({"story": 999_999})).is_err());
    assert!(s.execute("text.repaginate", &json!({"story": story, "maxPages": 0})).is_err());
}

fn manuscript(headings: usize) -> (Session, u64) {
    let dir = std::env::temp_dir().join(format!("designcraft-toc-flow-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("book.md");
    let md: String = (1..=headings).map(|i| format!("# Chapter {i}\n\nBody text for chapter {i}. Lorem ipsum dolor sit amet, consectetur adipiscing elit.\n\n")).collect();
    std::fs::write(&path, md).unwrap();
    let mut s = Session::new();
    s.execute("file.new", &json!({"pages": 1, "facingPages": false, "width": 400, "height": 500, "margins": 36})).unwrap();
    // A front page for the contents, then the manuscript flowing from page 2.
    s.execute("layout.pages.insert", &json!({"count": 1, "after": 0})).unwrap();
    let r = s.execute("file.place", &json!({"path": path.to_string_lossy(), "page": 2, "autoflow": true})).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    (s, r["story"].as_u64().unwrap())
}

fn toc_text(s: &Session, story: u64) -> String {
    s.doc().unwrap().doc.story(designcraft_doc::StoryId(story)).unwrap().text.to_string()
}

#[test]
fn a_table_of_contents_longer_than_its_page_continues_onto_added_pages() {
    let (mut s, body) = manuscript(120);
    let before = pages(&s);
    let r = s.execute("toc.generate", &json!({"entries": [{"style": "Heading 1"}], "page": 1})).unwrap();
    let story = r["story"].as_u64().unwrap();
    let entries = r["entries"].as_u64().unwrap();
    assert!(entries >= 120, "{r}");
    let d = &s.doc().unwrap().doc;
    assert!(d.story(designcraft_doc::StoryId(story)).unwrap().frames.len() > 1, "one frame cannot hold 120 entries");
    assert!(d.page_count() > before, "the contents added pages");
    assert!(designcraft_compose::compose_story(d, designcraft_doc::StoryId(story), &Default::default()).overset_at.is_none(), "text left over");
    assert!(s.execute("preflight.run", &json!({})).is_ok());

    // Page numbers listed are the pages the headings are on after the contents were added.
    let listed = s.execute("toc.entries", &json!({"entries": [{"style": "Heading 1"}]})).unwrap();
    let last = listed.as_array().unwrap().last().unwrap()["page"].as_str().unwrap().to_string();
    let text = toc_text(&s, story);
    let tail = text.lines().last().unwrap();
    assert!(tail.ends_with(&last), "last entry `{tail}` should end with page {last}");

    // Updating again changes nothing; shrinking the contents gives the pages back.
    let n = pages(&s);
    s.execute("toc.update", &json!({})).unwrap();
    assert_eq!(pages(&s), n, "an update of an up-to-date table adds no pages");
    let (start, end) = {
        let text = toc_text(&s, body);
        (text.find("Chapter 6").unwrap(), text.len())
    };
    s.execute("story.replaceRange", &json!({"story": body, "start": start, "end": end, "text": ""})).unwrap();
    let r = s.execute("toc.update", &json!({})).unwrap();
    assert_eq!(r["entries"], json!(5), "{r}");
    let after_toc = pages(&s);
    assert!(after_toc < n, "pages the contents no longer fill are removed: {after_toc} of {n}");
    s.execute("text.repaginate", &json!({"story": body})).unwrap();
    assert!(pages(&s) < after_toc, "and so are those of the shortened manuscript");
    let end = s.execute("toc.update", &json!({})).unwrap();
    assert_eq!(end["entries"], json!(5));
    assert!(s.execute("toc.entries", &json!({"entries": [{"style": "Heading 1"}]})).unwrap().as_array().unwrap().len() == 5);
}

#[test]
fn an_index_longer_than_its_page_continues_onto_added_pages() {
    let mut s = Session::new();
    s.execute("file.new", &json!({"pages": 2, "facingPages": false, "width": 400, "height": 500, "margins": 36})).unwrap();
    let text = "word ".repeat(150);
    let r = s.execute("frame.create", &json!({"rect": [40, 40, 360, 460], "content": "text", "text": text})).unwrap();
    let frame = designcraft_doc::ItemId(r["id"].as_u64().unwrap());
    let story = s.doc().unwrap().doc.item(frame).unwrap().text_frame().unwrap().story;
    for i in 0..150 {
        s.execute("text.select", &json!({"story": story.0, "anchor": 0, "focus": 0})).unwrap();
        s.execute("index.addReference", &json!({"topic": format!("Topic {i:03}")})).unwrap();
    }
    let before = pages(&s);
    let r = s.execute("index.generate", &json!({"page": 2})).unwrap();
    let index = designcraft_doc::StoryId(r["story"].as_u64().unwrap());
    let d = &s.doc().unwrap().doc;
    assert_eq!(r["entries"], json!(150), "{r}");
    assert!(d.story(index).unwrap().frames.len() > 1, "150 entries do not fit one frame");
    assert!(d.page_count() > before);
    assert!(designcraft_compose::compose_story(d, index, &Default::default()).overset_at.is_none(), "text left over");
    let n = pages(&s);
    s.execute("index.update", &json!({})).unwrap();
    assert_eq!(pages(&s), n, "an up-to-date index adds no pages");
}

fn manuscript_from_page_one(headings: usize) -> (Session, u64) {
    let dir = std::env::temp_dir().join(format!("designcraft-toc-front-{}-{headings}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("book.md");
    let md: String = (1..=headings).map(|i| format!("# Chapter {i}\n\nBody text for chapter {i}. Lorem ipsum dolor sit amet, consectetur adipiscing elit.\n\n")).collect();
    std::fs::write(&path, md).unwrap();
    let mut s = Session::new();
    s.execute("file.new", &json!({"pages": 1, "facingPages": false, "width": 400, "height": 500, "margins": 36})).unwrap();
    // The manuscript starts on page 1, as in the stress document: nothing is free in front of it.
    let r = s.execute("file.place", &json!({"path": path.to_string_lossy(), "autoflow": true})).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    (s, r["story"].as_u64().unwrap())
}

/// The pages holding frames of `story`, and the pages holding any other item.
fn pages_of(s: &Session, story: u64) -> (Vec<usize>, Vec<usize>) {
    let d = &s.doc().unwrap().doc;
    let sid = designcraft_doc::StoryId(story);
    let frames = d.story(sid).unwrap().frames.clone();
    let mine: Vec<usize> = frames.iter().filter_map(|f| d.page_of_item(*f)).collect();
    let others = d.spreads.iter().flat_map(|sp| sp.items.iter()).filter(|i| !frames.contains(&i.id)).filter_map(|i| d.page_of_item(i.id)).collect();
    (mine, others)
}

#[test]
fn a_table_of_contents_never_lands_over_the_manuscript() {
    let (mut s, body) = manuscript_from_page_one(120);
    let body_len = s.doc().unwrap().doc.story(designcraft_doc::StoryId(body)).unwrap().len();
    let body_text = toc_text(&s, body);
    let before = pages(&s);
    let r = s.execute("toc.generate", &json!({"entries": [{"style": "Heading 1"}], "page": 1})).unwrap();
    assert_eq!(r["pageInserted"], json!(true), "{r}");
    let toc = r["story"].as_u64().unwrap();
    let (toc_pages, others) = pages_of(&s, toc);
    assert!(toc_pages.len() > 1 && toc_pages.contains(&0), "the contents start on the new first page: {toc_pages:?}");
    assert!(toc_pages.iter().all(|p| !others.contains(p)), "a contents page also holds other content: {toc_pages:?} vs {others:?}");
    // Nothing of the manuscript was lost or reordered, and nothing overset anywhere.
    assert_eq!(toc_text(&s, body), body_text);
    assert_eq!(s.doc().unwrap().doc.story(designcraft_doc::StoryId(body)).unwrap().len(), body_len);
    assert!(pages(&s) > before);
    let d = &s.doc().unwrap().doc;
    for sid in [toc, body] {
        assert!(designcraft_compose::compose_story(d, designcraft_doc::StoryId(sid), &Default::default()).overset_at.is_none());
    }
    // Page numbers listed are those the headings are on now, behind the contents.
    let listed = s.execute("toc.entries", &json!({"entries": [{"style": "Heading 1"}]})).unwrap();
    let first = listed.as_array().unwrap()[0]["page"].as_str().unwrap().parse::<usize>().unwrap();
    assert_eq!(first, toc_pages.len() + 1, "the first heading is on the page after the contents");
    let text = toc_text(&s, toc);
    assert!(text.lines().nth(1).unwrap().ends_with(&first.to_string()), "{text:?}");

    // Generated again, or updated, the same frames and pages are used.
    let (n, frames) = (pages(&s), s.doc().unwrap().doc.story(designcraft_doc::StoryId(toc)).unwrap().frames.len());
    for _ in 0..2 {
        let r = s.execute("toc.generate", &json!({"entries": [{"style": "Heading 1"}], "page": 1})).unwrap();
        assert_eq!(r["pageInserted"], json!(false), "{r}");
        assert_eq!(r["story"].as_u64().unwrap(), toc);
        s.execute("toc.update", &json!({})).unwrap();
        assert_eq!(pages(&s), n, "repeating adds pages");
        assert_eq!(s.doc().unwrap().doc.story(designcraft_doc::StoryId(toc)).unwrap().frames.len(), frames);
        assert_eq!(s.doc().unwrap().doc.tocs.len(), 1);
    }
}

#[test]
fn a_chosen_rect_over_content_is_refused_and_a_free_page_is_used_as_it_is() {
    let (mut s, _) = manuscript_from_page_one(10);
    let before = (pages(&s), s.doc().unwrap().doc.tocs.len());
    let e = s.execute("toc.generate", &json!({"entries": [{"style": "Heading 1"}], "page": 1, "rect": [40, 40, 300, 400]})).unwrap_err().to_string();
    assert!(e.contains("lies over content") && e.contains("page 1"), "{e}");
    assert_eq!((pages(&s), s.doc().unwrap().doc.tocs.len()), before, "a refused command changes nothing");
    // An empty page is used without inserting one.
    s.execute("layout.pages.insert", &json!({"count": 1})).unwrap();
    let last = pages(&s);
    let r = s.execute("toc.generate", &json!({"entries": [{"style": "Heading 1"}], "page": last})).unwrap();
    assert_eq!(r["pageInserted"], json!(false), "{r}");
}

#[test]
fn an_index_never_lands_over_the_manuscript_either() {
    let mut s = Session::new();
    s.execute("file.new", &json!({"pages": 1, "facingPages": false, "width": 400, "height": 500, "margins": 36})).unwrap();
    let r = s.execute("frame.create", &json!({"rect": [40, 40, 360, 460], "content": "text", "text": "word ".repeat(50)})).unwrap();
    let frame = designcraft_doc::ItemId(r["id"].as_u64().unwrap());
    let story = s.doc().unwrap().doc.item(frame).unwrap().text_frame().unwrap().story;
    s.execute("text.select", &json!({"story": story.0, "anchor": 0, "focus": 0})).unwrap();
    s.execute("index.addReference", &json!({"topic": "Topic"})).unwrap();
    let r = s.execute("index.generate", &json!({"page": 1})).unwrap();
    assert_eq!(r["pageInserted"], json!(true), "{r}");
    let (index_pages, others) = pages_of(&s, r["story"].as_u64().unwrap());
    assert!(index_pages.iter().all(|p| !others.contains(p)), "{index_pages:?} vs {others:?}");
    assert_eq!(pages(&s), 2);
    let r = s.execute("index.generate", &json!({"page": 1})).unwrap();
    assert_eq!(r["pageInserted"], json!(false), "regenerating reuses the index frame: {r}");
    assert_eq!(pages(&s), 2);
}
