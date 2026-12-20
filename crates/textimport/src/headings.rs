//! Chapter headings in a manuscript that carries no heading styles.
//!
//! Plain text, and Word files whose author typed "CHAPTER ONE" in Normal text, have no `Heading 1` paragraphs, so a
//! reader that looks only at styles sees one unbroken chapter. [`promote_plain_headings`] gives the paragraphs that
//! are plainly chapter or section titles the `Heading 1` style, so chapter recognition, the Book Structure list and
//! the theme's chapter style all work on them.
//!
//! It is deliberately narrow: a manuscript that already uses heading styles is never touched, and a paragraph is a
//! heading only when it is short, stands alone, and starts with a title word (Chapter, Part, Prologue, Appendix ...).
//! A body sentence that merely begins with such a word is not promoted.

use designcraft_doc::Story;

use crate::{Imported, ImportedStyle};

/// The style chapter headings are given: the name Word and the Markdown reader use for a top-level heading.
pub const CHAPTER_STYLE: &str = "Heading 1";

const NUMBER_WORDS: [&str; 30] = [
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
    "thirty",
    "forty",
    "fifty",
    "sixty",
    "seventy",
    "eighty",
    "ninety",
    "hundred",
    "first",
    "second",
];

/// Titles that stand alone as a whole paragraph.
const WHOLE: [&str; 17] = [
    "prologue",
    "epilogue",
    "preface",
    "foreword",
    "introduction",
    "afterword",
    "acknowledgments",
    "acknowledgements",
    "glossary",
    "bibliography",
    "dedication",
    "about the author",
    "author's note",
    "authors note",
    "index",
    "colophon",
    "interlude",
];

/// Whether the story uses heading styles of its own (`Heading 1`..`Heading 9`; a `Title` alone does not count).
fn has_heading_styles(story: &Story) -> bool {
    story.paras.iter().any(|p| {
        let key: String = p.style.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
        key.strip_prefix("heading").and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=9).contains(&n))
    })
}

fn is_roman(word: &str) -> bool {
    !word.is_empty() && word.len() <= 7 && word.chars().all(|c| matches!(c.to_ascii_lowercase(), 'i' | 'v' | 'x' | 'l' | 'c' | 'd' | 'm'))
}

fn is_number(word: &str) -> bool {
    let w = word.trim_matches(|c: char| !c.is_alphanumeric());
    let lower = w.to_lowercase();
    (!w.is_empty() && w.chars().all(|c| c.is_ascii_digit()))
        || is_roman(&lower)
        || NUMBER_WORDS.contains(&lower.as_str())
        || (lower.contains('-') && lower.split('-').all(|p| NUMBER_WORDS.contains(&p)))
}

/// Whether `text` (one paragraph, without its line break) is a chapter or section title.
pub fn is_plain_heading(text: &str) -> bool {
    let t = text.trim().trim_matches(['*', '_', '#', '=', '-', '~', '\u{2014}', '\u{2013}']).trim();
    if t.is_empty() || t.chars().count() > 80 || t.contains('\n') {
        return false;
    }
    let lower = t.to_lowercase();
    let bare = lower.trim_end_matches([':', '.', '!']);
    if WHOLE.contains(&bare) {
        return true;
    }
    let mut words = t.split_whitespace();
    let Some(first) = words.next() else { return false };
    let first = first.to_lowercase();
    match first.as_str() {
        "chapter" | "part" | "book" | "section" | "act" => {
            let Some(number) = words.next() else { return false };
            if !is_number(number) {
                return false;
            }
            // `Chapter 4`, `Chapter 4: The Road`, `Chapter Four - The Road`; but not `Chapter 4 shows that ...`.
            let after: String = t.split_whitespace().skip(2).collect::<Vec<_>>().join(" ");
            let had_separator = number.ends_with([':', '.', '-']) || after.starts_with([':', '.', '-', '\u{2013}', '\u{2014}']);
            let rest = after.trim_start_matches([':', '.', '-', '\u{2013}', '\u{2014}', ' ']);
            rest.is_empty() || had_separator || (rest.split_whitespace().count() <= 8 && !rest.ends_with(['.', ',', ';', '?']))
        }
        "appendix" => {
            let Some(label) = words.next() else { return true };
            let label = label.trim_matches(|c: char| !c.is_alphanumeric());
            !label.is_empty()
                && (label.chars().count() <= 2 || is_number(label))
                && t.split_whitespace().count() <= 10
                && !t.ends_with(['.', ',', ';'])
        }
        _ => false,
    }
}

/// Gives the paragraphs of `imp` that are plainly chapter or section titles the [`CHAPTER_STYLE`] style, when the
/// manuscript has no heading styles of its own. Returns how many it promoted (0 when it left everything alone).
pub fn promote_plain_headings(imp: &mut Imported) -> usize {
    if has_heading_styles(&imp.story) {
        return 0;
    }
    let ranges = imp.story.para_ranges();
    let mut chosen = Vec::new();
    for (i, range) in ranges.iter().enumerate() {
        let Some(p) = imp.story.paras.get(i) else { break };
        if p.table.is_some() {
            continue;
        }
        let text = imp.story.text.get(range.clone()).unwrap_or("");
        if is_plain_heading(text) {
            chosen.push(i);
        }
    }
    for &i in &chosen {
        if let Some(p) = imp.story.paras.get_mut(i) {
            p.style = CHAPTER_STYLE.into();
        }
    }
    if !chosen.is_empty() && !imp.para_styles.iter().any(|s| s.name == CHAPTER_STYLE) {
        imp.para_styles.push(ImportedStyle { name: CHAPTER_STYLE.into(), based_on: None, para: Default::default(), chars: Default::default() });
    }
    chosen.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_are_recognised_in_the_forms_authors_type_them() {
        for t in [
            "Chapter 1",
            "CHAPTER ONE",
            "Chapter Twelve: The Long Road",
            "Chapter 7 - Trade",
            "Part II",
            "PROLOGUE",
            "Epilogue",
            "Appendix A",
            "Appendix B: Tables",
            "**Chapter 3**",
            "Chapter Twenty-One",
            "Introduction",
        ] {
            assert!(is_plain_heading(t), "{t}");
        }
    }

    #[test]
    fn body_sentences_that_start_with_a_title_word_are_not_headings() {
        for t in [
            "Chapter 3 explains how the guild taxes trade.",
            "Part of the problem is that no one wrote it down.",
            "The introduction was short.",
            "Appendix tables are listed at the end of this book and referred to throughout.",
            "Chapter and verse.",
            "",
        ] {
            assert!(!is_plain_heading(t), "{t:?}");
        }
    }

    #[test]
    fn an_unstyled_manuscript_gets_its_chapters_and_a_styled_one_is_left_alone() {
        let mut plain = crate::plain("Title page\n\nChapter 1\n\nIt was dark.\n\nCHAPTER TWO\n\nIt was light.\n\nAppendix A\n\nNotes.");
        assert_eq!(promote_plain_headings(&mut plain), 3);
        assert_eq!(plain.story.paras.iter().filter(|p| p.style == CHAPTER_STYLE).count(), 3);
        assert!(plain.para_styles.iter().any(|s| s.name == CHAPTER_STYLE), "the style the paragraphs name exists");

        let mut styled = crate::plain("Chapter 1\n\nText.");
        styled.story.paras[0].style = "Heading 2".into();
        assert_eq!(promote_plain_headings(&mut styled), 0, "a manuscript with heading styles keeps its own structure");
        assert_eq!(styled.story.paras[0].style, "Heading 2");
    }
}
