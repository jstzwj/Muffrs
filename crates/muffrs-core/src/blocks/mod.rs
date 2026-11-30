//! Per-block runtime helpers — mirrors `G:\github\Muffin\src\blocks\`.

use crate::document::{BlockType, MarkdownNode};

/// Supported languages for code fence syntax autocomplete (mirrors Muffin's tree-sitter list).
pub const KNOWN_CODE_LANGUAGES: &[&str] = &[
    "rust",
    "cpp",
    "c",
    "python",
    "javascript",
    "typescript",
    "json",
    "yaml",
    "toml",
    "html",
    "css",
    "bash",
    "powershell",
    "sql",
    "go",
    "java",
    "kotlin",
    "swift",
    "markdown",
    "mermaid",
    "latex",
    "xml",
    "diff",
];

/// Extracts a 2D cell grid from a `BlockType::Table` AST node.
pub fn extract_table_rows(table: &MarkdownNode) -> Vec<(bool, Vec<String>)> {
    if table.kind != BlockType::Table {
        return Vec::new();
    }
    table
        .children
        .iter()
        .filter(|child| child.kind == BlockType::TableRow)
        .map(|row| {
            let cells = row
                .children
                .iter()
                .filter(|c| c.kind == BlockType::TableCell)
                .map(|c| c.plain_text().trim().to_string())
                .collect();
            (row.is_header_row, cells)
        })
        .collect()
}
