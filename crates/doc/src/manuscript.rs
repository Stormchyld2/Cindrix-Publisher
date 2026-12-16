//! The record of what a publication was assembled from.
//!
//! Assembling a book from manuscript files places each file's text as a chapter of one story. The record keeps, for
//! every chapter, the file it came from, a fingerprint of that file, and a fingerprint of the chapter as it stood
//! when assembly finished (its text, formatting, tables and anchored artwork). A later revision compares the
//! fingerprints to tell a chapter the author has not touched (safe to replace from the revised file) from one that
//! has manual work in it (reported, never overwritten silently).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manuscript {
    /// The story the chapters were placed in.
    pub story: u64,
    pub chapters: Vec<ManuscriptChapter>,
    /// The style map the files were imported with (kept so a revised file is imported the same way).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub style_map: BTreeMap<String, String>,
    /// Tables too wide for a column are set across the columns, as at assembly.
    #[serde(default)]
    pub span_tables: bool,
    /// Width of one text column on the first page, in points (for deciding which tables span).
    #[serde(default)]
    pub column_width: f64,
    #[serde(default)]
    pub repeat_header: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManuscriptChapter {
    /// The manuscript file the chapter was imported from.
    pub source: String,
    /// Fingerprint of the file's bytes when it was imported.
    pub source_hash: u64,
    /// The chapter's first line, used to find where it starts after other chapters were edited.
    pub head: String,
    /// The chapter's length in the story (bytes of text, its closing line break included).
    pub len: usize,
    /// Fingerprint of the chapter as assembled: text, formatting, tables, anchored objects, notes.
    pub sig: u64,
}

/// FNV-1a: stable across runs and Rust versions (a saved fingerprint must still match after the file is reopened).
pub fn fingerprint(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Fingerprint of `range` of `story` as a chapter: its text, paragraph and character formatting, tables, notes,
/// cross-references and the objects anchored in it. Frames, ids and edit counters are left out, so threading the
/// story into more frames or composing it never changes a fingerprint, while any edit to the chapter does.
pub fn chapter_signature(story: &crate::Story, range: std::ops::Range<usize>) -> u64 {
    let mut slice = story.extract(range);
    slice.id = crate::StoryId(0);
    slice.rev = 0;
    slice.frames.clear();
    slice.link = None;
    slice.file_link = None;
    fingerprint(serde_json::to_string(&slice).unwrap_or_default().as_bytes())
}
