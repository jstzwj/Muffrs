//! Left sidebar (Outline, File Tree, Folder Search) —
//! mirrors `G:\github\Muffin\src\app\SidebarWidget.*` and `WorkspaceSearch.*`.

use std::fs;
use std::path::{Path, PathBuf};

use egui::{RichText, ScrollArea, Ui};
use muffrs_core::document::OutlineItem;

use crate::i18n::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SidebarTab {
    #[default]
    Outline,
    Files,
    Search,
}

#[derive(Debug, Clone)]
pub struct SearchHit {
    pub path: PathBuf,
    pub line_number: usize,
    pub preview: String,
}

#[derive(Debug, Clone, Default)]
pub struct SidebarState {
    pub active_tab: SidebarTab,
    pub workspace_root: Option<PathBuf>,
    pub search_query: String,
    pub search_hits: Vec<SearchHit>,
    pub file_cache: Vec<PathBuf>,
}

impl SidebarState {
    pub fn set_workspace(&mut self, root: Option<PathBuf>) {
        self.workspace_root = root;
        self.refresh_file_cache();
    }

    pub fn refresh_file_cache(&mut self) {
        self.file_cache.clear();
        if let Some(root) = &self.workspace_root {
            collect_text_files(root, &mut self.file_cache, 0, 500);
        }
    }

    pub fn run_search(&mut self) {
        self.search_hits.clear();
        let needle = self.search_query.trim();
        if needle.is_empty() {
            return;
        }
        let needle_lower = needle.to_ascii_lowercase();
        for path in &self.file_cache {
            let Ok(content) = fs::read_to_string(path) else {
                continue;
            };
            for (idx, line) in content.lines().enumerate() {
                if line.to_ascii_lowercase().contains(&needle_lower) {
                    self.search_hits.push(SearchHit {
                        path: path.clone(),
                        line_number: idx + 1,
                        preview: line.trim().chars().take(90).collect(),
                    });
                    if self.search_hits.len() >= 200 {
                        return;
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum SidebarAction {
    JumpToBlock(usize, usize),
    OpenFile(PathBuf),
    OpenFolderDialog,
    CreateNewFileInFolder(PathBuf),
}

pub fn show_sidebar(
    ui: &mut Ui,
    state: &mut SidebarState,
    outline: &[OutlineItem],
    active_file: Option<&Path>,
    lang: &str,
) -> Option<SidebarAction> {
    let mut action = None;

    ui.horizontal(|ui| {
        ui.selectable_value(
            &mut state.active_tab,
            SidebarTab::Outline,
            tr(lang, "Outline"),
        );
        ui.selectable_value(&mut state.active_tab, SidebarTab::Files, tr(lang, "Files"));
        ui.selectable_value(
            &mut state.active_tab,
            SidebarTab::Search,
            tr(lang, "Search"),
        );
    });
    ui.separator();

    match state.active_tab {
        SidebarTab::Outline => {
            ScrollArea::vertical()
                .id_salt("outline_scroll")
                .show(ui, |ui| {
                    if outline.is_empty() {
                        ui.weak(tr(lang, "No headings in document"));
                    } else {
                        for item in outline {
                            let indent = f32::from(item.level.saturating_sub(1)) * 12.0;
                            ui.horizontal(|ui| {
                                ui.add_space(indent);
                                let label = if item.title.is_empty() {
                                    tr(lang, "Untitled")
                                } else {
                                    item.title.clone()
                                };
                                if ui
                                    .selectable_label(
                                        false,
                                        RichText::new(label).size(if item.level == 1 {
                                            13.5
                                        } else {
                                            12.5
                                        }),
                                    )
                                    .clicked()
                                {
                                    action = Some(SidebarAction::JumpToBlock(
                                        item.block_index,
                                        item.range.start,
                                    ));
                                }
                            });
                        }
                    }
                });
        }
        SidebarTab::Files => {
            if let Some(root) = state.workspace_root.clone() {
                ui.horizontal(|ui| {
                    let folder_name = root
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| root.display().to_string());
                    ui.strong(folder_name);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button("↻")
                            .on_hover_text(tr(lang, "Refresh Files"))
                            .clicked()
                        {
                            state.refresh_file_cache();
                        }
                        if ui
                            .small_button("+")
                            .on_hover_text(tr(lang, "New File"))
                            .clicked()
                        {
                            action = Some(SidebarAction::CreateNewFileInFolder(root.clone()));
                        }
                    });
                });
                ui.separator();
                ScrollArea::vertical()
                    .id_salt("files_scroll")
                    .show(ui, |ui| {
                        render_dir_tree(ui, &root, active_file, 0, &mut action);
                    });
            } else {
                ui.vertical_centered(|ui| {
                    ui.add_space(24.0);
                    ui.weak(tr(lang, "No folder open"));
                    ui.add_space(8.0);
                    if ui.button(tr(lang, "Open Folder...")).clicked() {
                        action = Some(SidebarAction::OpenFolderDialog);
                    }
                });
            }
        }
        SidebarTab::Search => {
            if state.workspace_root.is_none() {
                ui.weak(tr(lang, "Open a folder to search its contents."));
                if ui.button(tr(lang, "Open Folder...")).clicked() {
                    action = Some(SidebarAction::OpenFolderDialog);
                }
            } else {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut state.search_query)
                        .hint_text(tr(lang, "Search contents…"))
                        .desired_width(f32::INFINITY),
                );
                if resp.changed()
                    || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                {
                    state.run_search();
                }
                ui.separator();
                ScrollArea::vertical()
                    .id_salt("search_scroll")
                    .show(ui, |ui| {
                        if state.search_query.trim().is_empty() {
                            ui.weak(tr(
                                lang,
                                "Search text files in this folder and its subfolders.",
                            ));
                        } else if state.search_hits.is_empty() {
                            ui.weak(tr(lang, "No matches found."));
                        } else {
                            for hit in &state.search_hits {
                                let fname = hit
                                    .path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_default();
                                let label =
                                    format!("{fname}:{} — {}", hit.line_number, hit.preview);
                                if ui.selectable_label(false, label).clicked() {
                                    action = Some(SidebarAction::OpenFile(hit.path.clone()));
                                }
                            }
                        }
                    });
            }
        }
    }

    action
}

fn render_dir_tree(
    ui: &mut Ui,
    dir: &Path,
    active_file: Option<&Path>,
    depth: usize,
    action: &mut Option<SidebarAction>,
) {
    if depth > 6 {
        return;
    }
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for entry in read_dir.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }
        if path.is_dir() {
            dirs.push((name, path));
        } else {
            files.push((name, path));
        }
    }
    dirs.sort_by_key(|a| a.0.to_lowercase());
    files.sort_by_key(|a| a.0.to_lowercase());

    // Folders always listed first (matching Muffin's file tree rule).
    for (name, path) in dirs {
        egui::CollapsingHeader::new(format!("📁 {name}"))
            .id_salt(path.display().to_string())
            .default_open(depth == 0)
            .show(ui, |ui| {
                render_dir_tree(ui, &path, active_file, depth + 1, action);
            });
    }

    for (name, path) in files {
        let is_selected = active_file.is_some_and(|f| f == path);
        if ui
            .selectable_label(is_selected, format!("📄 {name}"))
            .clicked()
        {
            *action = Some(SidebarAction::OpenFile(path));
        }
    }
}

fn collect_text_files(dir: &Path, out: &mut Vec<PathBuf>, depth: usize, limit: usize) {
    if depth > 6 || out.len() >= limit {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= limit {
            return;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }
        if path.is_dir() {
            collect_text_files(&path, out, depth + 1, limit);
        } else if is_likely_markdown_or_text(&path) {
            out.push(path);
        }
    }
}

fn is_likely_markdown_or_text(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "md" | "markdown" | "mdown" | "mkd" | "txt" | "rst" | "json" | "toml" | "yaml" | "yml"
    )
}
