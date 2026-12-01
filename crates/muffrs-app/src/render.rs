//! Theme bridge and WYSIWYG block renderer — mirrors `G:\github\Muffin\src\render\`.

use std::path::{Path, PathBuf};

use egui::text::LayoutJob;
use egui::{
    Color32, CornerRadius, FontFamily, FontId, Frame, Margin, RichText, Stroke, TextFormat, Ui,
};
use egui_extras::syntax_highlighting::{CodeTheme, highlight as highlight_code};
use muffrs_core::blocks::extract_table_rows;
use muffrs_core::document::{
    AlertKind, BlockType, FrontMatterFormat, InlineNode, InlineType, ListKind, MarkdownNode,
};
use muffrs_core::html::leading_tag_name;
use muffrs_core::math::{MathDiagnosticKind, inspect_tex};
use muffrs_core::mermaid::{MermaidDiagnosticKind, inspect_mermaid};
use muffrs_core::theme::{RgbaColor, ThemeDefinition};

use crate::i18n::{tr, trf};

pub fn to_color32(c: RgbaColor) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// Applies the active Muffrs theme end-to-end to `egui::Visuals` (chrome + document).
pub fn apply_theme_to_egui(ctx: &egui::Context, theme: &ThemeDefinition, zoom_percent: u16) {
    let c = &theme.colors;
    let mut visuals = if c.is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.panel_fill = to_color32(c.chrome_background);
    visuals.window_fill = to_color32(c.surface);
    visuals.extreme_bg_color = to_color32(c.background);
    visuals.faint_bg_color = to_color32(c.code_block_background);
    visuals.override_text_color = Some(to_color32(c.chrome_text));
    visuals.hyperlink_color = to_color32(c.link);
    visuals.selection.bg_fill = to_color32(c.selection);
    visuals.selection.stroke = Stroke::new(1.0, to_color32(c.accent));
    visuals.window_stroke = Stroke::new(1.0, to_color32(c.border));
    visuals.widgets.noninteractive.bg_fill = to_color32(c.surface);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, to_color32(c.border));
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, to_color32(c.chrome_text));
    visuals.widgets.inactive.bg_fill = to_color32(c.surface);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, to_color32(c.chrome_text));
    visuals.widgets.hovered.bg_fill = to_color32(c.hover);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, to_color32(c.chrome_text));
    visuals.widgets.active.bg_fill = to_color32(c.selected);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, to_color32(c.chrome_text));

    ctx.set_visuals(visuals);
    ctx.set_zoom_factor((f32::from(zoom_percent.clamp(50, 250))) / 100.0);
}

/// Actions emitted when the user interacts with a rendered block.
#[derive(Debug, Clone)]
pub enum RenderAction {
    EditBlock(usize),
    ToggleTask {
        range_start: usize,
        range_end: usize,
    },
    OpenLink(String),
}

/// Rendering context passed for each block in the WYSIWYG canvas.
#[derive(Debug, Clone, Copy)]
pub struct BlockRenderContext<'a> {
    pub theme: &'a ThemeDefinition,
    pub base_font_size: f32,
    pub dimmed: bool,
    pub locked: bool,
    pub document_dir: Option<&'a Path>,
    pub language: &'a str,
}

/// Renders a single top-level block in the WYSIWYG canvas.
pub fn render_block(
    ui: &mut Ui,
    block_idx: usize,
    node: &MarkdownNode,
    ctx: BlockRenderContext<'_>,
    actions: &mut Vec<RenderAction>,
) {
    let theme = ctx.theme;
    let base_font_size = ctx.base_font_size;
    let dimmed = ctx.dimmed;
    let locked = ctx.locked;
    let document_dir = ctx.document_dir;
    let language = ctx.language;
    let alpha_scale = if dimmed { 0.35 } else { 1.0 };
    let text_color = fade_color(to_color32(theme.colors.text), alpha_scale);
    let muted_color = fade_color(to_color32(theme.colors.muted), alpha_scale);
    let link_color = fade_color(to_color32(theme.colors.link), alpha_scale);

    let response = ui.scope(|ui| match node.kind {
        BlockType::Heading => {
            let lvl = usize::from(node.heading_level.clamp(1, 6));
            let scale = theme.typography.heading_scales[lvl - 1];
            let size = base_font_size * scale;
            ui.add_space(if lvl <= 2 { 10.0 } else { 6.0 });
            ui.horizontal_wrapped(|ui| {
                // Muffin paints subtle H3-H6 level badges alongside headings for hierarchy clarity.
                if lvl >= 3 {
                    ui.label(
                        RichText::new(format!("H{lvl}"))
                            .size((base_font_size * 0.68).max(10.0))
                            .monospace()
                            .color(muted_color),
                    );
                }
                let job = build_inline_job(
                    &node.inlines,
                    theme,
                    size,
                    text_color,
                    link_color,
                    true,
                    false,
                    language,
                );
                ui.label(job);
            });
            if lvl <= 2 {
                let rect = ui.available_rect_before_wrap();
                ui.painter().line_segment(
                    [
                        egui::pos2(rect.left(), rect.top() + 2.0),
                        egui::pos2(rect.right(), rect.top() + 2.0),
                    ],
                    Stroke::new(
                        1.0,
                        fade_color(to_color32(theme.colors.border), alpha_scale),
                    ),
                );
                ui.add_space(4.0);
            }
        }
        BlockType::Paragraph => {
            render_inlines_with_links(
                ui,
                &node.inlines,
                theme,
                base_font_size,
                text_color,
                link_color,
                actions,
                document_dir,
                language,
            );
            ui.add_space(4.0);
        }
        BlockType::BlockQuote => {
            render_blockquote(
                ui,
                node,
                theme,
                base_font_size,
                alpha_scale,
                actions,
                document_dir,
                language,
            );
            ui.add_space(4.0);
        }
        BlockType::List => {
            render_list(
                ui,
                node,
                theme,
                base_font_size,
                alpha_scale,
                0,
                actions,
                document_dir,
                language,
            );
            ui.add_space(4.0);
        }
        BlockType::CodeFence => {
            if node.is_mermaid_code_fence() {
                render_mermaid_card(ui, node, theme, base_font_size, alpha_scale, language);
            } else {
                render_code_fence(ui, node, theme, base_font_size, alpha_scale);
            }
            ui.add_space(4.0);
        }
        BlockType::MathBlock => {
            render_math_block(ui, node, theme, base_font_size, alpha_scale, language);
            ui.add_space(4.0);
        }
        BlockType::FrontMatter => {
            render_front_matter(ui, node, theme, base_font_size, alpha_scale, language);
            ui.add_space(4.0);
        }
        BlockType::HtmlBlock => {
            render_html_block(ui, node, theme, base_font_size, alpha_scale);
            ui.add_space(4.0);
        }
        BlockType::Table => {
            render_table(ui, node, theme, base_font_size, alpha_scale);
            ui.add_space(4.0);
        }
        BlockType::ThematicBreak => {
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);
        }
        BlockType::FootnoteDefinition => {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("[^{}]:", node.footnote_label))
                        .monospace()
                        .size(base_font_size * 0.88)
                        .color(link_color),
                );
                ui.label(
                    RichText::new(node.plain_text())
                        .size(base_font_size * 0.92)
                        .color(muted_color),
                );
            });
            ui.add_space(4.0);
        }
        _ => {
            ui.label(
                RichText::new(node.plain_text())
                    .size(base_font_size)
                    .color(text_color),
            );
        }
    });

    if !locked
        && ui
            .interact(
                response.response.rect,
                ui.scope_id().with(("block_click", block_idx)),
                egui::Sense::click(),
            )
            .double_clicked()
    {
        actions.push(RenderAction::EditBlock(block_idx));
    }
}

#[allow(clippy::too_many_arguments)]
fn render_blockquote(
    ui: &mut Ui,
    node: &MarkdownNode,
    theme: &ThemeDefinition,
    base_font_size: f32,
    alpha_scale: f32,
    actions: &mut Vec<RenderAction>,
    document_dir: Option<&Path>,
    language: &str,
) {
    let (accent, fill, header) = match node.alert_kind {
        AlertKind::None => (
            to_color32(theme.colors.quote_border),
            to_color32(theme.colors.blockquote_background),
            None,
        ),
        AlertKind::Note => (
            Color32::from_rgb(9, 105, 218),
            Color32::from_rgba_unmultiplied(9, 105, 218, 22),
            Some("Note"),
        ),
        AlertKind::Tip => (
            Color32::from_rgb(26, 127, 55),
            Color32::from_rgba_unmultiplied(26, 127, 55, 22),
            Some("Tip"),
        ),
        AlertKind::Important => (
            Color32::from_rgb(130, 80, 223),
            Color32::from_rgba_unmultiplied(130, 80, 223, 22),
            Some("Important"),
        ),
        AlertKind::Warning => (
            Color32::from_rgb(154, 103, 0),
            Color32::from_rgba_unmultiplied(154, 103, 0, 24),
            Some("Warning"),
        ),
        AlertKind::Caution => (
            Color32::from_rgb(207, 34, 46),
            Color32::from_rgba_unmultiplied(207, 34, 46, 22),
            Some("Caution"),
        ),
    };

    let accent = fade_color(accent, alpha_scale);
    let text_color = fade_color(
        if node.alert_kind == AlertKind::None {
            to_color32(theme.colors.muted)
        } else {
            to_color32(theme.colors.text)
        },
        alpha_scale,
    );
    let link_color = fade_color(to_color32(theme.colors.link), alpha_scale);

    let frame = Frame::NONE
        .fill(fill)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin {
            left: 14,
            right: 10,
            top: 6,
            bottom: 6,
        });

    let inner = frame.show(ui, |ui| {
        if let Some(title) = header {
            ui.label(
                RichText::new(tr(language, title))
                    .strong()
                    .size(base_font_size * 0.9)
                    .color(accent),
            );
            ui.add_space(2.0);
        }
        for child in &node.children {
            if !child.inlines.is_empty() {
                render_inlines_with_links(
                    ui,
                    &child.inlines,
                    theme,
                    base_font_size,
                    text_color,
                    link_color,
                    actions,
                    document_dir,
                    language,
                );
            } else {
                ui.label(
                    RichText::new(child.plain_text())
                        .size(base_font_size)
                        .color(text_color),
                );
            }
        }
    });

    let rect = inner.response.rect;
    ui.painter().rect_filled(
        egui::Rect::from_min_max(
            rect.left_top(),
            egui::pos2(rect.left() + 4.0, rect.bottom()),
        ),
        CornerRadius::same(2),
        accent,
    );
}

#[allow(clippy::too_many_arguments)]
fn render_list(
    ui: &mut Ui,
    node: &MarkdownNode,
    theme: &ThemeDefinition,
    base_font_size: f32,
    alpha_scale: f32,
    depth: usize,
    actions: &mut Vec<RenderAction>,
    document_dir: Option<&Path>,
    language: &str,
) {
    let text_color = fade_color(to_color32(theme.colors.text), alpha_scale);
    let muted_color = fade_color(to_color32(theme.colors.muted), alpha_scale);
    let link_color = fade_color(to_color32(theme.colors.link), alpha_scale);
    let indent = (depth as f32) * 18.0;

    for (idx, item) in node.children.iter().enumerate() {
        ui.horizontal_top(|ui| {
            ui.add_space(indent + 6.0);
            if let Some(mut checked) = item.task_checked {
                if ui.checkbox(&mut checked, "").changed() {
                    actions.push(RenderAction::ToggleTask {
                        range_start: item.range.start,
                        range_end: item.range.end,
                    });
                }
            } else {
                let bullet = match node.list_kind {
                    ListKind::Ordered => format!("{}.", node.list_start + idx as u64),
                    _ => "•".to_string(),
                };
                ui.label(
                    RichText::new(bullet)
                        .size(base_font_size)
                        .color(muted_color),
                );
            }

            ui.vertical(|ui| {
                if !item.inlines.is_empty() {
                    render_inlines_with_links(
                        ui,
                        &item.inlines,
                        theme,
                        base_font_size,
                        text_color,
                        link_color,
                        actions,
                        document_dir,
                        language,
                    );
                }
                for child in &item.children {
                    match child.kind {
                        BlockType::List => {
                            render_list(
                                ui,
                                child,
                                theme,
                                base_font_size,
                                alpha_scale,
                                depth + 1,
                                actions,
                                document_dir,
                                language,
                            );
                        }
                        _ => {
                            render_inlines_with_links(
                                ui,
                                &child.inlines,
                                theme,
                                base_font_size,
                                text_color,
                                link_color,
                                actions,
                                document_dir,
                                language,
                            );
                        }
                    }
                }
            });
        });
    }
}

fn render_code_fence(
    ui: &mut Ui,
    node: &MarkdownNode,
    theme: &ThemeDefinition,
    base_font_size: f32,
    alpha_scale: f32,
) {
    let frame = Frame::NONE
        .fill(to_color32(theme.colors.code_block_background))
        .stroke(Stroke::new(
            1.0,
            fade_color(to_color32(theme.colors.code_border), alpha_scale),
        ))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(12, 8));

    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        let language = node.code_language.trim();
        if !language.is_empty() {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(language)
                        .monospace()
                        .size((base_font_size * 0.78).max(11.0))
                        .color(fade_color(to_color32(theme.colors.muted), alpha_scale)),
                );
            });
            ui.add_space(2.0);
        }
        let code = node.literal.trim_end_matches('\n');
        let code_theme = CodeTheme::from_style(ui.style());
        let mut job = highlight_code(ui.ctx(), ui.style(), &code_theme, code, language);
        job.wrap.max_width = ui.available_width();
        ui.label(job);
    });
}

fn render_mermaid_card(
    ui: &mut Ui,
    node: &MarkdownNode,
    theme: &ThemeDefinition,
    base_font_size: f32,
    alpha_scale: f32,
    language: &str,
) {
    let summary = inspect_mermaid(&node.literal);
    let accent = fade_color(to_color32(theme.colors.accent), alpha_scale);
    let frame = Frame::NONE
        .fill(to_color32(theme.colors.code_block_background))
        .stroke(Stroke::new(1.0, accent))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(12, 8));

    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            let header = match &summary.diagram_type {
                Some(kind) => format!("{} · {kind}", tr(language, "Mermaid Diagram")),
                None => tr(language, "Mermaid Diagram"),
            };
            ui.label(
                RichText::new(header)
                    .strong()
                    .size(base_font_size * 0.85)
                    .color(accent),
            );
        });
        if let Some(diag) = &summary.diagnostic {
            let message = match &diag.kind {
                MermaidDiagnosticKind::UnrecognizedHeader { token } => trf(
                    language,
                    "Unrecognized Mermaid diagram header: '%1'",
                    &[token],
                ),
                MermaidDiagnosticKind::EmptyDiagram => tr(language, "Empty Mermaid diagram"),
            };
            ui.label(
                RichText::new(trf(
                    language,
                    "Line %1:%2: %3",
                    &[&diag.line, &diag.column, &message],
                ))
                .size(base_font_size * 0.82)
                .color(Color32::from_rgb(207, 34, 46)),
            );
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new(node.literal.trim_end_matches('\n'))
                .monospace()
                .size((base_font_size * 0.86).max(11.0))
                .color(fade_color(to_color32(theme.colors.text), alpha_scale)),
        );
    });
}

fn render_math_block(
    ui: &mut Ui,
    node: &MarkdownNode,
    theme: &ThemeDefinition,
    base_font_size: f32,
    alpha_scale: f32,
    language: &str,
) {
    let result = inspect_tex(&node.literal, true);
    let frame = Frame::NONE
        .fill(to_color32(theme.colors.code_block_background))
        .stroke(Stroke::new(
            1.0,
            fade_color(to_color32(theme.colors.border), alpha_scale),
        ))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(14, 10));

    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(node.literal.trim())
                    .monospace()
                    .size(base_font_size * 1.05)
                    .color(fade_color(to_color32(theme.colors.text), alpha_scale)),
            );
            if let Some(diag) = &result.diagnostic {
                let message = match &diag.kind {
                    MathDiagnosticKind::UnexpectedClosingBrace => {
                        tr(language, "Unexpected closing brace '}'")
                    }
                    MathDiagnosticKind::UnclosedBrace { remaining } => {
                        trf(language, "Unclosed '{' (%1 remaining)", &[remaining])
                    }
                };
                ui.label(
                    RichText::new(trf(language, "TeX diagnostic: %1", &[&message]))
                        .size(base_font_size * 0.8)
                        .color(Color32::from_rgb(207, 34, 46)),
                );
            }
        });
    });
}

fn render_front_matter(
    ui: &mut Ui,
    node: &MarkdownNode,
    theme: &ThemeDefinition,
    base_font_size: f32,
    alpha_scale: f32,
    language: &str,
) {
    let frame = Frame::NONE
        .fill(to_color32(theme.colors.code_block_background))
        .stroke(Stroke::new(
            1.0,
            fade_color(to_color32(theme.colors.border), alpha_scale),
        ))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(12, 8));

    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(
            RichText::new(format!(
                "{} ({})",
                tr(language, "Front Matter"),
                match node.front_matter_format {
                    FrontMatterFormat::Yaml => "YAML",
                    FrontMatterFormat::Toml => "TOML",
                    FrontMatterFormat::Json => "JSON",
                    FrontMatterFormat::None => "",
                }
            ))
            .size(base_font_size * 0.78)
            .strong()
            .color(fade_color(to_color32(theme.colors.muted), alpha_scale)),
        );
        ui.label(
            RichText::new(node.literal.trim_end())
                .monospace()
                .size(base_font_size * 0.85)
                .color(fade_color(to_color32(theme.colors.text), alpha_scale)),
        );
    });
}

fn render_html_block(
    ui: &mut Ui,
    node: &MarkdownNode,
    theme: &ThemeDefinition,
    base_font_size: f32,
    alpha_scale: f32,
) {
    let tag = leading_tag_name(&node.literal).unwrap_or("html");
    let frame = Frame::NONE
        .fill(to_color32(theme.colors.code_block_background))
        .stroke(Stroke::new(
            1.0,
            fade_color(to_color32(theme.colors.border), alpha_scale),
        ))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(10, 6));

    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(
            RichText::new(format!("HTML <{tag}>"))
                .size(base_font_size * 0.76)
                .color(fade_color(to_color32(theme.colors.muted), alpha_scale)),
        );
        ui.label(
            RichText::new(node.literal.trim())
                .monospace()
                .size(base_font_size * 0.85)
                .color(fade_color(to_color32(theme.colors.text), alpha_scale)),
        );
    });
}

fn render_table(
    ui: &mut Ui,
    node: &MarkdownNode,
    theme: &ThemeDefinition,
    base_font_size: f32,
    alpha_scale: f32,
) {
    let rows = extract_table_rows(node);
    if rows.is_empty() {
        return;
    }

    let text_color = fade_color(to_color32(theme.colors.text), alpha_scale);
    let border_color = fade_color(to_color32(theme.colors.table_border), alpha_scale);
    let header_bg = to_color32(theme.colors.table_header_background);
    let alt_bg = to_color32(theme.colors.table_alternate_background);

    Frame::NONE
        .stroke(Stroke::new(1.0, border_color))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::same(6))
        .show(ui, |ui| {
            egui::Grid::new(ui.scope_id().with(("table", node.id.0)))
                .striped(false)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    for (row_idx, (is_header, cells)) in rows.iter().enumerate() {
                        for cell in cells {
                            let bg = if *is_header {
                                header_bg
                            } else if row_idx % 2 == 0 {
                                alt_bg
                            } else {
                                Color32::TRANSPARENT
                            };
                            Frame::NONE
                                .fill(bg)
                                .inner_margin(Margin::symmetric(6, 3))
                                .show(ui, |ui| {
                                    let mut rt = RichText::new(cell)
                                        .size(base_font_size * 0.94)
                                        .color(text_color);
                                    if *is_header {
                                        rt = rt.strong();
                                    }
                                    ui.label(rt);
                                });
                        }
                        ui.end_row();
                    }
                });
        });
}

#[allow(clippy::too_many_arguments)]
fn render_inlines_with_links(
    ui: &mut Ui,
    inlines: &[InlineNode],
    theme: &ThemeDefinition,
    font_size: f32,
    text_color: Color32,
    link_color: Color32,
    actions: &mut Vec<RenderAction>,
    document_dir: Option<&Path>,
    language: &str,
) {
    let has_special = inlines
        .iter()
        .any(|inline| contains_link(inline) || contains_image(inline));
    if !has_special {
        let job = build_inline_job(
            inlines, theme, font_size, text_color, link_color, false, false, language,
        );
        ui.label(job);
        return;
    }

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for inline in inlines {
            render_inline_node(
                ui,
                inline,
                theme,
                font_size,
                text_color,
                link_color,
                actions,
                document_dir,
                language,
            );
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn render_inline_node(
    ui: &mut Ui,
    inline: &InlineNode,
    theme: &ThemeDefinition,
    font_size: f32,
    text_color: Color32,
    link_color: Color32,
    actions: &mut Vec<RenderAction>,
    document_dir: Option<&Path>,
    language: &str,
) {
    match inline.kind {
        InlineType::Image => {
            render_inline_image(
                ui,
                inline,
                theme,
                font_size,
                actions,
                document_dir,
                language,
            );
        }
        InlineType::Link => {
            let label = inline.plain_text();
            let url = inline.url.clone().unwrap_or_default();
            let resp = ui.add(
                egui::Label::new(
                    RichText::new(if label.is_empty() { &url } else { &label })
                        .size(font_size)
                        .color(link_color)
                        .underline(),
                )
                .sense(egui::Sense::click()),
            );
            if resp.clicked() && !url.is_empty() {
                actions.push(RenderAction::OpenLink(url));
            }
        }
        _ => {
            if inline
                .children
                .iter()
                .any(|child| contains_link(child) || contains_image(child))
            {
                for child in &inline.children {
                    render_inline_node(
                        ui,
                        child,
                        theme,
                        font_size,
                        text_color,
                        link_color,
                        actions,
                        document_dir,
                        language,
                    );
                }
            } else {
                let job = build_inline_job(
                    std::slice::from_ref(inline),
                    theme,
                    font_size,
                    text_color,
                    link_color,
                    false,
                    false,
                    language,
                );
                ui.label(job);
            }
        }
    }
}

fn render_inline_image(
    ui: &mut Ui,
    inline: &InlineNode,
    theme: &ThemeDefinition,
    font_size: f32,
    actions: &mut Vec<RenderAction>,
    document_dir: Option<&Path>,
    language: &str,
) {
    let alt = inline.plain_text();
    let url = inline.url.clone().unwrap_or_default();
    let muted = to_color32(theme.colors.muted);
    let link = to_color32(theme.colors.link);

    if url.trim().is_empty() {
        ui.label(RichText::new(&alt).italics().color(muted));
        return;
    }

    if is_remote_image(&url) {
        let resp = ui.add(
            egui::Label::new(
                RichText::new(if alt.is_empty() {
                    format!("[{}: {url}]", tr(language, "Image"))
                } else {
                    format!("[{}: {alt}]", tr(language, "Image"))
                })
                .italics()
                .color(link),
            )
            .sense(egui::Sense::click()),
        );
        if resp.clicked() {
            actions.push(RenderAction::OpenLink(url));
        }
        return;
    }

    let Some(path) = resolve_image_path(&url, document_dir) else {
        ui.label(
            RichText::new(format!("[{}: {url}]", tr(language, "Image")))
                .italics()
                .color(muted),
        );
        return;
    };
    if !path.is_file() {
        ui.label(
            RichText::new(format!(
                "[{}: {}]",
                tr(language, "Missing image"),
                path.display()
            ))
            .italics()
            .size(font_size * 0.92)
            .color(muted),
        )
        .on_hover_text(path.display().to_string());
        return;
    }

    let uri = path_to_file_uri(&path);
    let max_width = ui.available_width().max(120.0);
    ui.add(
        egui::Image::new(uri)
            .max_width(max_width)
            .max_height(560.0)
            .corner_radius(CornerRadius::same(4))
            .alt_text(if alt.is_empty() {
                path.display().to_string()
            } else {
                alt
            }),
    );
}

fn is_remote_image(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://") || url.starts_with("data:")
}

fn resolve_image_path(url: &str, document_dir: Option<&Path>) -> Option<PathBuf> {
    if let Some(rest) = url.strip_prefix("file://") {
        #[cfg(windows)]
        let rest = rest.trim_start_matches('/');
        let decoded = percent_decode(rest);
        return Some(PathBuf::from(decoded));
    }
    let decoded = percent_decode(url);
    let path = PathBuf::from(decoded);
    if path.is_absolute() {
        Some(path)
    } else {
        document_dir.map(|dir| dir.join(path))
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(hex) = u8::from_str_radix(&input[i + 1..i + 3], 16)
        {
            out.push(hex);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn path_to_file_uri(path: &Path) -> String {
    let mut normalized = path.to_string_lossy().replace('\\', "/");
    if !normalized.starts_with('/') {
        normalized.insert(0, '/');
    }
    let encoded: String = normalized
        .chars()
        .flat_map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '~' | '/' | ':') {
                vec![ch]
            } else {
                let mut buf = [0u8; 4];
                ch.encode_utf8(&mut buf)
                    .bytes()
                    .flat_map(|b| format!("%{b:02X}").chars().collect::<Vec<_>>())
                    .collect()
            }
        })
        .collect();
    format!("file://{encoded}")
}

fn contains_image(node: &InlineNode) -> bool {
    node.kind == InlineType::Image || node.children.iter().any(contains_image)
}

fn contains_link(node: &InlineNode) -> bool {
    node.kind == InlineType::Link || node.children.iter().any(contains_link)
}

#[allow(clippy::too_many_arguments)]
fn build_inline_job(
    inlines: &[InlineNode],
    theme: &ThemeDefinition,
    font_size: f32,
    text_color: Color32,
    link_color: Color32,
    bold: bool,
    italic: bool,
    language: &str,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    for inline in inlines {
        append_inline(
            &mut job, inline, theme, font_size, text_color, link_color, bold, italic, false, false,
            language,
        );
    }
    job
}

#[allow(clippy::too_many_arguments)]
fn append_inline(
    job: &mut LayoutJob,
    node: &InlineNode,
    theme: &ThemeDefinition,
    font_size: f32,
    text_color: Color32,
    link_color: Color32,
    bold: bool,
    italic: bool,
    strike: bool,
    highlight: bool,
    language: &str,
) {
    let mut fmt = TextFormat {
        font_id: FontId::new(font_size, FontFamily::Proportional),
        color: text_color,
        italics: italic,
        strikethrough: if strike {
            Stroke::new(1.0, text_color)
        } else {
            Stroke::NONE
        },
        background: if highlight {
            to_color32(theme.colors.highlight)
        } else {
            Color32::TRANSPARENT
        },
        ..Default::default()
    };
    if bold {
        fmt.font_id = FontId::new(font_size * 1.01, FontFamily::Proportional);
        fmt.color = emphasize_color(text_color, theme.colors.is_dark);
    }

    match node.kind {
        InlineType::Text => job.append(&node.text, 0.0, fmt),
        InlineType::SoftBreak => job.append(" ", 0.0, fmt),
        InlineType::LineBreak => job.append("\n", 0.0, fmt),
        InlineType::TaskMarker => {}
        InlineType::Code => {
            let mut code_fmt = fmt;
            code_fmt.font_id = FontId::new(font_size * 0.9, FontFamily::Monospace);
            code_fmt.background = to_color32(theme.colors.code_background);
            job.append(&format!(" {} ", node.text), 0.0, code_fmt);
        }
        InlineType::InlineMath => {
            let mut math_fmt = fmt;
            math_fmt.font_id = FontId::new(font_size * 0.94, FontFamily::Monospace);
            math_fmt.italics = true;
            math_fmt.background = to_color32(theme.colors.code_background);
            job.append(&node.text, 0.0, math_fmt);
        }
        InlineType::FootnoteReference => {
            let mut fn_fmt = fmt;
            fn_fmt.font_id = FontId::new(font_size * 0.78, FontFamily::Proportional);
            fn_fmt.color = link_color;
            job.append(&format!("[{}]", node.text), 0.0, fn_fmt);
        }
        InlineType::Image => {
            let alt = node.plain_text();
            let url = node.url.as_deref().unwrap_or("");
            let mut img_fmt = fmt;
            img_fmt.color = link_color;
            img_fmt.italics = true;
            job.append(
                &format!("[{}: {} ({})]", tr(language, "Image"), alt, url),
                0.0,
                img_fmt,
            );
        }
        InlineType::Strong => {
            for c in &node.children {
                append_inline(
                    job, c, theme, font_size, text_color, link_color, true, italic, strike,
                    highlight, language,
                );
            }
        }
        InlineType::Emphasis => {
            for c in &node.children {
                append_inline(
                    job, c, theme, font_size, text_color, link_color, bold, true, strike,
                    highlight, language,
                );
            }
        }
        InlineType::Strikethrough => {
            for c in &node.children {
                append_inline(
                    job, c, theme, font_size, text_color, link_color, bold, italic, true,
                    highlight, language,
                );
            }
        }
        InlineType::Highlight => {
            for c in &node.children {
                append_inline(
                    job, c, theme, font_size, text_color, link_color, bold, italic, strike, true,
                    language,
                );
            }
        }
        InlineType::Link => {
            for c in &node.children {
                append_inline(
                    job, c, theme, font_size, link_color, link_color, bold, italic, strike,
                    highlight, language,
                );
            }
        }
        _ => {
            if !node.text.is_empty() {
                job.append(&node.text, 0.0, fmt);
            }
            for c in &node.children {
                append_inline(
                    job, c, theme, font_size, text_color, link_color, bold, italic, strike,
                    highlight, language,
                );
            }
        }
    }
}

fn fade_color(c: Color32, scale: f32) -> Color32 {
    if scale >= 0.99 {
        return c;
    }
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (f32::from(c.a()) * scale) as u8)
}

fn emphasize_color(c: Color32, is_dark: bool) -> Color32 {
    if is_dark {
        Color32::from_rgba_unmultiplied(
            c.r().saturating_add(30),
            c.g().saturating_add(30),
            c.b().saturating_add(30),
            c.a(),
        )
    } else {
        Color32::from_rgba_unmultiplied(
            c.r().saturating_sub(25),
            c.g().saturating_sub(25),
            c.b().saturating_sub(25),
            c.a(),
        )
    }
}
