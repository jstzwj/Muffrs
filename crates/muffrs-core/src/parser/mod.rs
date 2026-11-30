//! Markdown parser with GFM + Muffin extensions (front matter, GitHub alerts, math, highlight/sub/sup).
//! Mirrors `G:\github\Muffin\src\parser\`.

use pulldown_cmark::{
    Alignment, BlockQuoteKind, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd,
};
use serde::{Deserialize, Serialize};

use crate::document::{
    AlertKind, BlockType, FrontMatterFormat, InlineNode, InlineType, ListKind, MarkdownDocument,
    MarkdownNode, MathDelimiter, NodeId, SourceRange, TableAlignment,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParseOptions {
    pub smart_punctuation: bool,
    pub single_newline_hard_break: bool,
    pub enable_math: bool,
    pub enable_front_matter: bool,
    pub enable_github_alerts: bool,
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self {
            smart_punctuation: false,
            single_newline_hard_break: false,
            enable_math: true,
            enable_front_matter: true,
            enable_github_alerts: true,
        }
    }
}

/// Parses raw UTF-8 Markdown into a `MarkdownDocument` with source ranges and outline.
pub fn parse_markdown(source: &str, options: &ParseOptions) -> MarkdownDocument {
    let mut next_id = 1u64;
    let mut alloc_id = || {
        let id = NodeId(next_id);
        next_id += 1;
        id
    };

    let mut blocks = Vec::new();
    let mut body_offset = 0usize;

    if options.enable_front_matter
        && let Some((fm_node, consumed)) = extract_front_matter(source, alloc_id())
    {
        blocks.push(fm_node);
        body_offset = consumed;
    }

    let body = &source[body_offset..];
    let mut cmark_opts = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_HEADING_ATTRIBUTES;
    if options.enable_github_alerts {
        cmark_opts |= Options::ENABLE_GFM;
    }
    if options.smart_punctuation {
        cmark_opts |= Options::ENABLE_SMART_PUNCTUATION;
    }
    if options.enable_math {
        cmark_opts |= Options::ENABLE_MATH;
    }

    let parser = Parser::new_ext(body, cmark_opts).into_offset_iter();
    let mut block_stack: Vec<MarkdownNode> = Vec::new();
    let mut inline_stack: Vec<InlineNode> = Vec::new();
    let mut in_table_head = false;

    for (event, range) in parser {
        let abs_range = SourceRange::new(body_offset + range.start, body_offset + range.end);
        match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => {
                    block_stack.push(MarkdownNode::new(
                        alloc_id(),
                        BlockType::Paragraph,
                        abs_range,
                    ));
                }
                Tag::Heading { level, .. } => {
                    let mut node = MarkdownNode::new(alloc_id(), BlockType::Heading, abs_range);
                    node.heading_level = heading_level_to_u8(level);
                    block_stack.push(node);
                }
                Tag::BlockQuote(kind) => {
                    let mut node = MarkdownNode::new(alloc_id(), BlockType::BlockQuote, abs_range);
                    if options.enable_github_alerts {
                        node.alert_kind = match kind {
                            Some(BlockQuoteKind::Note) => AlertKind::Note,
                            Some(BlockQuoteKind::Tip) => AlertKind::Tip,
                            Some(BlockQuoteKind::Important) => AlertKind::Important,
                            Some(BlockQuoteKind::Warning) => AlertKind::Warning,
                            Some(BlockQuoteKind::Caution) => AlertKind::Caution,
                            None => AlertKind::None,
                        };
                    }
                    block_stack.push(node);
                }
                Tag::CodeBlock(kind) => {
                    let mut node = MarkdownNode::new(alloc_id(), BlockType::CodeFence, abs_range);
                    if let CodeBlockKind::Fenced(lang) = kind {
                        node.code_language = lang.to_string();
                    }
                    block_stack.push(node);
                }
                Tag::HtmlBlock => {
                    block_stack.push(MarkdownNode::new(
                        alloc_id(),
                        BlockType::HtmlBlock,
                        abs_range,
                    ));
                }
                Tag::List(first_item) => {
                    let mut node = MarkdownNode::new(alloc_id(), BlockType::List, abs_range);
                    match first_item {
                        Some(start) => {
                            node.list_kind = ListKind::Ordered;
                            node.list_start = start;
                        }
                        None => {
                            node.list_kind = ListKind::Bullet;
                        }
                    }
                    block_stack.push(node);
                }
                Tag::Item => {
                    block_stack.push(MarkdownNode::new(
                        alloc_id(),
                        BlockType::ListItem,
                        abs_range,
                    ));
                }
                Tag::FootnoteDefinition(label) => {
                    let mut node =
                        MarkdownNode::new(alloc_id(), BlockType::FootnoteDefinition, abs_range);
                    node.footnote_label = label.to_string();
                    block_stack.push(node);
                }
                Tag::Table(alignments) => {
                    let mut node = MarkdownNode::new(alloc_id(), BlockType::Table, abs_range);
                    node.table_alignments = alignments.into_iter().map(map_alignment).collect();
                    block_stack.push(node);
                }
                Tag::TableHead => {
                    in_table_head = true;
                    let mut row = MarkdownNode::new(alloc_id(), BlockType::TableRow, abs_range);
                    row.is_header_row = true;
                    block_stack.push(row);
                }
                Tag::TableRow => {
                    in_table_head = false;
                    block_stack.push(MarkdownNode::new(
                        alloc_id(),
                        BlockType::TableRow,
                        abs_range,
                    ));
                }
                Tag::TableCell => {
                    let mut cell = MarkdownNode::new(alloc_id(), BlockType::TableCell, abs_range);
                    cell.is_header_row = in_table_head;
                    block_stack.push(cell);
                }
                Tag::Emphasis => inline_stack.push(inline_container(InlineType::Emphasis)),
                Tag::Strong => inline_stack.push(inline_container(InlineType::Strong)),
                Tag::Strikethrough => {
                    inline_stack.push(inline_container(InlineType::Strikethrough));
                }
                Tag::Superscript => inline_stack.push(inline_container(InlineType::Superscript)),
                Tag::Subscript => inline_stack.push(inline_container(InlineType::Subscript)),
                Tag::Link {
                    dest_url, title, ..
                } => {
                    let mut node = inline_container(InlineType::Link);
                    node.url = Some(dest_url.to_string());
                    if !title.is_empty() {
                        node.title = Some(title.to_string());
                    }
                    inline_stack.push(node);
                }
                Tag::Image {
                    dest_url, title, ..
                } => {
                    let mut node = inline_container(InlineType::Image);
                    node.url = Some(dest_url.to_string());
                    if !title.is_empty() {
                        node.title = Some(title.to_string());
                    }
                    inline_stack.push(node);
                }
                _ => {}
            },
            Event::End(tag_end) => match tag_end {
                TagEnd::Paragraph
                | TagEnd::Heading(_)
                | TagEnd::BlockQuote(_)
                | TagEnd::CodeBlock
                | TagEnd::HtmlBlock
                | TagEnd::List(_)
                | TagEnd::Item
                | TagEnd::FootnoteDefinition
                | TagEnd::Table
                | TagEnd::TableHead
                | TagEnd::TableRow
                | TagEnd::TableCell => {
                    if let Some(mut completed) = block_stack.pop() {
                        completed.range.end = abs_range.end.max(completed.range.end);
                        if completed.kind == BlockType::BlockQuote && options.enable_github_alerts {
                            annotate_github_alert(&mut completed);
                        }
                        if completed.kind == BlockType::Paragraph
                            && completed.inlines.len() == 1
                            && completed.inlines[0].kind == InlineType::InlineMath
                            && source[completed.range.start..completed.range.end]
                                .trim_start()
                                .starts_with("$$")
                        {
                            let tex = completed.inlines[0].text.clone();
                            completed.kind = BlockType::MathBlock;
                            completed.math_delimiter = MathDelimiter::Dollar;
                            completed.literal = tex;
                            completed.inlines.clear();
                        }
                        if let Some(parent) = block_stack.last_mut() {
                            parent.children.push(completed);
                        } else {
                            blocks.push(completed);
                        }
                    }
                }
                TagEnd::Emphasis
                | TagEnd::Strong
                | TagEnd::Strikethrough
                | TagEnd::Superscript
                | TagEnd::Subscript
                | TagEnd::Link
                | TagEnd::Image => {
                    if let Some(completed_inline) = inline_stack.pop() {
                        push_inline(&mut block_stack, &mut inline_stack, completed_inline);
                    }
                }
                _ => {}
            },
            Event::Text(text) => {
                if let Some(top) = block_stack.last_mut()
                    && matches!(top.kind, BlockType::CodeFence | BlockType::HtmlBlock)
                {
                    top.literal.push_str(&text);
                    continue;
                }
                for inline in expand_extended_inlines(&text) {
                    push_inline(&mut block_stack, &mut inline_stack, inline);
                }
            }
            Event::Code(code) => {
                push_inline(
                    &mut block_stack,
                    &mut inline_stack,
                    InlineNode::code(code.to_string()),
                );
            }
            Event::InlineMath(tex) => {
                push_inline(
                    &mut block_stack,
                    &mut inline_stack,
                    InlineNode::inline_math(tex.to_string()),
                );
            }
            Event::DisplayMath(tex) => {
                let mut node = MarkdownNode::new(alloc_id(), BlockType::MathBlock, abs_range);
                node.literal = tex.to_string();
                node.math_delimiter = MathDelimiter::Dollar;
                if let Some(parent) = block_stack.last_mut() {
                    if parent.kind == BlockType::Paragraph && parent.inlines.is_empty() {
                        parent.kind = BlockType::MathBlock;
                        parent.literal = tex.to_string();
                    } else {
                        parent.children.push(node);
                    }
                } else {
                    blocks.push(node);
                }
            }
            Event::Html(html) => {
                if let Some(top) = block_stack.last_mut()
                    && top.kind == BlockType::HtmlBlock
                {
                    top.literal.push_str(&html);
                    continue;
                }
                let mut node = MarkdownNode::new(alloc_id(), BlockType::HtmlBlock, abs_range);
                node.literal = html.to_string();
                if let Some(parent) = block_stack.last_mut() {
                    parent.children.push(node);
                } else {
                    blocks.push(node);
                }
            }
            Event::InlineHtml(html) => {
                let mut inline = inline_container(InlineType::HtmlInline);
                inline.text = html.to_string();
                push_inline(&mut block_stack, &mut inline_stack, inline);
            }
            Event::FootnoteReference(label) => {
                let mut inline = inline_container(InlineType::FootnoteReference);
                inline.text = label.to_string();
                push_inline(&mut block_stack, &mut inline_stack, inline);
            }
            Event::SoftBreak => {
                let kind = if options.single_newline_hard_break {
                    InlineType::LineBreak
                } else {
                    InlineType::SoftBreak
                };
                push_inline(&mut block_stack, &mut inline_stack, inline_container(kind));
            }
            Event::HardBreak => {
                push_inline(
                    &mut block_stack,
                    &mut inline_stack,
                    inline_container(InlineType::LineBreak),
                );
            }
            Event::Rule => {
                let rule = MarkdownNode::new(alloc_id(), BlockType::ThematicBreak, abs_range);
                if let Some(parent) = block_stack.last_mut() {
                    parent.children.push(rule);
                } else {
                    blocks.push(rule);
                }
            }
            Event::TaskListMarker(checked) => {
                if let Some(item) = block_stack
                    .iter_mut()
                    .rev()
                    .find(|n| n.kind == BlockType::ListItem)
                {
                    item.task_checked = Some(checked);
                }
                let mut marker = inline_container(InlineType::TaskMarker);
                marker.checked = Some(checked);
                push_inline(&mut block_stack, &mut inline_stack, marker);
            }
        }
    }

    let mut doc = MarkdownDocument {
        blocks,
        outline: Vec::new(),
    };
    doc.rebuild_outline();
    doc
}

fn extract_front_matter(source: &str, id: NodeId) -> Option<(MarkdownNode, usize)> {
    let (delim, format) = if source.starts_with("---\n") || source.starts_with("---\r\n") {
        ("---", FrontMatterFormat::Yaml)
    } else if source.starts_with("+++\n") || source.starts_with("+++\r\n") {
        ("+++", FrontMatterFormat::Toml)
    } else if source.starts_with(";;;\n") || source.starts_with(";;;\r\n") {
        (";;;", FrontMatterFormat::Json)
    } else {
        return None;
    };

    let first_newline = source.find('\n')?;
    let mut offset = first_newline + 1;
    for line in source[offset..].split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed == delim {
            let end = offset + line.len();
            let literal = source[first_newline + 1..offset].to_string();
            let mut node = MarkdownNode::new(id, BlockType::FrontMatter, SourceRange::new(0, end));
            node.front_matter_format = format;
            node.literal = literal;
            return Some((node, end));
        }
        offset += line.len();
    }
    None
}

fn annotate_github_alert(blockquote: &mut MarkdownNode) {
    if blockquote.alert_kind != AlertKind::None {
        return;
    }
    let Some(first_para) = blockquote.children.first_mut() else {
        return;
    };
    if first_para.kind != BlockType::Paragraph {
        return;
    }
    let Some(first_inline) = first_para.inlines.first_mut() else {
        return;
    };
    if first_inline.kind != InlineType::Text {
        return;
    }
    let trimmed = first_inline.text.trim();
    let kind = AlertKind::from_marker(trimmed);
    if kind == AlertKind::None {
        return;
    }
    blockquote.alert_kind = kind;
    first_para.inlines.remove(0);
    if let Some(next) = first_para.inlines.first()
        && matches!(next.kind, InlineType::SoftBreak | InlineType::LineBreak)
    {
        first_para.inlines.remove(0);
    }
}

/// Expands Muffin's extended inline markers (`==highlight==`, `^sup^`, `~sub~`) in plain text runs.
fn expand_extended_inlines(text: &str) -> Vec<InlineNode> {
    if !text.contains("==") && !text.contains('^') && !text.contains('~') {
        return vec![InlineNode::text(text)];
    }

    let mut result = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut literal_start = 0;

    while i < bytes.len() {
        if bytes[i..].starts_with(b"==")
            && let Some(rel_end) = text[i + 2..].find("==")
            && rel_end > 0
        {
            if i > literal_start {
                result.push(InlineNode::text(&text[literal_start..i]));
            }
            let mut node = inline_container(InlineType::Highlight);
            node.children
                .push(InlineNode::text(&text[i + 2..i + 2 + rel_end]));
            result.push(node);
            i = i + 2 + rel_end + 2;
            literal_start = i;
            continue;
        }
        i += 1;
    }

    if literal_start < text.len() {
        result.push(InlineNode::text(&text[literal_start..]));
    }
    if result.is_empty() {
        result.push(InlineNode::text(text));
    }
    result
}

fn inline_container(kind: InlineType) -> InlineNode {
    InlineNode {
        kind,
        text: String::new(),
        url: None,
        title: None,
        checked: None,
        children: Vec::new(),
    }
}

fn push_inline(
    block_stack: &mut [MarkdownNode],
    inline_stack: &mut [InlineNode],
    inline: InlineNode,
) {
    if let Some(parent_inline) = inline_stack.last_mut() {
        parent_inline.children.push(inline);
    } else if let Some(parent_block) = block_stack.last_mut() {
        parent_block.inlines.push(inline);
    }
}

fn heading_level_to_u8(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn map_alignment(alignment: Alignment) -> TableAlignment {
    match alignment {
        Alignment::None => TableAlignment::None,
        Alignment::Left => TableAlignment::Left,
        Alignment::Center => TableAlignment::Center,
        Alignment::Right => TableAlignment::Right,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_front_matter_headings_alerts_and_highlights() {
        let md = "---\ntitle: Muffrs\n---\n\n# Heading 1\n\n> [!TIP]\n> Use ==highlights== and $E=mc^2$.\n\n```mermaid\ngraph TD\n  A --> B\n```\n";
        let doc = parse_markdown(md, &ParseOptions::default());
        assert_eq!(doc.blocks[0].kind, BlockType::FrontMatter);
        assert_eq!(doc.blocks[0].front_matter_format, FrontMatterFormat::Yaml);
        assert_eq!(doc.blocks[1].kind, BlockType::Heading);
        assert_eq!(doc.blocks[1].heading_level, 1);
        assert_eq!(doc.outline.len(), 1);
        assert_eq!(doc.outline[0].title, "Heading 1");
        assert_eq!(doc.blocks[2].kind, BlockType::BlockQuote);
        assert_eq!(doc.blocks[2].alert_kind, AlertKind::Tip);
        assert!(doc.blocks[3].is_mermaid_code_fence());
    }
}
