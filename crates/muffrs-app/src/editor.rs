//! Editor surface (WYSIWYG, Source, Split) and Find/Replace bar —
//! mirrors `G:\github\Muffin\src\editor\`.

use std::path::Path;
use std::sync::Arc;

use egui::text::{CCursor, CCursorRange};
use egui::{
    Color32, CornerRadius, FontId, Frame, Galley, Key, Margin, Modifiers, RichText, ScrollArea,
    Stroke, TextEdit, TextFormat, Ui,
};
use muffrs_core::edit::toggle_task_checkbox;
use muffrs_core::highlight::{MarkdownStyle, highlight_markdown};
use muffrs_core::io::AppPreferences;
use muffrs_core::projection::{block_index_at_offset, clamp_to_char_boundary};
use muffrs_core::theme::ThemeDefinition;
use regex::RegexBuilder;

use crate::i18n::{label_with_colon, tr};
use crate::render::{BlockRenderContext, RenderAction, render_block, to_color32};
use crate::tab::{DocumentTab, EditorViewMode, MatchRange};

/// Renders the optional Find & Replace bar docked at the top of the editor surface.
pub fn show_find_bar(ui: &mut Ui, tab: &mut DocumentTab, lang: &str) {
    if !tab.find_bar.visible {
        return;
    }

    let mut next = false;
    let mut previous = false;
    let mut close = false;
    let mut replace_one = false;
    let mut replace_all = false;
    let mut query_has_focus = false;

    Frame::NONE
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(label_with_colon(lang, "Find"));
                let resp = ui.add(
                    TextEdit::singleline(&mut tab.find_bar.query)
                        .hint_text(tr(lang, "Search text..."))
                        .desired_width(220.0),
                );
                query_has_focus = resp.has_focus();
                if tab.find_bar.focus_query {
                    resp.request_focus();
                    tab.find_bar.focus_query = false;
                }
                if resp.changed() {
                    recompute_matches(tab);
                }
                if ui
                    .checkbox(&mut tab.find_bar.case_sensitive, "Aa")
                    .on_hover_text(tr(lang, "Case sensitive"))
                    .changed()
                {
                    recompute_matches(tab);
                }
                if ui
                    .checkbox(&mut tab.find_bar.use_regex, ".*")
                    .on_hover_text(tr(lang, "Regular expression"))
                    .changed()
                {
                    recompute_matches(tab);
                }
                if let Some(err) = &tab.find_bar.regex_error {
                    ui.label(
                        RichText::new(tr(lang, "Invalid regular expression"))
                            .color(Color32::from_rgb(207, 34, 46)),
                    )
                    .on_hover_text(err);
                } else if !tab.find_bar.query.is_empty() {
                    let position = if tab.find_bar.selected {
                        tab.find_bar.current_match + 1
                    } else {
                        0
                    };
                    ui.weak(format!("{position} / {}", tab.find_bar.total_matches));
                    if ui
                        .small_button("↑")
                        .on_hover_text(tr(lang, "Find Previous"))
                        .clicked()
                    {
                        previous = true;
                    }
                    if ui
                        .small_button("↓")
                        .on_hover_text(tr(lang, "Find Next"))
                        .clicked()
                    {
                        next = true;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("✕")
                        .on_hover_text(tr(lang, "Close"))
                        .clicked()
                    {
                        close = true;
                    }
                });
            });

            if tab.find_bar.show_replace && !tab.session.is_locked() {
                ui.horizontal(|ui| {
                    ui.label(label_with_colon(lang, "Replace"));
                    let resp = ui.add(
                        TextEdit::singleline(&mut tab.find_bar.replacement)
                            .hint_text(tr(lang, "Replace with…"))
                            .desired_width(220.0),
                    );
                    if ui.button(tr(lang, "Replace")).clicked() {
                        replace_one = true;
                    }
                    if ui.button(tr(lang, "Replace All")).clicked() {
                        replace_all = true;
                    }
                    let _ = resp;
                });
            }
        });
    ui.separator();

    let enter = ui.input(|i| i.key_pressed(Key::Enter));
    let shift = ui.input(|i| i.modifiers.shift);
    let escape = ui.input(|i| i.key_pressed(Key::Escape));
    let f3 = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F3));
    let shift_f3 = ui.input_mut(|i| i.consume_key(Modifiers::NONE | Modifiers::SHIFT, Key::F3));

    if close || escape {
        tab.find_bar.visible = false;
        return;
    }
    if next || (enter && !shift && query_has_focus) || f3 {
        jump_to_match(tab, true);
    }
    if previous || (enter && shift && query_has_focus) || shift_f3 {
        jump_to_match(tab, false);
    }
    if replace_one {
        replace_current_match(tab);
        recompute_matches(tab);
        jump_to_match(tab, true);
    }
    if replace_all {
        replace_all_matches(tab);
        recompute_matches(tab);
    }
}

fn jump_to_match(tab: &mut DocumentTab, forward: bool) {
    if let Some(range) = tab.find_bar.next_index(forward) {
        tab.cursor_offset = range.start;
        tab.editing_block_index = None;
        if tab.view_mode == EditorViewMode::Wysiwyg {
            tab.scroll_to_block = block_index_at_offset(tab.session.document(), range.start);
        }
    }
}

/// Renders the active tab's editor surface in WYSIWYG, Source, or Split mode.
pub fn show_editor_surface(
    ui: &mut Ui,
    tab: &mut DocumentTab,
    theme: &ThemeDefinition,
    prefs: &AppPreferences,
) {
    if tab.session.is_locked() {
        Frame::NONE
            .fill(to_color32(theme.colors.selected))
            .inner_margin(Margin::symmetric(12, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr(
                            &prefs.ui_language,
                            "Editing is locked. Unlock editing to change this document.",
                        ))
                        .strong(),
                    );
                });
            });
    }

    match tab.view_mode {
        EditorViewMode::Wysiwyg => {
            show_wysiwyg_canvas(ui, tab, theme, prefs);
        }
        EditorViewMode::Source => {
            show_source_editor(ui, tab, theme, prefs);
        }
        EditorViewMode::Split => {
            let total_w = ui.available_width();
            let half_w = (total_w - 8.0).max(200.0) * 0.5;
            ui.columns(2, |cols| {
                cols[0].set_max_width(half_w);
                show_source_editor(&mut cols[0], tab, theme, prefs);
                cols[1].set_max_width(half_w);
                show_wysiwyg_canvas(&mut cols[1], tab, theme, prefs);
            });
        }
    }
}

fn show_source_editor(
    ui: &mut Ui,
    tab: &mut DocumentTab,
    theme: &ThemeDefinition,
    prefs: &AppPreferences,
) {
    let bg = to_color32(theme.colors.background);
    let font_size = prefs.font_size_px * 0.94;
    let matches = tab.find_bar.matches.clone();
    let current_match = tab.find_bar.current_match;
    let selected = tab.find_bar.selected;
    let find_visible = tab.find_bar.visible;
    let theme_for_layout = theme.clone();

    Frame::NONE
        .fill(bg)
        .inner_margin(Margin::symmetric(20, 14))
        .show(ui, |ui| {
            ScrollArea::vertical()
                .id_salt(("source_scroll", tab.id))
                .show(ui, |ui| {
                    let mut buffer = tab.session.source().to_string();
                    let locked = tab.session.is_locked();
                    let mut layouter =
                        |ui: &Ui, text: &dyn egui::TextBuffer, wrap_width: f32| -> Arc<Galley> {
                            let mut job = source_layout_job(
                                ui,
                                text.as_str(),
                                &theme_for_layout,
                                font_size,
                                &matches,
                                current_match,
                                selected && find_visible,
                            );
                            job.wrap.max_width = wrap_width;
                            ui.ctx().fonts_mut(|fonts| fonts.layout_job(job))
                        };
                    let output = TextEdit::multiline(&mut buffer)
                        .code_editor()
                        .font(FontId::monospace(font_size))
                        .frame(Frame::NONE)
                        .interactive(!locked)
                        .desired_width(f32::INFINITY)
                        .desired_rows(30)
                        .layouter(&mut layouter)
                        .show(ui);

                    if !locked && output.response.changed() {
                        tab.session.set_source_typing(buffer);
                        recompute_matches(tab);
                    }
                    if let Some(range) = output.cursor_range {
                        let char_idx: usize = range.primary.index.into();
                        let byte_off = tab
                            .session
                            .source()
                            .char_indices()
                            .nth(char_idx)
                            .map_or(tab.session.source().len(), |(b, _)| b);
                        tab.cursor_offset = byte_off;
                    }
                    if tab.find_bar.focus_match {
                        if let Some(range) = tab.find_bar.current_range() {
                            let char_idx = tab.session.source()[..range.start].chars().count();
                            let mut state = output.state;
                            state
                                .cursor
                                .set_char_range(Some(CCursorRange::one(CCursor::new(char_idx))));
                            state.store(ui.ctx(), output.response.id);
                            output.response.request_focus();
                        }
                        tab.find_bar.focus_match = false;
                    }
                });
        });
}

fn source_layout_job(
    ui: &Ui,
    text: &str,
    theme: &ThemeDefinition,
    font_size: f32,
    matches: &[MatchRange],
    current_match: usize,
    highlight_matches: bool,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let spans = highlight_markdown(text);
    let mut cursor = 0;
    for span in spans {
        if span.range.start > cursor {
            let fmt = markdown_format(MarkdownStyle::default(), theme, font_size);
            job.append(&text[cursor..span.range.start], 0.0, fmt);
        }
        let fmt = markdown_format(span.style, theme, font_size);
        append_with_matches(
            &mut job,
            text,
            span.range.start..span.range.end,
            fmt,
            if highlight_matches { matches } else { &[] },
            current_match,
            theme,
        );
        cursor = span.range.end;
    }
    if cursor < text.len() {
        let fmt = markdown_format(MarkdownStyle::default(), theme, font_size);
        job.append(&text[cursor..], 0.0, fmt);
    }
    let _ = ui;
    job
}

fn markdown_format(style: MarkdownStyle, theme: &ThemeDefinition, font_size: f32) -> TextFormat {
    let c = &theme.colors;
    let mut fmt = TextFormat {
        font_id: FontId::monospace(font_size),
        color: to_color32(c.text),
        ..Default::default()
    };

    if let Some(level) = style.heading {
        let scale = 1.0 + f32::from(level.saturating_sub(1)) * 0.04;
        fmt.font_id = FontId::monospace(font_size * scale);
        fmt.color = if c.is_dark {
            lighten(to_color32(c.text), 22)
        } else {
            darken(to_color32(c.text), 20)
        };
    }
    if style.bold {
        fmt.color = if c.is_dark {
            lighten(to_color32(c.text), 32)
        } else {
            darken(to_color32(c.text), 28)
        };
    }
    if style.italic {
        fmt.italics = true;
    }
    if style.strikethrough {
        fmt.strikethrough = Stroke::new(1.0, to_color32(c.muted));
    }
    if style.highlight {
        fmt.background = to_color32(c.highlight);
    }
    if style.code {
        fmt.background = to_color32(c.code_background);
        fmt.color = to_color32(c.text);
    }
    if style.fence || style.front_matter {
        fmt.color = to_color32(c.muted);
        fmt.background = to_color32(c.code_block_background);
    }
    if style.link {
        fmt.color = to_color32(c.link);
        fmt.underline = Stroke::new(1.0, to_color32(c.link));
    }
    if style.quote {
        fmt.color = to_color32(c.muted);
        fmt.italics = true;
    }
    if style.list_marker {
        fmt.color = to_color32(c.accent);
    }
    if style.math {
        fmt.color = to_color32(c.link);
        fmt.italics = true;
        fmt.background = to_color32(c.code_background);
    }
    if style.html {
        fmt.color = to_color32(c.muted);
    }
    fmt
}

#[allow(clippy::too_many_arguments)]
fn append_with_matches(
    job: &mut egui::text::LayoutJob,
    text: &str,
    range: std::ops::Range<usize>,
    fmt: TextFormat,
    matches: &[MatchRange],
    current_match: usize,
    theme: &ThemeDefinition,
) {
    if range.start >= range.end {
        return;
    }
    let mut cursor = range.start;
    for (idx, hit) in matches.iter().enumerate() {
        if hit.end <= range.start || hit.start >= range.end {
            continue;
        }
        let start = hit.start.max(range.start);
        let end = hit.end.min(range.end);
        if start > cursor {
            job.append(&text[cursor..start], 0.0, fmt.clone());
        }
        let mut hit_fmt = fmt.clone();
        hit_fmt.background = if idx == current_match {
            to_color32(theme.colors.accent)
        } else {
            to_color32(theme.colors.selection)
        };
        hit_fmt.underline = Stroke::new(1.2, to_color32(theme.colors.accent));
        job.append(&text[start..end], 0.0, hit_fmt);
        cursor = end;
    }
    if cursor < range.end {
        job.append(&text[cursor..range.end], 0.0, fmt);
    }
}

fn show_wysiwyg_canvas(
    ui: &mut Ui,
    tab: &mut DocumentTab,
    theme: &ThemeDefinition,
    prefs: &AppPreferences,
) {
    let bg = to_color32(theme.colors.background);
    let max_content_width = prefs
        .content_width
        .max_width_px(theme.typography.max_content_width);
    let active_block = tab
        .editing_block_index
        .or_else(|| block_index_at_offset(tab.session.document(), tab.cursor_offset));
    let locked = tab.session.is_locked();
    let document_dir = tab
        .session
        .file_path()
        .and_then(|path| path.parent().map(Path::to_path_buf));
    let lang = prefs.ui_language.as_str();
    let mut actions: Vec<RenderAction> = Vec::new();
    let mut pending_block_edit: Option<(usize, usize, String)> = None;
    let mut exit_block_edit = false;

    Frame::NONE.fill(bg).show(ui, |ui| {
        ScrollArea::vertical()
            .id_salt(("wysiwyg_scroll", tab.id))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let avail = ui.available_width();
                let content_w = avail.min(max_content_width).max(320.0);
                let side_pad = ((avail - content_w) * 0.5).max(24.0);
                let vertical_pad = if prefs.typewriter_mode { 140.0 } else { 28.0 };

                ui.add_space(vertical_pad);
                ui.horizontal(|ui| {
                    ui.add_space(side_pad);
                    ui.vertical(|ui| {
                        ui.set_width((content_w - 24.0).max(240.0));

                        let blocks = tab.session.document().blocks.clone();
                        if blocks.is_empty() {
                            if locked {
                                ui.weak(tr(lang, "Empty document."));
                            } else {
                                let mut draft = tab.session.source().to_string();
                                let resp = ui.add(
                                    TextEdit::multiline(&mut draft)
                                        .hint_text(tr(lang, "Start writing Markdown..."))
                                        .frame(Frame::NONE)
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(12),
                                );
                                if resp.changed() {
                                    tab.session.set_source_typing(draft);
                                }
                            }
                        } else {
                            let scroll_target = tab.scroll_to_block.take();
                            for (idx, block) in blocks.iter().enumerate() {
                                let is_editing = !locked && tab.editing_block_index == Some(idx);
                                let dimmed = prefs.focus_mode
                                    && active_block.is_some_and(|active| active != idx);

                                let block_resp = ui.scope(|ui| {
                                    if is_editing {
                                        let start = clamp_to_char_boundary(
                                            tab.session.source(),
                                            block.range.start,
                                        );
                                        let end = clamp_to_char_boundary(
                                            tab.session.source(),
                                            block.range.end,
                                        )
                                        .max(start);
                                        let mut snippet =
                                            tab.session.source()[start..end].to_string();

                                        Frame::NONE
                                            .fill(to_color32(theme.colors.code_block_background))
                                            .stroke(Stroke::new(
                                                1.5,
                                                to_color32(theme.colors.accent),
                                            ))
                                            .corner_radius(CornerRadius::same(4))
                                            .inner_margin(Margin::symmetric(8, 6))
                                            .show(ui, |ui| {
                                                let rows = snippet.lines().count().clamp(1, 14);
                                                let te = ui.add(
                                                    TextEdit::multiline(&mut snippet)
                                                        .code_editor()
                                                        .frame(Frame::NONE)
                                                        .desired_width(f32::INFINITY)
                                                        .desired_rows(rows),
                                                );
                                                if te.changed() {
                                                    pending_block_edit =
                                                        Some((start, end, snippet));
                                                }
                                                if ui.input(|i| i.key_pressed(Key::Escape)) {
                                                    exit_block_edit = true;
                                                }
                                            });
                                        ui.weak(tr(
                                            lang,
                                            "Editing block Markdown — press Esc to finish",
                                        ));
                                    } else {
                                        render_block(
                                            ui,
                                            idx,
                                            block,
                                            BlockRenderContext {
                                                theme,
                                                base_font_size: prefs.font_size_px,
                                                dimmed,
                                                locked,
                                                document_dir: document_dir.as_deref(),
                                                language: lang,
                                            },
                                            &mut actions,
                                        );
                                    }
                                });

                                if scroll_target == Some(idx) {
                                    block_resp.response.scroll_to_me(Some(egui::Align::TOP));
                                }
                            }
                            ui.add_space(16.0);
                            if !locked
                                && ui
                                    .small_button(format!("+ {}", tr(lang, "Add Paragraph")))
                                    .on_hover_text(tr(
                                        lang,
                                        "Append a new block or double-click any block to edit",
                                    ))
                                    .clicked()
                            {
                                let mut next = tab.session.source().to_string();
                                if !next.ends_with("\n\n") {
                                    next.push_str("\n\n");
                                }
                                next.push_str(&tr(lang, "New paragraph"));
                                tab.session.set_source(next);
                                tab.editing_block_index =
                                    tab.session.document().blocks.len().checked_sub(1);
                            }
                        }
                    });
                });
                ui.add_space(vertical_pad + 48.0);
            });
    });

    if let Some((start, end, replacement)) = pending_block_edit {
        let mut updated = tab.session.source().to_string();
        if start <= end && end <= updated.len() {
            updated.replace_range(start..end, &replacement);
            tab.session.set_source_typing(updated);
            tab.cursor_offset = start + replacement.len();
        }
    }
    if exit_block_edit {
        tab.editing_block_index = None;
    }

    for action in actions {
        match action {
            RenderAction::EditBlock(idx) => {
                tab.editing_block_index = Some(idx);
                if let Some(block) = tab.session.document().blocks.get(idx) {
                    tab.cursor_offset = block.range.start;
                }
            }
            RenderAction::ToggleTask {
                range_start,
                range_end,
            } => {
                if let Some(updated) =
                    toggle_task_checkbox(tab.session.source(), range_start, range_end)
                {
                    tab.session.set_source(updated);
                }
            }
            RenderAction::OpenLink(url) => {
                let _ = open::that(url);
            }
        }
    }
}

pub fn recompute_matches(tab: &mut DocumentTab) {
    tab.find_bar.regex_error = None;
    tab.find_bar.total_matches = 0;
    tab.find_bar.matches.clear();
    tab.find_bar.current_match = 0;
    tab.find_bar.selected = false;
    tab.find_bar.focus_match = false;
    if tab.find_bar.query.is_empty() {
        return;
    }
    let pattern = if tab.find_bar.use_regex {
        tab.find_bar.query.clone()
    } else {
        regex::escape(&tab.find_bar.query)
    };
    match RegexBuilder::new(&pattern)
        .case_insensitive(!tab.find_bar.case_sensitive)
        .build()
    {
        Ok(re) => {
            for hit in re.find_iter(tab.session.source()) {
                if hit.start() == hit.end() {
                    continue;
                }
                tab.find_bar.matches.push(MatchRange {
                    start: hit.start(),
                    end: hit.end(),
                });
            }
            tab.find_bar.total_matches = tab.find_bar.matches.len();
        }
        Err(err) => {
            tab.find_bar.regex_error = Some(err.to_string());
        }
    }
}

fn replace_current_match(tab: &mut DocumentTab) {
    if tab.session.is_locked() {
        return;
    }
    if !tab.find_bar.selected {
        tab.find_bar.selected = true;
        tab.find_bar.current_match = 0;
    }
    let Some(hit) = tab.find_bar.current_range() else {
        return;
    };
    let mut source = tab.session.source().to_string();
    if hit.start > source.len() || hit.end > source.len() {
        return;
    }
    let replacement = tab.find_bar.replacement.clone();
    source.replace_range(hit.start..hit.end, &replacement);
    tab.cursor_offset = hit.start + replacement.len();
    tab.session.set_source(source);
}

fn replace_all_matches(tab: &mut DocumentTab) {
    if tab.session.is_locked() || tab.find_bar.query.is_empty() {
        return;
    }
    let pattern = if tab.find_bar.use_regex {
        tab.find_bar.query.clone()
    } else {
        regex::escape(&tab.find_bar.query)
    };
    if let Ok(re) = RegexBuilder::new(&pattern)
        .case_insensitive(!tab.find_bar.case_sensitive)
        .build()
    {
        let replaced = re
            .replace_all(tab.session.source(), tab.find_bar.replacement.as_str())
            .into_owned();
        tab.session.set_source(replaced);
    }
}

fn lighten(c: Color32, amount: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(
        c.r().saturating_add(amount),
        c.g().saturating_add(amount),
        c.b().saturating_add(amount),
        c.a(),
    )
}

fn darken(c: Color32, amount: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(
        c.r().saturating_sub(amount),
        c.g().saturating_sub(amount),
        c.b().saturating_sub(amount),
        c.a(),
    )
}
