//! Search query normalization and match model. Pure logic only.

use unicode_normalization::UnicodeNormalization;

/// Normalize a search query or document text for comparison:
/// case-fold, strip diacritics (NFD + drop combining marks), collapse
/// whitespace runs to single spaces and trim.
pub fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_space = false;
    for ch in text.nfd().flat_map(|s| s.chars()) {
        // Drop Unicode combining marks (diacritics after NFD decomposition).
        if is_combining_mark(ch) {
            continue;
        }
        if ch.is_whitespace() {
            in_space = true;
            continue;
        }
        if in_space && !out.is_empty() {
            out.push(' ');
        }
        in_space = false;
        for lower in ch.to_lowercase() {
            out.push(lower);
        }
    }
    out
}

fn is_combining_mark(ch: char) -> bool {
    // Combining Diacritical Marks block + general combining category check.
    matches!(ch as u32, 0x0300..=0x036F) || ch.is_ascii() == false && is_general_cm(ch)
}

fn is_general_cm(ch: char) -> bool {
    // Cheap approximation covering the common combining ranges used in
   // European/Vietnamese text; full Unicode property tables would need a
    // heavier dependency (unicode-general-category).
    matches!(ch as u32, 0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF)
}

/// A single search hit: which page, and the character range within that page's
/// extracted text. Quad rectangles for highlighting are resolved later by the
/// infrastructure layer (pdfium gives coordinates there).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextHit {
    /// 0-based page index.
    pub page_index: usize,
    /// Byte offset of the match start in the normalized page text.
    pub byte_start: usize,
    /// Byte offset just past the match end.
    pub byte_end: usize,
}

/// Find all occurrences of `needle` (already normalized) in `haystack`
/// (already normalized). Returns hits with byte ranges into the *normalized*
/// haystack; callers mapping back to raw text must keep an index map or use
/// char-boundary-safe offsets.
pub fn find_all(haystack: &str, needle: &str) -> Vec<TextHit> {
    if needle.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    let mut start = 0;
    while let Some(rel) = haystack[start..].find(needle) {
        let byte_start = start + rel;
        hits.push(TextHit {
            page_index: usize::MAX, // filled by caller per page
            byte_start,
            byte_end: byte_start + needle.len(),
        });
        start = byte_start.saturating_add(needle.len().max(1));
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_is_case_and_diacritic_insensitive() {
        assert_eq!(normalize("ÉCOLE"), normalize("école"));
        assert_eq!(normalize("HÔPÊTRE"), normalize("hopetre"));
        assert_eq!(normalize("  A   B  "), normalize("a b"));
    }

    #[test]
    fn normalize_handles_vietnamese_and_turkish() {
        // Vietnamese: ệ -> e after NFD + mark strip
        assert_eq!(normalize("tiếng Việt"), normalize("tieng viet"));
        // Turkish dotted I lowercases to i (not ı) under to_lowercase
        assert_eq!(normalize("İSTANBUL").contains('i'), true);
    }

    #[test]
    fn find_all_locates_every_occurrence() {
        let hay = normalize("the quick brown fox jumps over the lazy dog");
        let needle = normalize("the");
        let hits = find_all(&hay, &needle);
        assert_eq!(hits.len(), 2);
        assert_eq!(hay.as_bytes()[hits[0].byte_start] as char, 't');
        // second hit is the later "the"
        assert!(hits[1].byte_start > hits[0].byte_end);
    }

    #[test]
    fn find_all_empty_needle_yields_nothing() {
        assert!(find_all("anything", "").is_empty());
    }

    #[test]
    fn normalize_of_accented_query_matches_plain_text() {
        let hay = normalize("café au lait");
        let needle = normalize("CAFE");
        assert!(!find_all(&hay, &needle).is_empty());
    }
}