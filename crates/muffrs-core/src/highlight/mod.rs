//! Lightweight, GUI-independent Markdown syntax highlighting runs for the source editor.
//!
//! The highlighter mirrors the block/inline structure used by Muffin's tree-sitter query set:
//! headings, quotes, list/task markers, fenced code, front matter, emphasis, links, inline
//! code/math, HTML, and extended markers (`==highlight==`, `~~strike~~`).
//!
//! It deliberately produces a flat, non-overlapping list of byte ranges so a GUI can render it
//! directly with any text layout engine.

use std::ops::Range;

/// Combined visual attributes of a highlighted Markdown run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MarkdownStyle {
    pub heading: Option<u8>,
    pub bold: bool,
    pub italic: bool,
    pub strikethrough: bool,
    pub highlight: bool,
    pub code: bool,
    pub link: bool,
    pub quote: bool,
    pub list_marker: bool,
    pub math: bool,
    pub html: bool,
    pub front_matter: bool,
    pub fence: bool,
}

impl MarkdownStyle {
    fn with_heading(mut self, level: u8) -> Self {
        self.heading = Some(level);
        self
    }
}

/// A contiguous run of source text sharing one visual style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyledSpan {
    pub range: Range<usize>,
    pub style: MarkdownStyle,
}

/// Highlights an entire Markdown document, returning non-overlapping styled byte ranges.
pub fn highlight_markdown(source: &str) -> Vec<StyledSpan> {
    let mut spans = Vec::new();
    let mut offset = 0usize;
    let mut fence: Option<String> = None;
    let mut front_matter: Option<&'static str> = None;
    let mut first_line = true;

    for line in source.split_inclusive('\n') {
        let line_start = offset;
        offset += line.len();
        let content = line.trim_end_matches(['\r', '\n']);
        let content_end = line_start + content.len();

        if front_matter.is_none()
            && fence.is_none()
            && first_line
            && matches!(content.trim(), "---" | "+++" | ";;;")
        {
            front_matter = Some(match content.trim() {
                "---" => "---",
                "+++" => "+++",
                _ => ";;;",
            });
            push_span(
                &mut spans,
                line_start..offset,
                MarkdownStyle {
                    front_matter: true,
                    ..Default::default()
                },
            );
            first_line = false;
            continue;
        }
        if let Some(delim) = front_matter {
            push_span(
                &mut spans,
                line_start..offset,
                MarkdownStyle {
                    front_matter: true,
                    ..Default::default()
                },
            );
            if content.trim() == delim {
                front_matter = None;
            }
            first_line = false;
            continue;
        }

        if let Some(marker) = &fence {
            let base = MarkdownStyle {
                fence: true,
                code: true,
                ..Default::default()
            };
            push_span(&mut spans, line_start..offset, base);
            let trimmed = content.trim_start();
            if trimmed.starts_with(marker.as_str())
                && trimmed.chars().all(|c| {
                    c == marker.chars().next().unwrap_or('`') || c == ' ' || c == '\t' || c == '\r'
                })
            {
                fence = None;
            }
            first_line = false;
            continue;
        }

        if let Some(open) = fence_start(content) {
            fence = Some(open);
            push_span(
                &mut spans,
                line_start..offset,
                MarkdownStyle {
                    fence: true,
                    code: true,
                    ..Default::default()
                },
            );
            first_line = false;
            continue;
        }

        let base = MarkdownStyle::default();
        let (prefix_len, mut prefix_style) = block_prefix(content);
        if let Some(level) = heading_level(content) {
            prefix_style = base.with_heading(level);
            push_span(&mut spans, line_start..offset, prefix_style);
            first_line = false;
            continue;
        }
        if is_thematic_break(content) {
            push_span(
                &mut spans,
                line_start..offset,
                MarkdownStyle {
                    quote: true,
                    ..Default::default()
                },
            );
            first_line = false;
            continue;
        }

        if prefix_len > 0 {
            push_span(
                &mut spans,
                line_start..line_start + prefix_len,
                prefix_style,
            );
        }
        let inline_start = line_start + prefix_len;
        if inline_start < content_end {
            let mut inline_base = base;
            if prefix_style.quote {
                inline_base.quote = true;
            }
            inline_spans(
                &content[prefix_len..],
                inline_start,
                inline_base,
                &mut spans,
            );
        }
        // Preserve the newline byte so ranges stay contiguous.
        if content_end < offset {
            push_span(&mut spans, content_end..offset, base);
        }
        first_line = false;
    }

    spans
}

fn heading_level(line: &str) -> Option<u8> {
    let trimmed = line.trim_start();
    let hashes = trimmed.chars().take_while(|c| *c == '#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = &trimmed[hashes..];
    if rest.is_empty() || rest.starts_with(' ') || rest.starts_with('\t') {
        Some(hashes as u8)
    } else {
        None
    }
}

fn fence_start(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    if trimmed.len() - trimmed.trim_start_matches(' ').len() > 3 {
        return None;
    }
    for marker in ['`', '~'] {
        let count = trimmed.chars().take_while(|c| *c == marker).count();
        if count >= 3 {
            return Some(marker.to_string().repeat(count));
        }
    }
    None
}

fn is_thematic_break(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.len() < 3 {
        return false;
    }
    let mut marker = None;
    let mut count = 0;
    for ch in trimmed.chars() {
        match ch {
            '-' | '*' | '_' if marker.is_none() || marker == Some(ch) => {
                marker = Some(ch);
                count += 1;
            }
            ' ' | '\t' => {}
            _ => return false,
        }
    }
    count >= 3
}

/// Returns the byte length and style of a block prefix (quote mark / list marker / task box).
fn block_prefix(line: &str) -> (usize, MarkdownStyle) {
    let mut len = 0usize;
    let bytes = line.as_bytes();
    while len < bytes.len() && matches!(bytes[len], b' ' | b'\t') {
        len += 1;
    }

    // Block quote prefix: one or more `>` markers.
    if line[len..].starts_with('>') {
        let mut i = len;
        while i < bytes.len() && bytes[i] == b'>' {
            i += 1;
            if i < bytes.len() && bytes[i] == b' ' {
                i += 1;
            }
        }
        return (
            i,
            MarkdownStyle {
                quote: true,
                ..Default::default()
            },
        );
    }

    let rest = &line[len..];
    let marker_len = if rest.starts_with("- ") || rest.starts_with("* ") || rest.starts_with("+ ") {
        2
    } else {
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        let terminator = rest[digits..].chars().next();
        if digits > 0
            && matches!(terminator, Some('.') | Some(')'))
            && rest[digits + 1..].starts_with(' ')
        {
            digits + 2
        } else {
            0
        }
    };

    if marker_len > 0 {
        let mut prefix_len = len + marker_len;
        // Task-list checkbox.
        if rest[marker_len..].starts_with("[ ]") || rest[marker_len..].starts_with("[x]") {
            prefix_len += 3;
        }
        return (
            prefix_len,
            MarkdownStyle {
                list_marker: true,
                ..Default::default()
            },
        );
    }

    (len, MarkdownStyle::default())
}

fn inline_spans(text: &str, base_offset: usize, base: MarkdownStyle, out: &mut Vec<StyledSpan>) {
    let mut style = base;
    let mut i = 0usize;
    let mut run_start = 0usize;

    while i < text.len() {
        let rest = &text[i..];

        if rest.starts_with('\\') && rest.chars().count() > 1 {
            i += 1 + rest[1..].chars().next().map_or(0, char::len_utf8);
            continue;
        }

        if let Some(token_len) = inline_code_len(rest) {
            flush_run(out, base_offset, run_start, i, style);
            push_span(
                out,
                base_offset + i..base_offset + i + token_len,
                MarkdownStyle {
                    code: true,
                    ..style
                },
            );
            i += token_len;
            run_start = i;
            continue;
        }

        if rest.starts_with("![")
            && let Some(len) = link_len(rest, true)
        {
            flush_run(out, base_offset, run_start, i, style);
            push_span(
                out,
                base_offset + i..base_offset + i + len,
                MarkdownStyle {
                    link: true,
                    ..style
                },
            );
            i += len;
            run_start = i;
            continue;
        }

        if rest.starts_with('[')
            && let Some(len) = link_len(rest, false)
        {
            flush_run(out, base_offset, run_start, i, style);
            push_span(
                out,
                base_offset + i..base_offset + i + len,
                MarkdownStyle {
                    link: true,
                    ..style
                },
            );
            i += len;
            run_start = i;
            continue;
        }

        if rest.starts_with('$')
            && let Some(end) = find_unescaped(&rest[1..], "$").map(|p| p + 1)
        {
            flush_run(out, base_offset, run_start, i, style);
            push_span(
                out,
                base_offset + i..base_offset + i + end + 1,
                MarkdownStyle {
                    math: true,
                    ..style
                },
            );
            i += end + 1;
            run_start = i;
            continue;
        }

        if rest.starts_with('<')
            && let Some(end) = rest.find('>')
        {
            flush_run(out, base_offset, run_start, i, style);
            push_span(
                out,
                base_offset + i..base_offset + i + end + 1,
                MarkdownStyle {
                    html: true,
                    ..style
                },
            );
            i += end + 1;
            run_start = i;
            continue;
        }

        if let Some((marker, len, toggle)) = emphasis_marker(rest) {
            let is_active = match marker {
                "**" | "__" => style.bold,
                "~~" => style.strikethrough,
                "==" => style.highlight,
                _ => style.italic,
            };
            let has_close = find_unescaped(&rest[len..], marker).is_some();
            if is_active || has_close {
                flush_run(out, base_offset, run_start, i, style);
                toggle(&mut style);
                push_span(out, base_offset + i..base_offset + i + len, style);
                i += len;
                run_start = i;
                continue;
            }
        }

        i += rest.chars().next().map_or(1, char::len_utf8);
    }
    flush_run(out, base_offset, run_start, text.len(), style);
}

fn inline_code_len(rest: &str) -> Option<usize> {
    if !rest.starts_with('`') {
        return None;
    }
    let ticks = rest.chars().take_while(|c| *c == '`').count();
    let closing = "`".repeat(ticks);
    let after = &rest[ticks..];
    let end = after.find(&closing)?;
    Some(ticks + end + ticks)
}

fn link_len(rest: &str, image: bool) -> Option<usize> {
    let open = if image { 2 } else { 1 };
    let close_bracket = rest[open..].find(']')? + open;
    let after = &rest[close_bracket + 1..];
    if !after.starts_with('(') {
        return None;
    }
    let close_paren = after.find(')')?;
    Some(close_bracket + 1 + close_paren + 1)
}

fn find_unescaped(haystack: &str, needle: &str) -> Option<usize> {
    let mut escaped = false;
    for (idx, ch) in haystack.char_indices() {
        if escaped {
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if haystack[idx..].starts_with(needle) {
            return Some(idx);
        }
    }
    None
}

type Toggle = fn(&mut MarkdownStyle);
fn emphasis_marker(rest: &str) -> Option<(&'static str, usize, Toggle)> {
    if rest.starts_with("**") || rest.starts_with("__") {
        let marker = &rest[..2];
        let marker: &'static str = if marker == "**" { "**" } else { "__" };
        Some((marker, 2, |s| s.bold = !s.bold))
    } else if rest.starts_with("~~") {
        Some(("~~", 2, |s| s.strikethrough = !s.strikethrough))
    } else if rest.starts_with("==") {
        Some(("==", 2, |s| s.highlight = !s.highlight))
    } else if rest.starts_with('*') {
        Some(("*", 1, |s| s.italic = !s.italic))
    } else if rest.starts_with('_') {
        Some(("_", 1, |s| s.italic = !s.italic))
    } else {
        None
    }
}

fn flush_run(
    out: &mut Vec<StyledSpan>,
    base_offset: usize,
    start: usize,
    end: usize,
    style: MarkdownStyle,
) {
    if end > start {
        push_span(out, base_offset + start..base_offset + end, style);
    }
}

fn push_span(out: &mut Vec<StyledSpan>, range: Range<usize>, style: MarkdownStyle) {
    if range.start >= range.end {
        return;
    }
    if let Some(last) = out.last_mut()
        && last.range.end == range.start
        && last.style == style
    {
        last.range.end = range.end;
        return;
    }
    out.push(StyledSpan { range, style });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn styled(source: &str, needle: &str) -> MarkdownStyle {
        let start = source.find(needle).expect("needle");
        let end = start + needle.len();
        highlight_markdown(source)
            .into_iter()
            .find(|span| span.range.start <= start && span.range.end >= end)
            .map_or_else(MarkdownStyle::default, |span| span.style)
    }

    #[test]
    fn highlights_headings_quotes_and_lists() {
        let source = "# Title\n> quoted\n- [x] done\n1. ordered\n";
        assert_eq!(styled(source, "Title").heading, Some(1));
        assert!(styled(source, "quoted").quote);
        assert!(styled(source, "[x]").list_marker);
        assert!(styled(source, "1.").list_marker);
    }

    #[test]
    fn highlights_inline_markup_but_not_inside_code() {
        let source = "Hello **bold** and `code **x**` [link](https://a.b) $x^2$\n";
        assert!(styled(source, "bold").bold);
        let code = styled(source, "code **x**");
        assert!(code.code);
        assert!(!code.bold);
        assert!(styled(source, "link").link);
        assert!(styled(source, "x^2").math);
    }

    #[test]
    fn fenced_code_and_front_matter_are_opaque() {
        let source = "---\ntitle: **x**\n---\n\n```rust\nlet x = \"# not heading\";\n```\n";
        assert!(styled(source, "title").front_matter);
        assert!(!styled(source, "title").bold);
        assert!(styled(source, "# not heading").fence);
        assert!(styled(source, "# not heading").heading.is_none());
    }

    #[test]
    fn ranges_are_ordered_and_cover_the_document() {
        let source = "# A\n\nText *em*\n\n> quote\n";
        let spans = highlight_markdown(source);
        let mut cursor = 0;
        for span in &spans {
            assert!(span.range.start >= cursor);
            cursor = span.range.end;
        }
        assert_eq!(cursor, source.len());
    }
}
