//! Unicode grapheme and word segmentation — mirrors `G:\github\Muffin\src\unicode\`.

use unicode_segmentation::UnicodeSegmentation;

/// Returns the previous grapheme boundary before `byte_offset`.
pub fn prev_grapheme_boundary(text: &str, byte_offset: usize) -> usize {
    let clamped = byte_offset.min(text.len());
    text[..clamped]
        .grapheme_indices(true)
        .next_back()
        .map_or(0, |(idx, _)| idx)
}

/// Returns the next grapheme boundary after `byte_offset`.
pub fn next_grapheme_boundary(text: &str, byte_offset: usize) -> usize {
    let clamped = byte_offset.min(text.len());
    text[clamped..]
        .grapheme_indices(true)
        .next()
        .map_or(text.len(), |(_, g)| clamped + g.len())
}

/// Returns the `(start, end)` byte range of the word at `byte_offset`.
pub fn word_bounds_at(text: &str, byte_offset: usize) -> (usize, usize) {
    let clamped = byte_offset.min(text.len());
    for (idx, word) in text.split_word_bound_indices() {
        let end = idx + word.len();
        if clamped >= idx && clamped <= end {
            return (idx, end);
        }
    }
    (clamped, clamped)
}
