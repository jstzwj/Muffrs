//! Editor surface (WYSIWYG, Source, Split) and Find/Replace bar —
//! mirrors `G:\github\Muffin\src\editor\`.

use egui::{Color32, CornerRadius, Frame, Margin, RichText, ScrollArea, Stroke, TextEdit, Ui};
use muffrs_core::edit::toggle_task_checkbox;
use muffrs_core::io::AppPreferences;
use muffrs_core::projection::{block_index_at_offset, clamp_to_char_boundary};
use muffrs_core::theme::ThemeDefinition;
use regex::RegexBuilder;

use crate::render::{BlockRenderContext, RenderAction, render_block, to_color32};
use crate::tab::{DocumentTab, EditorViewMode};

/// Renders the optional Find & Replace bar docked at the top of the editor surface.
pub fn show_find_bar(ui: &mut Ui, tab: &mut DocumentTab) {
    if !tab.find_bar.visible {
        return;
    }

    Frame::NONE
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Find:");
                let resp = ui.add(
                    TextEdit::singleline(&mut tab.find_bar.query)
                        .hint_text("Search text...")
                        .desired_width(220.0),
                );
                if resp.changed() {
                    recompute_matches(tab);
                }
                if ui
                    .checkbox(&mut tab.find_bar.case_sensitive, "Aa")
                    .changed()
                {
                    recompute_matches(tab);
                }
                if ui.checkbox(&mut tab.find_bar.use_regex, ".*").changed() {
                    recompute_matches(tab);
                }
                if let Some(err) = &tab.find_bar.regex_error {
                    ui.label(RichText::new(err).color(Color32::from_rgb(207, 34, 46)));
                } else if !tab.find_bar.query.is_empty() {
                    ui.weak(format!("{} matches", tab.find_bar.total_matches));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("✕").clicked() {
                        tab.find_bar.visible = false;
                    }
                });
            });

            if tab.find_bar.show_replace && !tab.session.is_locked() {
                ui.horizontal(|ui| {
                    ui.label("Replace:");
                    ui.add(
                        TextEdit::singleline(&mut tab.find_bar.replacement)
                            .hint_text("Replacement...")
                            .desired_width(220.0),
                    );
                    if ui.button("Replace All").clicked() {
                        replace_all_matches(tab);
                        recompute_matches(tab);
                    }
                });
            }
        });
    ui.separator();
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
                    ui.label(RichText::new("🔒 Editing is locked (read-only)").strong());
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
    Frame::NONE
        .fill(bg)
        .inner_margin(Margin::symmetric(20, 14))
        .show(ui, |ui| {
            ScrollArea::vertical()
                .id_salt(("source_scroll", tab.id))
                .show(ui, |ui| {
                    let mut buffer = tab.session.source().to_string();
                    let locked = tab.session.is_locked();
                    let output = TextEdit::multiline(&mut buffer)
                        .code_editor()
                        .font(egui::FontId::monospace(prefs.font_size_px * 0.94))
                        .frame(Frame::NONE)
                        .interactive(!locked)
                        .desired_width(f32::INFINITY)
                        .desired_rows(30)
                        .show(ui);

                    if !locked && output.response.changed() {
                        tab.session.set_source(buffer);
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
                });
        });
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
                                ui.weak("Empty document.");
                            } else {
                                let mut draft = tab.session.source().to_string();
                                let resp = ui.add(
                                    TextEdit::multiline(&mut draft)
                                        .hint_text("Start writing Markdown...")
                                        .frame(Frame::NONE)
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(12),
                                );
                                if resp.changed() {
                                    tab.session.set_source(draft);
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
                                                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                                    exit_block_edit = true;
                                                }
                                            });
                                        ui.weak("Editing block Markdown — press Esc to finish");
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
                                    .small_button("+ Add Paragraph")
                                    .on_hover_text(
                                        "Append a new block or double-click any block to edit",
                                    )
                                    .clicked()
                            {
                                let mut next = tab.session.source().to_string();
                                if !next.ends_with("\n\n") {
                                    next.push_str("\n\n");
                                }
                                next.push_str("New paragraph");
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
            tab.session.set_source(updated);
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
            tab.find_bar.total_matches = re.find_iter(tab.session.source()).count();
        }
        Err(err) => {
            tab.find_bar.regex_error = Some(err.to_string());
        }
    }
}

fn replace_all_matches(tab: &mut DocumentTab) {
    if tab.find_bar.query.is_empty() {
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
