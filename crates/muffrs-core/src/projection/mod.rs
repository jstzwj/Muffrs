//! Bidirectional source/render projection helpers — mirrors `G:\github\Muffin\src\projection\`.

use crate::document::MarkdownDocument;

/// 1-based line and column in the raw Markdown source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LineCol {
    pub line: usize,
    pub column: usize,
}

/// Converts a UTF-8 byte offset in `source` to 1-based line and character column.
pub fn line_col_from_offset(source: &str, byte_offset: usize) -> LineCol {
    let clamped = clamp_to_char_boundary(source, byte_offset);
    let prefix = &source[..clamped];
    let line = prefix.bytes().filter(|&b| b == b'\n').count() + 1;
    let last_nl = prefix.rfind('\n').map_or(0, |idx| idx + 1);
    let column = prefix[last_nl..].chars().count() + 1;
    LineCol { line, column }
}

/// Converts a 1-based `(line, column)` back to a UTF-8 byte offset.
pub fn offset_from_line_col(source: &str, line: usize, column: usize) -> usize {
    let target_line = line.max(1);
    let target_col = column.max(1);
    let mut offset = 0usize;

    for (cur_line, segment) in (1usize..).zip(source.split_inclusive('\n')) {
        if cur_line == target_line {
            let line_body = segment.trim_end_matches('\n');
            let col_bytes: usize = line_body
                .chars()
                .take(target_col.saturating_sub(1))
                .map(char::len_utf8)
                .sum();
            return offset + col_bytes;
        }
        offset += segment.len();
    }
    source.len()
}

/// Finds the top-level block index containing `byte_offset`.
pub fn block_index_at_offset(doc: &MarkdownDocument, byte_offset: usize) -> Option<usize> {
    doc.blocks
        .iter()
        .position(|b| byte_offset >= b.range.start && byte_offset <= b.range.end)
}

pub fn clamp_to_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_line_and_column() {
        let src = "first\n你好 world\nthird";
        let off = offset_from_line_col(src, 2, 3);
        let lc = line_col_from_offset(src, off);
        assert_eq!(lc, LineCol { line: 2, column: 3 });
    }
}
