//! `publication.manuscript` and `publication.revise`: bringing a revised manuscript into an assembled book.
//!
//! The book is one native document, and the author keeps designing it: restyling, adding artwork, editing a table,
//! fixing a sentence. A revised manuscript file must not undo that. Assembly records each chapter's file and a
//! fingerprint of the chapter as assembled (`designcraft_doc::manuscript`). Revising compares:
//!
//! * a chapter the author never touched and whose file changed is replaced from the new file;
//! * a chapter the author did touch and whose file changed is a **conflict**: it is reported and left exactly as it
//!   is (the author can overwrite it deliberately with `overwrite`, which is one undoable step);
//! * a chapter the author touched whose file did not change is kept;
//! * a file that is new is appended as a new chapter.
//!
//! Nothing outside a replaced chapter's own text changes, so frames, pages, artwork placed on pages, masters and
//! styles stay as the author left them. If anything fails part way, the document is put back as it was.

use std::path::Path;

use designcraft_doc::manuscript::{ManuscriptChapter, chapter_signature, fingerprint};
use designcraft_doc::{Document, StoryId};
use serde_json::{Value, json};

use super::{CommandSpec, bad, cmd, has_doc};
use crate::{Result, Session};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "publication.manuscript",
            "Manuscript Status",
            ["File", "Publication"],
            None,
            "{} → {assembled, chapters: [{index, source, title, state: unchanged|sourceChanged|manualEdits|manualEditsAndSourceChanged|sourceMissing|notFound}]} what the book was assembled from and which chapters differ from it now",
            has_doc,
            status
        ),
        cmd!(
            "publication.revise",
            "Update from Manuscripts…",
            ["File", "Publication"],
            None,
            "{files?: [manuscript paths] (default: the files the book was assembled from; files not yet in the book are added as new chapters at the end), overwrite?: [paths] (chapters with manual work to replace anyway), dryRun?} → {updated, conflicts, kept, added, chapters: [{index, source, title, state: updated|conflict|keptManualEdits|unchanged|added|sourceMissing|notFound|notInList, detail?}], pagesBefore, pagesAfter, warnings} brings revised manuscript files into the book without overwriting manual work: a chapter edited since assembly whose file also changed is reported as a conflict and left as it is",
            has_doc,
            revise
        ),
    ]
}

struct Located {
    start: usize,
    end: usize,
    edited: bool,
}

fn find_head(text: &str, head: &str, from: usize) -> Option<usize> {
    if head.is_empty() {
        return None;
    }
    let from = (from..=text.len()).find(|i| text.is_char_boundary(*i))?;
    text[from..].match_indices(head).map(|(i, _)| i + from).find(|p| *p == 0 || text.as_bytes()[*p - 1] == b'\n')
}

/// Where each recorded chapter is in the story now, and whether it still is what assembly made.
fn locate(d: &Document, story: StoryId, chapters: &[ManuscriptChapter]) -> Vec<std::result::Result<Located, String>> {
    let mut out = Vec::new();
    let Some(st) = d.story(story) else { return chapters.iter().map(|_| Err("the book's story is gone".to_string())).collect() };
    let text = &st.text;
    let mut pos = Some(0usize);
    let mut last_known = 0usize;
    for (i, ch) in chapters.iter().enumerate() {
        let start = match pos {
            Some(p) => Some(p),
            None => find_head(text, &ch.head, last_known),
        };
        let Some(start) = start else {
            out.push(Err("could not find where this chapter starts: its heading was changed or removed".to_string()));
            pos = None;
            continue;
        };
        last_known = start;
        let cand = start + ch.len;
        if cand <= text.len() && text.is_char_boundary(cand) && chapter_signature(st, start..cand) == ch.sig {
            out.push(Ok(Located { start, end: cand, edited: false }));
            pos = Some(cand);
            continue;
        }
        let end = match chapters.get(i + 1) {
            None => Some(text.len()),
            Some(next) => find_head(text, &next.head, start + 1),
        };
        match end {
            Some(end) => {
                out.push(Ok(Located { start, end, edited: true }));
                pos = Some(end);
            }
            None => {
                out.push(Err("this chapter was edited and the next one cannot be found, so its extent is unknown".to_string()));
                pos = None;
            }
        }
    }
    out
}

fn file_hash(path: &str) -> Option<u64> {
    crate::io::read(Path::new(path)).ok().map(|b| fingerprint(&b))
}

fn status(s: &mut Session, _p: &Value) -> Result<Value> {
    let d = &s.doc()?.doc;
    let Some(rec) = &d.manuscript else { return Ok(json!({"assembled": false, "chapters": []})) };
    let found = locate(d, StoryId(rec.story), &rec.chapters);
    let chapters: Vec<Value> = rec
        .chapters
        .iter()
        .zip(&found)
        .enumerate()
        .map(|(i, (ch, f))| {
            let src = file_hash(&ch.source);
            let state = match (f, src) {
                (Err(_), _) => "notFound",
                (_, None) => "sourceMissing",
                (Ok(l), Some(h)) => match (l.edited, h != ch.source_hash) {
                    (false, false) => "unchanged",
                    (false, true) => "sourceChanged",
                    (true, false) => "manualEdits",
                    (true, true) => "manualEditsAndSourceChanged",
                },
            };
            json!({"index": i, "source": ch.source, "title": ch.head, "state": state})
        })
        .collect();
    Ok(json!({"assembled": true, "chapters": chapters}))
}

fn story_len(s: &Session, story: u64) -> usize {
    s.doc().ok().and_then(|st| st.doc.story(StoryId(story)).map(|x| x.text.len())).unwrap_or(0)
}

/// Replace `range` of the book's story by the file, or put the file at its end. Returns the chapter's new extent.
fn place_chapter(s: &mut Session, story: u64, range: Option<(usize, usize)>, path: &str, style_map: &Value, tables_before: &mut Vec<u64>) -> Result<(usize, usize)> {
    // A line break the chapter owns when other text follows it: the new text goes into an empty paragraph of its own,
    // so the next chapter's first paragraph keeps its own style (pasting into the middle of a paragraph would hand it
    // the pasted text's last paragraph format) and the new first paragraph takes the imported style.
    let mut closer = 0usize;
    let start = match range {
        Some((a, b)) => {
            let total = story_len(s, story);
            s.execute("text.select", &json!({"story": story, "anchor": a, "focus": b}))?;
            s.execute("text.delete", &json!({}))?;
            if b < total {
                s.execute("text.select", &json!({"story": story, "anchor": a, "focus": a}))?;
                s.execute("text.insert", &json!({"text": "\n", "raw": true}))?;
                closer = 1;
            }
            a
        }
        None => {
            let mut end = story_len(s, story);
            let open = s.doc()?.doc.story(StoryId(story)).is_some_and(|st| !st.text.is_empty() && !st.text.ends_with('\n'));
            s.execute("text.select", &json!({"story": story, "anchor": end, "focus": end}))?;
            if open {
                s.execute("text.insert", &json!({"text": "\n"}))?;
                end += 1;
            }
            end
        }
    };
    s.execute("text.select", &json!({"story": story, "anchor": start, "focus": start}))?;
    *tables_before = s.doc()?.doc.story(StoryId(story)).map(|st| st.tables.keys().copied().collect()).unwrap_or_default();
    let before = story_len(s, story);
    s.execute("file.place", &json!({"path": path, "styleMap": style_map, "styleConflicts": "useExisting"}))?;
    let inserted = story_len(s, story).saturating_sub(before);
    if inserted == 0 {
        return Err(bad("publication.revise", format!("{path} added no text; nothing was changed")));
    }
    Ok((start, start + inserted + closer))
}

/// Tables new in the chapter are set as assembly sets them: across the columns when too wide, header rows repeating.
fn set_new_tables(s: &mut Session, story: u64, before: &[u64]) -> Result<()> {
    let Some(rec) = s.doc()?.doc.manuscript.clone() else { return Ok(()) };
    let fresh: Vec<(u64, bool)> = s
        .doc()?
        .doc
        .story(StoryId(story))
        .map(|st| st.tables.iter().filter(|(id, _)| !before.contains(id)).map(|(id, t)| (*id, rec.span_tables && rec.column_width > 0.0 && !t.columns_fit_words(rec.column_width))).collect())
        .unwrap_or_default();
    for (id, wide) in fresh {
        if wide {
            s.execute("table.options", &json!({"story": story, "table": id, "placement": {"kind": "spanColumns"}}))?;
        }
        s.execute("table.options", &json!({"story": story, "table": id, "repeatHeader": rec.repeat_header}))?;
    }
    Ok(())
}

fn revise(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "publication.revise";
    let rec = s.doc()?.doc.manuscript.clone().ok_or_else(|| bad(ID, "this document was not assembled from manuscript files, so there is nothing to update from"))?;
    let strings = |k: &str| -> Option<Vec<String>> { p.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()) };
    let files = strings("files");
    let overwrite = strings("overwrite").unwrap_or_default();
    let dry = p.get("dryRun").and_then(Value::as_bool).unwrap_or(false);
    let in_list = |src: &str| files.as_ref().is_none_or(|f| f.iter().any(|x| x == src));
    let new_files: Vec<String> = files.iter().flatten().filter(|f| !rec.chapters.iter().any(|c| &c.source == *f)).cloned().collect();
    let missing: Vec<&String> = new_files.iter().filter(|f| !crate::io::is_file(f)).collect();
    if !missing.is_empty() {
        return Err(bad(ID, format!("manuscript files not found, nothing was changed: {}", missing.iter().map(|m| m.as_str()).collect::<Vec<_>>().join(", "))));
    }
    let story = rec.story;
    let backup = s.doc()?.doc.clone();
    let pages_before = backup.spreads.iter().map(|sp| sp.pages.len()).sum::<usize>();
    let found = locate(&backup, StoryId(story), &rec.chapters);

    // Decide each chapter before touching anything.
    #[derive(PartialEq)]
    enum Act {
        None,
        Replace,
    }
    let mut report: Vec<Value> = Vec::new();
    let mut plan: Vec<(usize, Act)> = Vec::new();
    for (i, (ch, f)) in rec.chapters.iter().zip(&found).enumerate() {
        let row = |state: &str, detail: &str| json!({"index": i, "source": ch.source, "title": ch.head, "state": state, "detail": detail});
        if !in_list(&ch.source) {
            report.push(row("notInList", "not in the file list; left as it is"));
            plan.push((i, Act::None));
            continue;
        }
        let Some(h) = file_hash(&ch.source) else {
            report.push(row("sourceMissing", "the manuscript file cannot be read; the chapter is left as it is"));
            plan.push((i, Act::None));
            continue;
        };
        let changed = h != ch.source_hash;
        match f {
            Err(why) => {
                report.push(row(if changed { "conflict" } else { "notFound" }, why));
                plan.push((i, Act::None));
            }
            Ok(l) => match (l.edited, changed) {
                (false, false) => {
                    report.push(row("unchanged", ""));
                    plan.push((i, Act::None));
                }
                (true, false) => {
                    report.push(row("keptManualEdits", "edited in the book; the manuscript file has not changed"));
                    plan.push((i, Act::None));
                }
                (false, true) => {
                    report.push(row("updated", "replaced from the revised file"));
                    plan.push((i, Act::Replace));
                }
                (true, true) if overwrite.iter().any(|o| o == &ch.source) => {
                    report.push(row("updated", "replaced from the revised file, overwriting manual work as asked (undo restores it)"));
                    plan.push((i, Act::Replace));
                }
                (true, true) => {
                    report.push(row("conflict", "edited in the book and changed in the manuscript file: left as it is; pass overwrite to replace it"));
                    plan.push((i, Act::None));
                }
            },
        }
    }
    let n_updated = plan.iter().filter(|(_, a)| *a == Act::Replace).count();
    let n_conflicts = report.iter().filter(|r| r["state"] == "conflict").count();
    let n_kept = report.iter().filter(|r| r["state"] == "keptManualEdits").count();
    let base = rec.chapters.len();
    for (k, f) in new_files.iter().enumerate() {
        report.push(json!({"index": base + k, "source": f, "title": Path::new(f).file_stem().map(|n| n.to_string_lossy()).unwrap_or_default(), "state": "added", "detail": "a new chapter at the end of the book"}));
    }
    let summary = |report: Vec<Value>, pages_after: usize, warnings: Vec<String>| {
        json!({"updated": n_updated, "conflicts": n_conflicts, "kept": n_kept, "added": new_files.len(), "chapters": report,
               "pagesBefore": pages_before, "pagesAfter": pages_after, "dryRun": dry, "warnings": warnings})
    };
    if dry || (n_updated == 0 && new_files.is_empty()) {
        return Ok(summary(report, pages_before, vec![]));
    }

    let style_map = json!(rec.style_map);
    let mut new_rec = rec.clone();
    let mut warnings = Vec::new();
    let mut closed_last: Vec<usize> = Vec::new();
    let result = (|| -> Result<()> {
        // Last chapter first, so the positions of the earlier ones stay valid.
        for (i, act) in plan.iter().rev() {
            if *act != Act::Replace {
                continue;
            }
            let Some(Ok(l)) = found.get(*i) else { continue };
            let src = rec.chapters[*i].source.clone();
            let mut before = Vec::new();
            let (a, b) = place_chapter(s, story, Some((l.start, l.end)), &src, &style_map, &mut before)?;
            set_new_tables(s, story, &before)?;
            let sty = s.doc()?.doc.story(StoryId(story)).cloned().ok_or_else(|| bad(ID, "the book's story is gone"))?;
            new_rec.chapters[*i] = ManuscriptChapter {
                source: src.clone(),
                source_hash: file_hash(&src).unwrap_or(0),
                head: sty.text.get(a..b).and_then(|t| t.lines().next()).unwrap_or("").chars().take(200).collect(),
                len: b - a,
                sig: 0,
            };
        }
        for f in &new_files {
            let mut before = Vec::new();
            let was = story_len(s, story);
            let (a, b) = place_chapter(s, story, None, f, &style_map, &mut before)?;
            if a > was
                && let Some(prev) = new_rec.chapters.last_mut()
            {
                // The line break that closed the book's last chapter belongs to that chapter.
                prev.len += 1;
                let n = new_rec.chapters.len() - 1;
                let untouched = n >= base || matches!(found.get(n), Some(Ok(l)) if !l.edited) || plan.iter().any(|(i, a)| *i == n && *a == Act::Replace);
                if untouched {
                    closed_last.push(n);
                }
            }
            set_new_tables(s, story, &before)?;
            let sty = s.doc()?.doc.story(StoryId(story)).cloned().ok_or_else(|| bad(ID, "the book's story is gone"))?;
            new_rec.chapters.push(ManuscriptChapter {
                source: f.clone(),
                source_hash: file_hash(f).unwrap_or(0),
                head: sty.text.get(a..b).and_then(|t| t.lines().next()).unwrap_or("").chars().take(200).collect(),
                len: b - a,
                sig: 0,
            });
        }
        let r = s.execute("text.repaginate", &json!({"story": story}))?;
        if r.get("overset").and_then(Value::as_bool) == Some(true) {
            warnings.push("some text did not fit even after adding pages".to_string());
        }
        Ok(())
    })();
    if let Err(e) = result {
        let _ = s.edit(|d, _| {
            *d = (*backup).clone();
            Ok(())
        });
        return Err(bad(ID, format!("{e}; the book was put back as it was")));
    }
    // Fingerprints of the replaced chapters are taken now that their tables are set; the others keep theirs.
    let replaced: Vec<usize> = plan.iter().filter(|(_, a)| *a == Act::Replace).map(|(i, _)| *i).chain(base..base + new_files.len()).chain(closed_last.iter().copied()).collect();
    let now = {
        let d = &s.doc()?.doc;
        let at = locate(d, StoryId(story), &new_rec.chapters);
        let sty = d.story(StoryId(story)).ok_or_else(|| bad(ID, "the book's story is gone"))?;
        replaced.iter().filter_map(|i| at.get(*i).and_then(|l| l.as_ref().ok()).map(|l| (*i, chapter_signature(sty, l.start..l.end)))).collect::<Vec<_>>()
    };
    for (i, sig) in now {
        new_rec.chapters[i].sig = sig;
    }
    s.edit(|d, _| {
        d.manuscript = Some(new_rec);
        Ok(())
    })?;
    if !s.doc()?.doc.tocs.is_empty()
        && let Err(e) = s.execute("toc.update", &json!({}))
    {
        warnings.push(format!("the table of contents was not refreshed: {e}"));
    }
    if s.doc()?.doc.index.is_some()
        && let Err(e) = s.execute("index.update", &json!({}))
    {
        warnings.push(format!("the index was not refreshed: {e}"));
    }
    let pages_after = s.doc()?.doc.spreads.iter().map(|sp| sp.pages.len()).sum::<usize>();
    Ok(summary(report, pages_after, warnings))
}
