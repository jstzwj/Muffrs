//! Text and block editing operations — mirrors `G:\github\Muffin\src\edit\`.

use crate::document::{AlertKind, FrontMatterFormat};

/// Applies a heading level (1..=6) or plain paragraph (0) to the line containing `byte_offset`.
pub fn set_line_heading(source: &str, byte_offset: usize, level: u8) -> (String, usize) {
    let (line_start, line_end) = line_bounds(source, byte_offset);
    let line = &source[line_start..line_end];
    let stripped = strip_heading_prefix(line);
    let replacement = if level == 0 {
        stripped.to_string()
    } else {
        let hashes = "#".repeat(usize::from(level.clamp(1, 6)));
        format!("{hashes} {stripped}")
    };

    let mut out = String::with_capacity(source.len() + 8);
    out.push_str(&source[..line_start]);
    out.push_str(&replacement);
    out.push_str(&source[line_end..]);
    let new_cursor = line_start + replacement.len();
    (out, new_cursor)
}

/// Toggles a line prefix such as `> `, `- `, `1. `, or `- [ ] `.
pub fn toggle_line_prefix(source: &str, byte_offset: usize, prefix: &str) -> (String, usize) {
    let (line_start, line_end) = line_bounds(source, byte_offset);
    let line = &source[line_start..line_end];
    let replacement = if let Some(rest) = line.strip_prefix(prefix) {
        rest.to_string()
    } else {
        format!("{prefix}{line}")
    };

    let mut out = String::with_capacity(source.len() + prefix.len());
    out.push_str(&source[..line_start]);
    out.push_str(&replacement);
    out.push_str(&source[line_end..]);
    let new_cursor = line_start + replacement.len();
    (out, new_cursor)
}

/// Wraps a selected range (or inserts a placeholder at cursor) with inline Markdown delimiters.
pub fn wrap_inline(
    source: &str,
    start: usize,
    end: usize,
    left: &str,
    right: &str,
    placeholder: &str,
) -> (String, usize) {
    let start = start.min(source.len());
    let end = end.min(source.len()).max(start);
    let selected = &source[start..end];
    let inner = if selected.is_empty() {
        placeholder
    } else {
        selected
    };

    let mut out = String::with_capacity(source.len() + left.len() + right.len() + inner.len());
    out.push_str(&source[..start]);
    out.push_str(left);
    out.push_str(inner);
    out.push_str(right);
    out.push_str(&source[end..]);
    let new_cursor = start + left.len() + inner.len();
    (out, new_cursor)
}

/// Inserts a block snippet cleanly on its own paragraph boundary.
pub fn insert_block(source: &str, byte_offset: usize, snippet: &str) -> (String, usize) {
    let pos = byte_offset.min(source.len());
    let needs_leading_nl = pos > 0 && !source[..pos].ends_with("\n\n");
    let prefix = if pos == 0 {
        ""
    } else if source[..pos].ends_with('\n') && needs_leading_nl {
        "\n"
    } else if needs_leading_nl {
        "\n\n"
    } else {
        ""
    };
    let suffix = if source[pos..].starts_with('\n') {
        "\n"
    } else {
        "\n\n"
    };

    let mut out = String::with_capacity(source.len() + snippet.len() + 4);
    out.push_str(&source[..pos]);
    out.push_str(prefix);
    out.push_str(snippet);
    out.push_str(suffix);
    out.push_str(&source[pos..]);
    let new_cursor = pos + prefix.len() + snippet.len();
    (out, new_cursor)
}

/// Moves the current line up or down by one line.
pub fn move_line(source: &str, byte_offset: usize, up: bool) -> (String, usize) {
    let mut lines: Vec<&str> = source.split('\n').collect();
    if lines.len() < 2 {
        return (source.to_string(), byte_offset);
    }

    let mut acc = 0usize;
    let mut cur_idx = 0usize;
    for (idx, line) in lines.iter().enumerate() {
        let end = acc + line.len();
        if byte_offset <= end || idx + 1 == lines.len() {
            cur_idx = idx;
            break;
        }
        acc = end + 1;
    }

    let target_idx = if up {
        if cur_idx == 0 {
            return (source.to_string(), byte_offset);
        }
        cur_idx - 1
    } else {
        if cur_idx + 1 >= lines.len() {
            return (source.to_string(), byte_offset);
        }
        cur_idx + 1
    };

    lines.swap(cur_idx, target_idx);
    let new_source = lines.join("\n");
    let mut new_offset = 0usize;
    for line in lines.iter().take(target_idx) {
        new_offset += line.len() + 1;
    }
    (new_source, new_offset)
}

/// Toggles a GFM task checkbox (`[ ]` <-> `[x]`) inside a source range.
pub fn toggle_task_checkbox(source: &str, range_start: usize, range_end: usize) -> Option<String> {
    let start = range_start.min(source.len());
    let end = range_end.min(source.len()).max(start);
    let slice = &source[start..end];
    if let Some(rel) = slice.find("[ ]") {
        let mut out = source.to_string();
        let abs = start + rel;
        out.replace_range(abs..abs + 3, "[x]");
        return Some(out);
    }
    if let Some(rel) = slice.find("[x]").or_else(|| slice.find("[X]")) {
        let mut out = source.to_string();
        let abs = start + rel;
        out.replace_range(abs..abs + 3, "[ ]");
        return Some(out);
    }
    None
}

pub fn alert_snippet(kind: AlertKind) -> String {
    let tag = match kind {
        AlertKind::None | AlertKind::Note => "NOTE",
        AlertKind::Tip => "TIP",
        AlertKind::Important => "IMPORTANT",
        AlertKind::Warning => "WARNING",
        AlertKind::Caution => "CAUTION",
    };
    format!("> [!{tag}]\n> ")
}

pub fn front_matter_snippet(format: FrontMatterFormat) -> &'static str {
    match format {
        FrontMatterFormat::None | FrontMatterFormat::Yaml => "---\ntitle: \n---\n\n",
        FrontMatterFormat::Toml => "+++\ntitle = \"\"\n+++\n\n",
        FrontMatterFormat::Json => ";;;\n{\n  \"title\": \"\"\n}\n;;;\n\n",
    }
}

pub fn table_snippet(rows: usize, cols: usize, column_prefix: &str) -> String {
    let cols = cols.max(1);
    let rows = rows.max(1);
    let mut out = String::new();
    out.push('|');
    for c in 1..=cols {
        out.push_str(&format!(" {column_prefix} {c} |"));
    }
    out.push('\n');
    out.push('|');
    for _ in 0..cols {
        out.push_str(" --- |");
    }
    for _ in 0..rows {
        out.push('\n');
        out.push('|');
        for _ in 0..cols {
            out.push_str("     |");
        }
    }
    out
}

fn line_bounds(source: &str, byte_offset: usize) -> (usize, usize) {
    let pos = byte_offset.min(source.len());
    let start = source[..pos].rfind('\n').map_or(0, |i| i + 1);
    let end = source[pos..]
        .find('\n')
        .map_or(source.len(), |rel| pos + rel);
    (start, end)
}

fn strip_heading_prefix(line: &str) -> &str {
    let trimmed = line.trim_start_matches('#');
    if trimmed.len() < line.len() && trimmed.starts_with(' ') {
        trimmed.trim_start_matches(' ')
    } else {
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heading_and_task_toggle_work() {
        let (md, _) = set_line_heading("Hello", 2, 2);
        assert_eq!(md, "## Hello");
        let (md2, _) = set_line_heading(&md, 4, 0);
        assert_eq!(md2, "Hello");

        let toggled = toggle_task_checkbox("- [ ] Buy milk\n", 0, 14).unwrap();
        assert_eq!(toggled, "- [x] Buy milk\n");
    }

    #[test]
    fn move_line_swaps_adjacent_lines() {
        let (moved, _) = move_line("a\nb\nc", 2, true);
        assert_eq!(moved, "b\na\nc");
    }

    #[test]
    fn table_snippet_uses_localized_column_prefix() {
        let table = table_snippet(1, 2, "Spalte");
        assert!(table.starts_with("| Spalte 1 | Spalte 2 |"));
        assert!(table.contains("| --- | --- |"));
    }
}
