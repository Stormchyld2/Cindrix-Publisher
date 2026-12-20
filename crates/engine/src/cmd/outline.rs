//! `publication.scan` and `publication.segmentPreview`: recognising a manuscript's structure before it is assembled.
//!
//! A complete manuscript is one file holding a title, front matter, chapters and appendices. Assembly must not treat
//! it as one chapter. The scan reads the file with the same importer assembly uses and splits it at its top
//! heading level (Word "Heading 1", Markdown `#`; one level lower when a single top heading is only the document
//! title). Each segment gets a role (front matter, chapter, back matter), a number when its title has one, and counts
//! of what it holds. Whatever the importer cannot keep is listed as a warning, never dropped silently.
//!
//! The same segmentation, found again in the placed story, is what lets assembly reorder or leave out whole chapters
//! (`publication.assemble` `order`) so the order shown to the author is the order of the book.

use std::path::{Path, PathBuf};

use designcraft_doc::Story;
use serde_json::{Value, json};

use super::{CommandSpec, always, bad, cmd, has_doc};
use crate::{Result, Session};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "publication.scan",
            "Recognise Manuscript Structure",
            ["File", "Publication"],
            None,
            "{files?: [paths], folder?: path, paths?: [file or folder paths, as dropped or picked]} → {files: [{path, name, kind, bytes, level, paragraphs, tables, words, segments: [{index, title, role: front|chapter|back, number?, paragraphs, tables, words}], warnings}], skipped: [{path, reason}]} reads manuscript files (Word .docx, Markdown .md, plain text, RTF) and recognises their chapters without changing anything; a folder lists its manuscript files in natural order",
            always,
            scan
        ),
        cmd!(
            query "publication.chapterPages",
            "Chapter Pages",
            ["File", "Publication"],
            None,
            "{titles: [heading text]} → {pages, chapters: [{title, page?}]} the page (1-based) each heading starts on in the assembled book, found in the book's own text; a heading that is not found has no page",
            has_doc,
            chapter_pages
        ),
        cmd!(
            query "publication.segmentPreview",
            "Preview Manuscript Chapter",
            ["File", "Publication"],
            None,
            "{path, segment?: index (default: the whole file), maxParagraphs?} → {title, paragraphs: [{style, level?, text, table?: {rows, columns, cells: [[text]]}}], truncated} the manuscript's own text for one recognised chapter, for review before assembly",
            always,
            preview
        ),
    ]
}

/// Heading level of an imported style name: `Heading 1`, `Heading1`, `heading_2`. `Title` is 0.
pub(crate) fn heading_level(style: &str) -> Option<u8> {
    let key: String = style.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    if key == "title" {
        return Some(0);
    }
    key.strip_prefix("heading").and_then(|n| n.parse::<u8>().ok()).filter(|n| (1..=9).contains(n))
}

/// One recognised part of a manuscript: a byte range of the story's text and what it is.
#[derive(Clone, Debug)]
pub(crate) struct Seg {
    pub start: usize,
    pub end: usize,
    pub first_para: usize,
    pub paras: usize,
    pub title: String,
    pub preamble: bool,
}

/// The heading level chapters start at: 1, unless the only top heading is the document's title (it comes first and
/// lower headings follow), then the next level down.
pub(crate) fn chapter_level(story: &Story) -> u8 {
    let levels: Vec<(usize, u8)> =
        story.paras.iter().enumerate().filter_map(|(i, p)| heading_level(&p.style).filter(|l| *l >= 1).map(|l| (i, l))).collect();
    let Some(min) = levels.iter().map(|(_, l)| *l).min() else { return 1 };
    let at_top: Vec<usize> = levels.iter().filter(|(_, l)| *l == min).map(|(i, _)| *i).collect();
    if at_top.len() == 1 && at_top[0] < 3 && levels.iter().any(|(_, l)| *l == min + 1) {
        return min + 1;
    }
    min
}

/// Split `range` of the story's text at the paragraphs `boundary` accepts. Text before the first boundary is a
/// preamble segment (front matter such as a title block).
pub(crate) fn segments_in(story: &Story, range: std::ops::Range<usize>, boundary: &dyn Fn(&str) -> bool) -> Vec<Seg> {
    let paras = story.para_ranges();
    let inside: Vec<usize> =
        (0..paras.len()).filter(|i| paras[*i].start >= range.start && paras[*i].start < range.end.max(range.start + 1)).collect();
    let Some(&first) = inside.first() else { return Vec::new() };
    let mut cuts: Vec<usize> = inside.iter().copied().filter(|i| story.paras.get(*i).is_some_and(|p| boundary(&p.style))).collect();
    let mut out = Vec::new();
    let text_of = |i: usize| story.text.get(paras[i].clone()).unwrap_or("").trim().to_string();
    if cuts.first() != Some(&first) {
        let stop = cuts.first().copied().unwrap_or(first + inside.len());
        let title = (first..stop).map(text_of).find(|t| !t.is_empty()).unwrap_or_default();
        out.push((first, stop, title, true));
    }
    cuts.push(first + inside.len());
    for w in cuts.windows(2) {
        out.push((w[0], w[1], text_of(w[0]), false));
    }
    out.into_iter()
        .map(|(a, b, title, preamble)| {
            let start = paras[a].start.max(range.start);
            let end = if b >= paras.len() { story.text.len() } else { paras[b].start }.min(range.end.max(start));
            Seg { start, end, first_para: a, paras: b - a, title, preamble }
        })
        .collect()
}

/// Front matter, chapter or back matter, and the number in a title such as `Chapter 12: Trade`.
pub(crate) fn role_of(title: &str, preamble: bool, seen_chapter: bool) -> (&'static str, Option<u32>) {
    let t = title.trim().to_lowercase();
    let number = |rest: &str| rest.trim_start().chars().take_while(char::is_ascii_digit).collect::<String>().parse::<u32>().ok();
    if preamble {
        return ("front", None);
    }
    if let Some(rest) = t.strip_prefix("chapter ").or_else(|| t.strip_prefix("part ")) {
        return ("chapter", number(rest));
    }
    const BACK: [&str; 11] = [
        "appendix",
        "glossary",
        "index",
        "bibliography",
        "references",
        "afterword",
        "colophon",
        "about the author",
        "credits",
        "endnotes",
        "acknowledg",
    ];
    if seen_chapter && BACK.iter().any(|b| t.starts_with(b)) {
        return ("back", None);
    }
    if t.starts_with("appendix") {
        return ("back", None);
    }
    if !seen_chapter {
        return ("front", None);
    }
    ("chapter", number(&t))
}

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

fn kind_of(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("docx") => "Word",
        Some("md" | "markdown") => "Markdown",
        Some("rtf") => "RTF",
        Some("txt") => "Text",
        _ => "Text",
    }
}

fn supported(path: &Path) -> bool {
    matches!(path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref(), Some("docx" | "md" | "markdown" | "rtf" | "txt"))
}

/// Natural order: `Chapter 2` before `Chapter 10`.
fn natural_key(name: &str) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    let mut digits = String::new();
    let mut text = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_ascii_digit() {
            if !text.is_empty() {
                out.push((0, std::mem::take(&mut text)));
            }
            digits.push(c);
        } else {
            if !digits.is_empty() {
                out.push((digits.parse().unwrap_or(0), String::new()));
                digits.clear();
            }
            text.push(c);
        }
    }
    if !digits.is_empty() {
        out.push((digits.parse().unwrap_or(0), String::new()));
    }
    if !text.is_empty() {
        out.push((0, text));
    }
    out
}

fn folder_files(dir: &Path, depth: usize, found: &mut Vec<PathBuf>, skipped: &mut Vec<Value>) {
    let Ok(entries) = crate::io::read_dir(dir) else {
        skipped.push(json!({"path": dir.to_string_lossy(), "reason": "the folder could not be read"}));
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    paths.sort_by_key(|p| natural_key(&p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
    for p in paths {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if name.starts_with('.') || name.starts_with("~$") {
            continue;
        }
        if crate::io::is_dir(&p) {
            if depth < 3 {
                folder_files(&p, depth + 1, found, skipped);
            }
        } else if supported(&p) {
            found.push(p);
        } else {
            skipped.push(json!({"path": p.to_string_lossy(), "reason": "not a manuscript format (Word .docx, Markdown .md, plain text or RTF)"}));
        }
    }
}

/// What the importer cannot keep, found by looking inside the file as well as at the importer's own report.
fn feature_warnings(path: &Path, bytes: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    match kind_of(path) {
        "Markdown" => {
            let text = String::from_utf8_lossy(bytes);
            let mermaid = text.lines().filter(|l| l.trim_start().starts_with("```mermaid")).count();
            if mermaid > 0 {
                out.push(format!("{mermaid} Mermaid diagram(s) are kept as code text, not drawn."));
            }
            let images = text.matches("![").count();
            if images > 0 {
                out.push(format!("{images} Markdown image reference(s) are not imported; place the pictures in Design."));
            }
        }
        "Word" => {
            out.extend(designcraft_textimport::word_losses(bytes));
        }
        _ => {}
    }
    out
}

pub(crate) struct Scanned {
    pub story: Story,
    pub warnings: Vec<String>,
    pub level: u8,
    pub segs: Vec<Seg>,
}

pub(crate) fn scan_bytes(path: &Path, bytes: &[u8]) -> std::result::Result<Scanned, String> {
    let imported = designcraft_textimport::import(&path.to_string_lossy(), bytes).map_err(|e| e.to_string())?;
    let mut warnings = imported.warnings.clone();
    for w in feature_warnings(path, bytes) {
        if !warnings.contains(&w) {
            warnings.push(w);
        }
    }
    let mut imported = imported;
    // A manuscript with no heading styles still has chapters: "CHAPTER ONE", "Prologue", "Appendix A".
    designcraft_textimport::headings::promote_plain_headings(&mut imported);
    let story = imported.story;
    let level = chapter_level(&story);
    let segs = segments_in(&story, 0..story.text.len(), &|style| heading_level(style) == Some(level));
    Ok(Scanned { story, warnings, level, segs })
}

fn seg_json(story: &Story, segs: &[Seg]) -> Vec<Value> {
    let mut seen_chapter = false;
    segs.iter()
        .enumerate()
        .map(|(i, g)| {
            let (role, number) = role_of(&g.title, g.preamble, seen_chapter);
            seen_chapter |= role == "chapter";
            let tables = story.paras[g.first_para..(g.first_para + g.paras).min(story.paras.len())].iter().filter(|p| p.table.is_some()).count();
            let mut v = json!({"index": i, "title": g.title, "role": role, "paragraphs": g.paras, "tables": tables, "words": words(story.text.get(g.start..g.end).unwrap_or(""))});
            if let Some(n) = number {
                v["number"] = json!(n);
            }
            v
        })
        .collect()
}

fn scan(_s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "publication.scan";
    let mut files: Vec<PathBuf> =
        p.get("files").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(PathBuf::from).collect()).unwrap_or_default();
    let mut skipped: Vec<Value> = Vec::new();
    if let Some(dir) = p.get("folder").and_then(Value::as_str) {
        if !crate::io::is_dir(dir) {
            return Err(bad(ID, format!("{dir} is not a folder")));
        }
        folder_files(Path::new(dir), 0, &mut files, &mut skipped);
    }
    for any in p.get("paths").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
        if crate::io::is_dir(any) {
            folder_files(Path::new(any), 0, &mut files, &mut skipped);
        } else {
            files.push(PathBuf::from(any));
        }
    }
    if files.is_empty() && skipped.is_empty() {
        return Err(bad(ID, "give `files` or a `folder` that holds manuscript files"));
    }
    let mut out = Vec::new();
    for f in files {
        let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if !supported(&f) {
            skipped.push(json!({"path": f.to_string_lossy(), "reason": "not a manuscript format (Word .docx, Markdown .md, plain text or RTF)"}));
            continue;
        }
        let bytes = match crate::io::read(&f) {
            Ok(b) => b,
            Err(e) => {
                skipped.push(json!({"path": f.to_string_lossy(), "reason": format!("could not be read: {e}")}));
                continue;
            }
        };
        match scan_bytes(&f, &bytes) {
            Ok(sc) => {
                let tables = sc.story.paras.iter().filter(|p| p.table.is_some()).count();
                out.push(json!({
                    "path": f.to_string_lossy(), "name": name, "kind": kind_of(&f), "bytes": bytes.len(), "level": sc.level,
                    "paragraphs": sc.story.paras.len(), "tables": tables, "words": words(&sc.story.text),
                    "segments": seg_json(&sc.story, &sc.segs), "warnings": sc.warnings,
                }));
            }
            Err(e) => skipped.push(json!({"path": f.to_string_lossy(), "reason": format!("could not be read as a manuscript: {e}")})),
        }
    }
    Ok(json!({"files": out, "skipped": skipped}))
}

fn chapter_pages(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "publication.chapterPages";
    let titles: Vec<String> = p
        .get("titles")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .ok_or_else(|| bad(ID, "`titles` is required"))?;
    let d = &s.doc()?.doc;
    let rec = d.manuscript.as_ref().ok_or_else(|| bad(ID, "this document was not assembled from manuscript files"))?;
    let sid = designcraft_doc::StoryId(rec.story);
    let st = d.story(sid).ok_or_else(|| bad(ID, "the book's story is gone"))?;
    let cs = designcraft_compose::compose_story(d, sid, &designcraft_compose::ComposeOptions::default());
    let ranges = st.para_ranges();
    let mut from = 0usize;
    let mut out = Vec::new();
    for t in &titles {
        let want = t.trim();
        let hit = (from..ranges.len()).find(|i| !want.is_empty() && st.text.get(ranges[*i].clone()).is_some_and(|x| x.trim() == want));
        let page = hit.and_then(|i| {
            from = i;
            let (fi, ..) = designcraft_compose::caret(&cs, ranges[i].start)?;
            let frame = cs.frames.get(fi)?.frame;
            d.page_of_item(frame).map(|a| a + 1)
        });
        let mut v = json!({"title": t});
        if let Some(pg) = page {
            v["page"] = json!(pg);
        }
        out.push(v);
    }
    Ok(json!({"pages": d.pages().count(), "chapters": out}))
}

fn preview(_s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "publication.segmentPreview";
    let path = p.get("path").and_then(Value::as_str).ok_or_else(|| bad(ID, "`path` is required"))?;
    let bytes = crate::io::read(path).map_err(|e| bad(ID, format!("{path}: {e}")))?;
    let sc = scan_bytes(Path::new(path), &bytes).map_err(|e| bad(ID, e))?;
    let max = p.get("maxParagraphs").and_then(Value::as_u64).unwrap_or(1500) as usize;
    let (title, first, count) = match p.get("segment").and_then(Value::as_u64) {
        Some(i) => {
            let g = sc.segs.get(i as usize).ok_or_else(|| bad(ID, format!("segment {i} does not exist; the file has {}", sc.segs.len())))?;
            (g.title.clone(), g.first_para, g.paras)
        }
        None => (Path::new(path).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), 0, sc.story.paras.len()),
    };
    let ranges = sc.story.para_ranges();
    let mut paragraphs = Vec::new();
    let end = (first + count).min(sc.story.paras.len());
    for (pf, range) in sc.story.paras[first.min(end)..end].iter().zip(&ranges[first.min(end)..]) {
        if paragraphs.len() >= max {
            break;
        }
        let text = sc.story.text.get(range.clone()).unwrap_or("");
        let table = pf.table.and_then(|id| sc.story.tables.get(&id)).map(|t| {
            let cols = t.columns.len().max(1);
            let cells: Vec<Vec<String>> =
                t.cells.chunks(cols).take(14).map(|row| row.iter().map(|c| c.text.text.trim().to_string()).collect()).collect();
            json!({"rows": t.rows.len(), "columns": t.columns.len(), "cells": cells})
        });
        let mut v = json!({"style": pf.style, "text": text.chars().filter(|c| !('\u{E000}'..='\u{E1FF}').contains(c)).collect::<String>()});
        if let Some(l) = heading_level(&pf.style) {
            v["level"] = json!(l);
        }
        if let Some(t) = table {
            v["table"] = t;
        }
        paragraphs.push(v);
    }
    let truncated = count > paragraphs.len();
    Ok(json!({"title": title, "paragraphs": paragraphs, "truncated": truncated}))
}

/// Puts the chapters of the file just placed at `begin..` of the book's story in the author's order, leaving out the
/// ones the author removed. Returns what was left out, for the warnings (nothing is dropped without being named).
pub(crate) fn apply_order(
    s: &mut Session,
    story: u64,
    begin: usize,
    file: &Path,
    order: &[usize],
    style_map: &std::collections::BTreeMap<String, String>,
) -> Result<Vec<String>> {
    const ID: &str = "publication.assemble";
    let bytes = crate::io::read(file).map_err(|e| bad(ID, format!("{}: {e}", file.display())))?;
    let sc = scan_bytes(file, &bytes).map_err(|e| bad(ID, format!("{}: {e}", file.display())))?;
    let n = sc.segs.len();
    let mut seen = vec![false; n];
    if order.is_empty() {
        return Err(bad(ID, format!("{}: the chapter list is empty; remove the file from the book instead", file.display())));
    }
    for &i in order {
        if i >= n || std::mem::replace(&mut seen[i], true) {
            return Err(bad(ID, format!("{}: `order` must list each chapter number once, 0 to {}", file.display(), n.saturating_sub(1))));
        }
    }
    if order.iter().copied().eq(0..n) {
        return Ok(Vec::new());
    }
    let key = format!("Heading {}", sc.level);
    let boundary = style_map.get(&key).cloned().unwrap_or(key);
    s.edit(|d, _sel| {
        let st = d.story_mut(designcraft_doc::StoryId(story)).ok_or_else(|| bad(ID, "the book's story is gone"))?;
        let end = st.text.len();
        let segs = segments_in(st, begin..end, &|x| x == boundary);
        if segs.len() != n {
            return Err(bad(
                ID,
                format!(
                    "{}: its {n} chapters were found as {} in the book, so the order could not be applied and nothing was built",
                    file.display(),
                    segs.len()
                ),
            ));
        }
        let pieces: Vec<Story> = order.iter().map(|&i| st.extract(segs[i].start..segs[i].end)).collect();
        st.delete(begin..end);
        let last = pieces.len() - 1;
        for (k, piece) in pieces.iter().enumerate() {
            let at = st.text.len();
            let p0 = st.para_at(at);
            let blank = st.para_ranges().get(p0).is_some_and(|r| r.is_empty());
            st.insert_story(at, piece);
            if blank && let (Some(first), Some(pf)) = (piece.paras.first(), st.paras.get_mut(p0)) {
                *pf = designcraft_doc::ParaFormat { table: pf.table, ..first.clone() };
            }
            if k < last && !st.text.ends_with('\n') {
                let l = st.text.len();
                st.insert(l, "\n");
            }
        }
        Ok(())
    })?;
    let left_out: Vec<&str> = (0..n).filter(|i| !order.contains(i)).map(|i| sc.segs[i].title.as_str()).collect();
    Ok(if left_out.is_empty() {
        Vec::new()
    } else {
        vec![format!("{}: left out of the book at your request: {}", file.display(), left_out.join("; "))]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_read_from_either_naming() {
        assert_eq!(heading_level("Heading 2"), Some(2));
        assert_eq!(heading_level("Heading1"), Some(1));
        assert_eq!(heading_level("Title"), Some(0));
        assert_eq!(heading_level("Body"), None);
    }

    #[test]
    fn roles_follow_the_title() {
        assert_eq!(role_of("Chapter 12: Trade", false, true), ("chapter", Some(12)));
        assert_eq!(role_of("Appendix A: Catalogue", false, true), ("back", None));
        assert_eq!(role_of("THE TITLE", false, false), ("front", None));
        assert_eq!(role_of("Anything", true, false), ("front", None));
        assert_eq!(role_of("Prologue", false, true), ("chapter", None));
    }

    #[test]
    fn natural_order_puts_2_before_10() {
        assert!(natural_key("ch2.md") < natural_key("ch10.md"));
    }
}
