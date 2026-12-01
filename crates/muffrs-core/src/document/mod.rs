//! Document model, AST nodes, outline extraction, statistics, and document session.
//! Mirrors `G:\github\Muffin\src\document\`.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::io::{FileEncoding, LineEnding};
use crate::parser::{ParseOptions, parse_markdown};

/// Stable identifier for a block node within a parsed document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NodeId(pub u64);

/// Byte range in the UTF-8 Markdown source text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SourceRange {
    pub start: usize,
    pub end: usize,
}

impl SourceRange {
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub const fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    pub const fn is_empty(&self) -> bool {
        self.start >= self.end
    }
}

/// Block-level AST node kinds — 1:1 with `muffin::BlockType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlockType {
    Document,
    Paragraph,
    Heading,
    BlockQuote,
    List,
    ListItem,
    ThematicBreak,
    FrontMatter,
    CodeFence,
    HtmlBlock,
    MathBlock,
    Table,
    TableRow,
    TableCell,
    FootnoteDefinition,
    LinkDefinition,
    Unknown,
}

/// Front matter serialization format — 1:1 with `muffin::FrontMatterFormat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum FrontMatterFormat {
    #[default]
    None,
    Yaml,
    Toml,
    Json,
}

/// Inline-level AST node kinds — 1:1 with `muffin::InlineType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InlineType {
    Text,
    Emphasis,
    Strong,
    Code,
    Link,
    Image,
    HtmlInline,
    SoftBreak,
    LineBreak,
    Strikethrough,
    TaskMarker,
    InlineMath,
    Highlight,
    Subscript,
    Superscript,
    FootnoteReference,
    Unknown,
}

/// Ordered vs unordered list — 1:1 with `muffin::ListKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ListKind {
    #[default]
    None,
    Bullet,
    Ordered,
}

/// GitHub-style alert callouts — 1:1 with `muffin::AlertKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum AlertKind {
    #[default]
    None,
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

impl AlertKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Note => "Note",
            Self::Tip => "Tip",
            Self::Important => "Important",
            Self::Warning => "Warning",
            Self::Caution => "Caution",
        }
    }

    pub fn from_marker(marker: &str) -> Self {
        match marker.trim().to_ascii_uppercase().as_str() {
            "[!NOTE]" => Self::Note,
            "[!TIP]" => Self::Tip,
            "[!IMPORTANT]" => Self::Important,
            "[!WARNING]" => Self::Warning,
            "[!CAUTION]" => Self::Caution,
            _ => Self::None,
        }
    }
}

/// Display-math block delimiter kind — 1:1 with `muffin::MathDelimiter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum MathDelimiter {
    #[default]
    Dollar,
    Bracket,
}

/// Table column alignment — 1:1 with `muffin::TableAlignment`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum TableAlignment {
    #[default]
    None,
    Left,
    Center,
    Right,
}

/// Inline AST node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InlineNode {
    pub kind: InlineType,
    pub text: String,
    pub url: Option<String>,
    pub title: Option<String>,
    pub checked: Option<bool>,
    pub children: Vec<InlineNode>,
}

impl InlineNode {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            kind: InlineType::Text,
            text: text.into(),
            url: None,
            title: None,
            checked: None,
            children: Vec::new(),
        }
    }

    pub fn code(code: impl Into<String>) -> Self {
        Self {
            kind: InlineType::Code,
            text: code.into(),
            url: None,
            title: None,
            checked: None,
            children: Vec::new(),
        }
    }

    pub fn inline_math(tex: impl Into<String>) -> Self {
        Self {
            kind: InlineType::InlineMath,
            text: tex.into(),
            url: None,
            title: None,
            checked: None,
            children: Vec::new(),
        }
    }

    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        self.collect_plain_text(&mut out);
        out
    }

    fn collect_plain_text(&self, out: &mut String) {
        match self.kind {
            InlineType::SoftBreak => out.push(' '),
            InlineType::LineBreak => out.push('\n'),
            InlineType::TaskMarker => {}
            _ => {
                if !self.text.is_empty() {
                    out.push_str(&self.text);
                }
                for child in &self.children {
                    child.collect_plain_text(out);
                }
            }
        }
    }
}

/// Block-level AST node — mirrors `muffin::MarkdownNode`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkdownNode {
    pub id: NodeId,
    pub kind: BlockType,
    pub range: SourceRange,
    pub heading_level: u8,
    pub list_kind: ListKind,
    pub list_start: u64,
    pub task_checked: Option<bool>,
    pub alert_kind: AlertKind,
    pub front_matter_format: FrontMatterFormat,
    pub math_delimiter: MathDelimiter,
    pub code_language: String,
    pub literal: String,
    pub footnote_label: String,
    pub table_alignments: Vec<TableAlignment>,
    pub is_header_row: bool,
    pub inlines: Vec<InlineNode>,
    pub children: Vec<MarkdownNode>,
}

impl MarkdownNode {
    pub fn new(id: NodeId, kind: BlockType, range: SourceRange) -> Self {
        Self {
            id,
            kind,
            range,
            heading_level: 0,
            list_kind: ListKind::None,
            list_start: 1,
            task_checked: None,
            alert_kind: AlertKind::None,
            front_matter_format: FrontMatterFormat::None,
            math_delimiter: MathDelimiter::Dollar,
            code_language: String::new(),
            literal: String::new(),
            footnote_label: String::new(),
            table_alignments: Vec::new(),
            is_header_row: false,
            inlines: Vec::new(),
            children: Vec::new(),
        }
    }

    pub fn plain_text(&self) -> String {
        if !self.literal.is_empty() {
            return self.literal.clone();
        }
        let mut out = String::new();
        for inline in &self.inlines {
            out.push_str(&inline.plain_text());
        }
        for child in &self.children {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&child.plain_text());
        }
        out
    }

    pub fn is_mermaid_code_fence(&self) -> bool {
        self.kind == BlockType::CodeFence
            && self.code_language.trim().eq_ignore_ascii_case("mermaid")
    }
}

/// Heading entry in the sidebar document outline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutlineItem {
    pub node_id: NodeId,
    pub block_index: usize,
    pub level: u8,
    pub title: String,
    pub range: SourceRange,
}

/// Document statistics shown in the Muffin-style status bar & popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TextStats {
    pub words: usize,
    pub characters: usize,
    pub characters_no_spaces: usize,
    pub lines: usize,
    pub reading_minutes: usize,
}

impl TextStats {
    pub fn compute(text: &str) -> Self {
        let characters = text.chars().count();
        let characters_no_spaces = text.chars().filter(|c| !c.is_whitespace()).count();
        let lines = if text.is_empty() {
            1
        } else {
            text.lines().count().max(1)
        };
        let words = count_words(text);
        let reading_minutes = if words == 0 { 0 } else { words.div_ceil(220) };
        Self {
            words,
            characters,
            characters_no_spaces,
            lines,
            reading_minutes,
        }
    }
}

/// Counts Latin words and CJK ideographs cleanly (matching Muffin's multilingual word counter).
fn count_words(text: &str) -> usize {
    let mut count = 0usize;
    let mut in_word = false;
    for ch in text.chars() {
        if is_cjk(ch) {
            if in_word {
                in_word = false;
            }
            count += 1;
        } else if ch.is_alphanumeric() || ch == '\'' || ch == '-' {
            if !in_word {
                count += 1;
                in_word = true;
            }
        } else {
            in_word = false;
        }
    }
    count
}

fn is_cjk(ch: char) -> bool {
    matches!(
        ch as u32,
        0x4E00..=0x9FFF
            | 0x3400..=0x4DBF
            | 0x20000..=0x2A6DF
            | 0x3040..=0x30FF
            | 0xAC00..=0xD7AF
    )
}

/// Parsed Markdown document tree.
#[derive(Debug, Clone, Default)]
pub struct MarkdownDocument {
    pub blocks: Vec<MarkdownNode>,
    pub outline: Vec<OutlineItem>,
}

impl MarkdownDocument {
    pub fn rebuild_outline(&mut self) {
        self.outline.clear();
        for (idx, block) in self.blocks.iter().enumerate() {
            if block.kind == BlockType::Heading {
                let title = block.plain_text().trim().to_string();
                self.outline.push(OutlineItem {
                    node_id: block.id,
                    block_index: idx,
                    level: block.heading_level.clamp(1, 6),
                    title,
                    range: block.range,
                });
            }
        }
    }
}

/// Active document session owning raw Markdown source, parsed AST, undo/redo history, and file metadata.
/// Mirrors `muffin::DocumentSession`.
#[derive(Debug, Clone)]
pub struct DocumentSession {
    source: String,
    saved_source: String,
    document: MarkdownDocument,
    file_path: Option<PathBuf>,
    line_ending: LineEnding,
    encoding: FileEncoding,
    parse_options: ParseOptions,
    last_parse_duration: Duration,
    undo_stack: Vec<String>,
    redo_stack: Vec<String>,
    locked: bool,
    revision: u64,
    last_typing_at: Option<Instant>,
}

impl Default for DocumentSession {
    fn default() -> Self {
        Self::new_empty()
    }
}

impl DocumentSession {
    pub fn new_empty() -> Self {
        Self::from_markdown(String::new(), None)
    }

    pub fn from_markdown(source: String, file_path: Option<PathBuf>) -> Self {
        Self::from_markdown_with_encoding(source, file_path, FileEncoding::Utf8)
    }

    pub fn from_markdown_with_encoding(
        source: String,
        file_path: Option<PathBuf>,
        encoding: FileEncoding,
    ) -> Self {
        let line_ending = if source.contains("\r\n") {
            LineEnding::Crlf
        } else {
            LineEnding::Lf
        };
        let normalized = source.replace("\r\n", "\n");
        let parse_options = ParseOptions::default();
        let start = std::time::Instant::now();
        let document = parse_markdown(&normalized, &parse_options);
        let last_parse_duration = start.elapsed();

        Self {
            saved_source: normalized.clone(),
            source: normalized,
            document,
            file_path,
            line_ending,
            encoding,
            parse_options,
            last_parse_duration,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            locked: false,
            revision: 1,
            last_typing_at: None,
        }
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn document(&self) -> &MarkdownDocument {
        &self.document
    }

    pub fn file_path(&self) -> Option<&PathBuf> {
        self.file_path.as_ref()
    }

    pub fn set_file_path(&mut self, path: Option<PathBuf>) {
        self.file_path = path;
    }

    pub fn display_name(&self) -> String {
        self.file_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".to_string())
    }

    pub fn is_modified(&self) -> bool {
        self.source != self.saved_source
    }

    pub fn mark_saved(&mut self) {
        self.saved_source = self.source.clone();
    }

    /// Marks an untitled/recovered session as containing unsaved changes.
    pub fn mark_modified(&mut self) {
        if self.source.is_empty() {
            self.saved_source = String::new();
        } else {
            self.saved_source = "\u{0}unsaved".to_string();
        }
    }

    pub fn line_ending(&self) -> LineEnding {
        self.line_ending
    }

    pub fn set_line_ending(&mut self, line_ending: LineEnding) {
        self.line_ending = line_ending;
    }

    pub fn encoding(&self) -> FileEncoding {
        self.encoding
    }

    pub fn set_encoding(&mut self, encoding: FileEncoding) {
        self.encoding = encoding;
    }

    /// Replaces the session content with a newly read file, clearing history and dirty state.
    /// Used for external-change reloads and "reopen with encoding".
    pub fn reload_from_disk(&mut self, source: String, encoding: FileEncoding) {
        let normalized = source.replace("\r\n", "\n");
        self.line_ending = if source.contains("\r\n") {
            LineEnding::Crlf
        } else {
            LineEnding::Lf
        };
        self.encoding = encoding;
        self.source = normalized.clone();
        self.saved_source = normalized;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.last_typing_at = None;
        self.reparse();
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    pub fn last_parse_duration(&self) -> Duration {
        self.last_parse_duration
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn stats(&self) -> TextStats {
        TextStats::compute(&self.source)
    }

    pub fn parse_options(&self) -> &ParseOptions {
        &self.parse_options
    }

    pub fn set_parse_options(&mut self, options: ParseOptions) {
        self.parse_options = options;
        self.reparse();
    }

    /// Replace full Markdown source (recording an undo snapshot if changed).
    pub fn set_source(&mut self, new_source: String) -> bool {
        if self.locked {
            return false;
        }
        let normalized = new_source.replace("\r\n", "\n");
        if normalized == self.source {
            return false;
        }
        self.push_undo();
        self.source = normalized;
        self.redo_stack.clear();
        self.last_typing_at = None;
        self.reparse();
        self.revision = self.revision.wrapping_add(1);
        true
    }

    /// Replace source from an interactive text edit, coalescing adjacent keystrokes into one
    /// undo transaction (mirrors Muffin's `TextBlockCommandBuilder` grouping).
    pub fn set_source_typing(&mut self, new_source: String) -> bool {
        if self.locked {
            return false;
        }
        let normalized = new_source.replace("\r\n", "\n");
        if normalized == self.source {
            return false;
        }
        let now = Instant::now();
        let small_delta = normalized.len().abs_diff(self.source.len()) <= 8;
        let coalesce = small_delta
            && self
                .last_typing_at
                .is_some_and(|last| now.duration_since(last) < Duration::from_millis(900))
            && !self.undo_stack.is_empty();
        if !coalesce {
            self.push_undo();
        }
        self.source = normalized;
        self.redo_stack.clear();
        self.last_typing_at = Some(now);
        self.reparse();
        self.revision = self.revision.wrapping_add(1);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.locked && !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.locked && !self.redo_stack.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        if self.locked {
            return false;
        }
        let Some(previous) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack
            .push(std::mem::replace(&mut self.source, previous));
        self.last_typing_at = None;
        self.reparse();
        self.revision = self.revision.wrapping_add(1);
        true
    }

    pub fn redo(&mut self) -> bool {
        if self.locked {
            return false;
        }
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack
            .push(std::mem::replace(&mut self.source, next));
        self.last_typing_at = None;
        self.reparse();
        self.revision = self.revision.wrapping_add(1);
        true
    }

    fn push_undo(&mut self) {
        const MAX_UNDO_DEPTH: usize = 200;
        if self.undo_stack.len() >= MAX_UNDO_DEPTH {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.source.clone());
    }

    pub fn reparse(&mut self) {
        let start = std::time::Instant::now();
        self.document = parse_markdown(&self.source, &self.parse_options);
        self.last_parse_duration = start.elapsed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_handles_english_and_cjk() {
        let stats = TextStats::compute("Hello world 你好世界\nSecond line");
        assert_eq!(stats.words, 8);
        assert_eq!(stats.lines, 2);
        assert_eq!(stats.reading_minutes, 1);
    }

    #[test]
    fn untitled_display_name_matches_muffin_source_string() {
        let session = DocumentSession::new_empty();
        assert_eq!(session.display_name(), "Untitled");
    }

    #[test]
    fn typing_coalesces_into_one_undo_step() {
        let mut session = DocumentSession::from_markdown(String::new(), None);
        assert!(session.set_source_typing("a".to_string()));
        assert!(session.set_source_typing("ab".to_string()));
        assert!(session.set_source_typing("abc".to_string()));
        assert_eq!(session.source(), "abc");
        assert!(session.undo());
        assert_eq!(session.source(), "");
        assert!(session.redo());
        assert_eq!(session.source(), "abc");
    }

    #[test]
    fn reload_from_disk_resets_history_and_dirty_state() {
        let mut session =
            DocumentSession::from_markdown_with_encoding("a".to_string(), None, FileEncoding::Utf8);
        session.set_source("changed".to_string());
        assert!(session.is_modified());
        session.reload_from_disk("b\r\n".to_string(), FileEncoding::Utf16Le);
        assert_eq!(session.source(), "b\n");
        assert_eq!(session.encoding(), FileEncoding::Utf16Le);
        assert_eq!(session.line_ending(), LineEnding::Crlf);
        assert!(!session.is_modified());
        assert!(!session.can_undo());
    }

    #[test]
    fn session_undo_redo_and_lock() {
        let mut session = DocumentSession::from_markdown("# Title\n".to_string(), None);
        assert!(!session.is_modified());
        assert!(session.set_source("# Title\n\nBody\n".to_string()));
        assert!(session.is_modified());
        assert!(session.undo());
        assert!(!session.is_modified());
        assert!(session.redo());
        assert!(session.is_modified());

        session.set_locked(true);
        assert!(!session.set_source("blocked".to_string()));
        assert!(!session.undo());
    }
}
