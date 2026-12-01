//! Main application window — mirrors `G:\github\Muffin\src\app\MainWindow.*`.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{
    Align, Color32, Frame, Key, Layout, Margin, MenuBar, Modifiers, RichText, Stroke, Ui, Window,
};
use muffrs_core::commands::{DynamicMenu, MenuItem, find_command, main_menu_spec};
use muffrs_core::document::{AlertKind, FrontMatterFormat};
use muffrs_core::edit::{
    alert_snippet, front_matter_snippet, insert_block, move_line, set_line_heading, table_snippet,
    toggle_line_prefix, wrap_inline,
};
use muffrs_core::export::{export_themed_html, render_html_fragment};
use muffrs_core::image::{ImageInsertAction, ImageInsertError, apply_image_policy};
use muffrs_core::io::{
    AppPreferences, ApplicationPaths, DraftRecord, DraftStore, FileEncoding, FileStamp, IoError,
    LineEnding, read_text_file, write_text_file,
};
use muffrs_core::parser::{ParseOptions, parse_markdown};
use muffrs_core::projection::line_col_from_offset;
use muffrs_core::theme::{ContentWidth, ThemeDefinition, ThemeManager};

use crate::editor::{recompute_matches, show_editor_surface, show_find_bar};
use crate::i18n::{SUPPORTED_LANGUAGES, help_document, label_with_colon, tr, trf};
use crate::render::{
    BlockRenderContext, RenderAction, apply_theme_to_egui, render_block, to_color32,
};
use crate::session::{SessionState, SessionTab};
use crate::sidebar::{SidebarAction, SidebarState, SidebarTab, show_sidebar};
use crate::tab::{DocumentTab, EditorViewMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HelpTopic {
    QuickStart,
    MarkdownReference,
    Acknowledgements,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum PrefsTab {
    #[default]
    Appearance,
    Editor,
}

pub struct StartupArgs {
    pub files: Vec<PathBuf>,
    pub folder: Option<PathBuf>,
}

pub struct MuffrsApp {
    paths: ApplicationPaths,
    prefs: AppPreferences,
    theme_manager: ThemeManager,
    active_theme: ThemeDefinition,
    tabs: Vec<DocumentTab>,
    active_tab: usize,
    next_tab_id: u64,
    sidebar: SidebarState,
    always_on_top: bool,
    show_quick_open: bool,
    quick_open_query: String,
    show_preferences: bool,
    prefs_tab: PrefsTab,
    show_about: bool,
    show_stats_popup: bool,
    help_topic: Option<HelpTopic>,
    status_message: Option<String>,
    last_applied_theme_key: (String, u16),
    drafts: DraftStore,
    pending_recovery: Vec<DraftRecord>,
    show_recovery: bool,
    last_autosave: Instant,
    last_disk_autosave: Instant,
    last_external_check: Instant,
    pending_close: Option<usize>,
    pending_quit: bool,
}

impl MuffrsApp {
    pub fn new(cc: &eframe::CreationContext<'_>, startup: StartupArgs) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);

        let paths = ApplicationPaths::resolve();
        let _ = paths.ensure_dirs();
        let prefs = AppPreferences::load(&paths);
        let theme_manager = ThemeManager::new(Some(paths.themes_dir.clone()));
        let active_theme = theme_manager.load(&prefs.theme_id);
        apply_theme_to_egui(&cc.egui_ctx, &active_theme, prefs.zoom_percent);
        let drafts = DraftStore::new(paths.drafts_dir.clone());

        let mut app = Self {
            paths,
            last_applied_theme_key: (active_theme.id.clone(), prefs.zoom_percent),
            prefs,
            theme_manager,
            active_theme,
            tabs: Vec::new(),
            active_tab: 0,
            next_tab_id: 1,
            sidebar: SidebarState::default(),
            always_on_top: false,
            show_quick_open: false,
            quick_open_query: String::new(),
            show_preferences: false,
            prefs_tab: PrefsTab::Appearance,
            show_about: false,
            show_stats_popup: false,
            help_topic: None,
            status_message: None,
            drafts,
            pending_recovery: Vec::new(),
            show_recovery: false,
            last_autosave: Instant::now(),
            last_disk_autosave: Instant::now(),
            last_external_check: Instant::now(),
            pending_close: None,
            pending_quit: false,
        };

        let has_cli_input = startup.folder.is_some() || !startup.files.is_empty();
        if !has_cli_input && app.prefs.restore_session_on_startup {
            app.restore_session();
        }

        if let Some(folder) = startup.folder {
            app.open_folder(folder);
        }

        for path in startup.files {
            if path.is_dir() {
                app.open_folder(path);
            } else {
                app.open_file_path(path);
            }
        }

        if app.tabs.is_empty() {
            let welcome = help_document(&app.prefs.ui_language, "quick-start").to_string();
            let tab = app.create_tab(welcome, None);
            app.tabs.push(tab);
        }

        app.pending_recovery = app.drafts.load_all();
        let stale: Vec<String> = app
            .pending_recovery
            .iter()
            .filter(|draft| {
                if let Some(tab) = app.tabs.iter().find(|tab| tab.draft_id == draft.id)
                    && (!tab.session.is_modified() || tab.session.source() == draft.source)
                {
                    return true;
                }
                draft.original_path.as_ref().is_some_and(|path| {
                    app.tabs.iter().any(|tab| {
                        tab.session.file_path() == Some(path) && !tab.session.is_modified()
                    })
                })
            })
            .map(|draft| draft.id.clone())
            .collect();
        for id in &stale {
            let _ = app.drafts.remove(id);
        }
        app.pending_recovery
            .retain(|draft| !stale.contains(&draft.id));
        app.show_recovery = !app.pending_recovery.is_empty();

        app
    }

    /// Restores tabs, workspace, view modes, and cursor positions from the last session.
    fn restore_session(&mut self) {
        let Some(session) = SessionState::load(&self.paths) else {
            return;
        };
        if let Some(workspace) = session.workspace.clone() {
            self.sidebar.set_workspace(Some(workspace));
        }
        self.prefs.show_sidebar = session.show_sidebar;
        self.sidebar.active_tab = match session.sidebar_tab.as_str() {
            "Files" => SidebarTab::Files,
            "Search" => SidebarTab::Search,
            _ => SidebarTab::Outline,
        };

        for saved in session.tabs {
            let mut tab = if let Some(path) = saved.path {
                match read_text_file(&path) {
                    Ok(loaded) => {
                        let tab = DocumentTab::new_with_encoding(
                            self.next_tab_id,
                            loaded.text,
                            Some(path),
                            loaded.encoding,
                        );
                        self.next_tab_id += 1;
                        tab
                    }
                    Err(_) => continue,
                }
            } else {
                let mut tab = self.create_tab(saved.unsaved_source.unwrap_or_default(), None);
                if saved.modified {
                    tab.session.mark_modified();
                }
                tab
            };
            tab.view_mode = saved.view_mode;
            tab.cursor_offset = saved.cursor_offset;
            self.apply_tab_preferences(&mut tab);
            self.tabs.push(tab);
        }
        if !self.tabs.is_empty() {
            self.active_tab = session.active_index.min(self.tabs.len() - 1);
        }
    }

    /// Captures the current window state for next-startup restoration.
    fn capture_session(&self) -> SessionState {
        let tabs = self
            .tabs
            .iter()
            .filter_map(|tab| {
                let path = tab.session.file_path().cloned();
                let unsaved_source = if path.is_none() {
                    Some(tab.session.source().to_string())
                } else {
                    None
                };
                if path.is_none()
                    && !tab.session.is_modified()
                    && unsaved_source.as_deref() == Some("")
                {
                    return None;
                }
                Some(SessionTab {
                    path,
                    unsaved_source,
                    view_mode: tab.view_mode,
                    cursor_offset: tab.cursor_offset,
                    modified: tab.session.is_modified(),
                })
            })
            .collect();
        SessionState {
            workspace: self.sidebar.workspace_root.clone(),
            active_index: self.active_tab,
            sidebar_tab: format!("{:?}", self.sidebar.active_tab),
            show_sidebar: self.prefs.show_sidebar,
            tabs,
        }
    }

    fn persist_session(&self) {
        let mut session = self.capture_session();
        session.sanitize();
        let _ = session.save(&self.paths);
    }

    /// Writes recovery drafts for every modified tab.
    fn save_drafts(&mut self) {
        let drafts: Vec<DraftRecord> = self
            .tabs
            .iter()
            .filter(|tab| tab.session.is_modified())
            .map(|tab| {
                DraftRecord::new(
                    tab.draft_id.clone(),
                    tab.session.file_path().cloned(),
                    tab.session.display_name(),
                    tab.session.source(),
                    tab.cursor_offset,
                )
            })
            .collect();
        for draft in drafts {
            let _ = self.drafts.save(&draft);
        }
    }

    fn recover_draft(&mut self, idx: usize) {
        if idx >= self.pending_recovery.len() {
            return;
        }
        let draft = self.pending_recovery.remove(idx);
        let _ = self.drafts.remove(&draft.id);
        let display_title = if draft.original_path.is_none() {
            self.t("Untitled")
        } else {
            draft.title.clone()
        };

        if let Some(path) = draft.original_path.as_ref()
            && let Some(pos) = self
                .tabs
                .iter()
                .position(|tab| tab.session.file_path() == Some(path))
        {
            let tab = &mut self.tabs[pos];
            tab.session.set_source(draft.source);
            tab.session.mark_modified();
            tab.cursor_offset = draft.cursor_offset.min(tab.session.source().len());
            tab.editing_block_index = None;
            self.active_tab = pos;
            self.status_message = Some(self.tf("Recovered %1", &[&display_title]));
            self.show_recovery = !self.pending_recovery.is_empty();
            return;
        }

        let mut tab = self.create_tab(draft.source, draft.original_path);
        tab.session.mark_modified();
        tab.cursor_offset = draft.cursor_offset.min(tab.session.source().len());
        self.tabs.push(tab);
        self.active_tab = self.tabs.len() - 1;
        self.status_message = Some(self.tf("Recovered %1", &[&display_title]));
        self.show_recovery = !self.pending_recovery.is_empty();
    }

    fn create_tab(&mut self, source: String, path: Option<PathBuf>) -> DocumentTab {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let mut tab = DocumentTab::new(id, source, path);
        self.apply_tab_preferences(&mut tab);
        tab
    }

    fn create_tab_with_encoding(
        &mut self,
        source: String,
        path: Option<PathBuf>,
        encoding: FileEncoding,
    ) -> DocumentTab {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let mut tab = DocumentTab::new_with_encoding(id, source, path, encoding);
        self.apply_tab_preferences(&mut tab);
        tab
    }

    fn apply_tab_preferences(&self, tab: &mut DocumentTab) {
        let mut opts = tab.session.parse_options().clone();
        opts.smart_punctuation = self.prefs.smart_punctuation;
        opts.single_newline_hard_break = self.prefs.single_newline_hard_break;
        tab.session.set_parse_options(opts);
        if let Some(path) = tab.session.file_path() {
            tab.last_stamp = FileStamp::read(path);
        }
    }

    fn current_tab(&self) -> &DocumentTab {
        &self.tabs[self.active_tab.min(self.tabs.len().saturating_sub(1))]
    }

    fn current_tab_mut(&mut self) -> &mut DocumentTab {
        let idx = self.active_tab.min(self.tabs.len().saturating_sub(1));
        &mut self.tabs[idx]
    }

    fn t(&self, key: &str) -> String {
        tr(&self.prefs.ui_language, key)
    }

    fn tf(&self, key: &str, args: &[&dyn std::fmt::Display]) -> String {
        trf(&self.prefs.ui_language, key, args)
    }

    fn open_folder(&mut self, folder: PathBuf) {
        let folder = std::path::absolute(&folder).unwrap_or(folder);
        self.sidebar.set_workspace(Some(folder));
        self.sidebar.active_tab = SidebarTab::Files;
        self.prefs.show_sidebar = true;
    }

    fn open_file_path(&mut self, path: PathBuf) {
        let path = std::path::absolute(&path).unwrap_or(path);
        if let Some(existing) = self
            .tabs
            .iter()
            .position(|t| t.session.file_path().is_some_and(|p| p == &path))
        {
            self.active_tab = existing;
            return;
        }
        match read_text_file(&path) {
            Ok(loaded) => {
                let tab =
                    self.create_tab_with_encoding(loaded.text, Some(path.clone()), loaded.encoding);
                self.tabs.push(tab);
                self.active_tab = self.tabs.len() - 1;
                self.prefs.record_recent_file(path);
                let _ = self.prefs.save(&self.paths);
                self.status_message = None;
            }
            Err(err) => {
                let message = localized_io_error(&self.prefs.ui_language, &err);
                self.status_message = Some(self.tf("Failed to open file: %1", &[&message]));
            }
        }
    }

    fn save_tab(&mut self, idx: usize, save_as: bool) {
        let current_path = self.tabs[idx].session.file_path().cloned();
        let suggested_name = if current_path.is_none() {
            "Untitled.md".to_string()
        } else {
            self.tabs[idx].session.display_name()
        };
        let target_path = if save_as || current_path.is_none() {
            rfd::FileDialog::new()
                .set_title(self.t("Save As..."))
                .add_filter(
                    tr(&self.prefs.ui_language, "Markdown files"),
                    &["md", "markdown", "txt"],
                )
                .set_file_name(suggested_name)
                .save_file()
        } else {
            current_path
        };

        let Some(path) = target_path else {
            return;
        };

        let line_ending = self.tabs[idx].session.line_ending();
        let trailing = self.prefs.ensure_trailing_newline;
        let encoding = self.tabs[idx].session.encoding();
        let old_draft_id = self.tabs[idx].draft_id.clone();
        match write_text_file(
            &path,
            self.tabs[idx].session.source(),
            line_ending,
            trailing,
            encoding,
        ) {
            Ok(()) => {
                let tab = &mut self.tabs[idx];
                tab.session.set_file_path(Some(path.clone()));
                tab.session.mark_saved();
                tab.refresh_draft_id();
                tab.last_stamp = FileStamp::read(&path);
                tab.external_change = false;
                tab.external_stamp = None;
                let _ = self.drafts.remove(&old_draft_id);
                let _ = self.drafts.remove(&tab.draft_id);
                self.prefs.record_recent_file(path.clone());
                let _ = self.prefs.save(&self.paths);
                self.status_message = Some(self.tf("Saved %1", &[&path.display()]));
            }
            Err(err) => {
                let message = localized_io_error(&self.prefs.ui_language, &err);
                self.status_message = Some(self.tf("Save failed: %1", &[&message]));
            }
        }
    }

    fn request_close_tab(&mut self, idx: usize) {
        if idx < self.tabs.len() && self.tabs[idx].session.is_modified() {
            self.pending_close = Some(idx);
        } else {
            self.remove_tab(idx);
        }
    }

    fn remove_tab(&mut self, idx: usize) {
        if self.tabs.len() <= 1 {
            if let Some(old) = self.tabs.first() {
                let _ = self.drafts.remove(&old.draft_id);
            }
            self.tabs[0] = self.create_tab(String::new(), None);
            self.active_tab = 0;
            return;
        }
        let tab = self.tabs.remove(idx);
        let _ = self.drafts.remove(&tab.draft_id);
        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        } else if self.active_tab > idx {
            self.active_tab -= 1;
        }
    }

    /// Handles images and documents dropped onto the window.
    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .collect()
        });
        for path in dropped {
            if is_image_path(&path) {
                self.insert_image_from_path(path);
            } else if path.is_dir() {
                self.open_folder(path);
            } else {
                self.open_file_path(path);
            }
        }
    }

    fn insert_image_from_path(&mut self, path: PathBuf) {
        let document_path = self.current_tab().session.file_path().cloned();
        let mut policy = self.prefs.image_policy.clone();
        if document_path.is_none() && !matches!(policy.action, ImageInsertAction::NoAction) {
            policy.action = ImageInsertAction::NoAction;
        }
        match apply_image_policy(&path, document_path.as_deref(), &policy) {
            Ok(insertion) => {
                let alt = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "image".to_string());
                let snippet = format!("![{alt}]({})", insertion.markdown_path);
                self.apply_source_transform(|source, cursor| {
                    insert_block(source, cursor, &snippet)
                });
                self.status_message = Some(if let Some(target) = insertion.copied_to {
                    self.tf("Inserted image from %1", &[&target.display()])
                } else {
                    self.tf("Inserted image %1", &[&insertion.markdown_path])
                });
            }
            Err(err) => {
                let message = localized_image_error(&self.prefs.ui_language, &err);
                self.status_message = Some(self.tf("Image insertion failed: %1", &[&message]));
            }
        }
    }

    /// Writes recovery drafts every few seconds and performs opt-in disk autosave.
    fn autosave_tick(&mut self, ctx: &egui::Context) {
        if self.last_autosave.elapsed() >= Duration::from_secs(8) {
            self.last_autosave = Instant::now();
            self.save_drafts();
        }

        let interval = Duration::from_secs(self.prefs.autosave_interval_seconds.max(5));
        if self.prefs.autosave_enabled && self.last_disk_autosave.elapsed() >= interval {
            self.last_disk_autosave = Instant::now();
            let mut saved = 0usize;
            for idx in 0..self.tabs.len() {
                let tab = &self.tabs[idx];
                let Some(path) = tab.session.file_path().cloned() else {
                    continue;
                };
                if !tab.session.is_modified() || tab.external_change {
                    continue;
                }
                let encoding = tab.session.encoding();
                let line_ending = tab.session.line_ending();
                if write_text_file(
                    &path,
                    tab.session.source(),
                    line_ending,
                    self.prefs.ensure_trailing_newline,
                    encoding,
                )
                .is_ok()
                {
                    let tab = &mut self.tabs[idx];
                    tab.session.mark_saved();
                    tab.last_stamp = FileStamp::read(&path);
                    let _ = self.drafts.remove(&tab.draft_id);
                    saved += 1;
                }
            }
            if saved > 0 {
                self.status_message = Some(self.tf("Autosaved %1 file(s)", &[&saved]));
                ctx.request_repaint();
            }
        }
    }

    /// Detects files changed by another process and reloads clean tabs automatically.
    fn check_external_changes(&mut self, ctx: &egui::Context) {
        if self.last_external_check.elapsed() < Duration::from_secs(2) {
            return;
        }
        self.last_external_check = Instant::now();

        for idx in 0..self.tabs.len() {
            let Some(path) = self.tabs[idx].session.file_path().cloned() else {
                continue;
            };
            let Some(stamp) = FileStamp::read(&path) else {
                continue;
            };
            if self.tabs[idx].last_stamp == Some(stamp) {
                continue;
            }
            if self.tabs[idx].session.is_modified() {
                if !self.tabs[idx].external_change {
                    self.tabs[idx].external_change = true;
                    self.tabs[idx].external_stamp = Some(stamp);
                    self.status_message =
                        Some(self.t("This file changed on disk while you have unsaved edits."));
                }
            } else if let Ok(loaded) = read_text_file(&path) {
                let tab = &mut self.tabs[idx];
                let cursor = tab.cursor_offset.min(loaded.text.len());
                tab.session.reload_from_disk(loaded.text, loaded.encoding);
                tab.cursor_offset = cursor;
                tab.last_stamp = Some(stamp);
                tab.external_change = false;
                tab.external_stamp = None;
                ctx.request_repaint();
            }
        }
    }

    fn reload_tab_from_disk(&mut self, idx: usize) {
        let Some(path) = self.tabs[idx].session.file_path().cloned() else {
            return;
        };
        match read_text_file(&path) {
            Ok(loaded) => {
                let tab = &mut self.tabs[idx];
                let cursor = tab.cursor_offset.min(loaded.text.len());
                tab.session.reload_from_disk(loaded.text, loaded.encoding);
                tab.cursor_offset = cursor;
                tab.editing_block_index = None;
                tab.last_stamp = FileStamp::read(&path);
                tab.external_change = false;
                tab.external_stamp = None;
                let _ = self.drafts.remove(&tab.draft_id);
                self.status_message = Some(self.tf("Reloaded %1", &[&path.display()]));
            }
            Err(err) => {
                let message = localized_io_error(&self.prefs.ui_language, &err);
                self.status_message = Some(self.tf("Reload failed: %1", &[&message]));
            }
        }
    }

    fn keep_local_version(&mut self, idx: usize) {
        let tab = &mut self.tabs[idx];
        tab.last_stamp = tab
            .external_stamp
            .take()
            .or_else(|| tab.session.file_path().and_then(|p| FileStamp::read(p)));
        tab.external_change = false;
        self.status_message = Some(self.t("Kept local edits"));
    }

    fn apply_theme(&mut self, ctx: &egui::Context, id: &str) {
        self.active_theme = self.theme_manager.load(id);
        self.prefs.theme_id = self.active_theme.id.clone();
        apply_theme_to_egui(ctx, &self.active_theme, self.prefs.zoom_percent);
        self.last_applied_theme_key = (self.active_theme.id.clone(), self.prefs.zoom_percent);
        let _ = self.prefs.save(&self.paths);
    }

    fn dispatch_command(&mut self, ctx: &egui::Context, id: &str) {
        match id {
            "file.new" => {
                let tab = self.create_tab(String::new(), None);
                self.tabs.push(tab);
                self.active_tab = self.tabs.len() - 1;
            }
            "file.open" => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title(self.t("Open..."))
                    .add_filter(
                        tr(&self.prefs.ui_language, "Markdown and text files"),
                        &["md", "markdown", "mdown", "txt"],
                    )
                    .pick_file()
                {
                    self.open_file_path(path);
                }
            }
            "file.open_folder" => {
                if let Some(folder) = rfd::FileDialog::new()
                    .set_title(self.t("Open Folder..."))
                    .pick_folder()
                {
                    self.open_folder(folder);
                }
            }
            "file.quick_open" => {
                self.show_quick_open = true;
                self.quick_open_query.clear();
            }
            "file.save" => self.save_tab(self.active_tab, false),
            "file.save_as" => self.save_tab(self.active_tab, true),
            "file.save_all" => {
                for i in 0..self.tabs.len() {
                    if self.tabs[i].session.is_modified()
                        && self.tabs[i].session.file_path().is_some()
                    {
                        self.save_tab(i, false);
                    }
                }
            }
            "file.reveal" => {
                if let Some(path) = self.current_tab().session.file_path().cloned()
                    && let Some(parent) = path.parent()
                {
                    let _ = open::that(parent);
                }
            }
            "file.export_html" | "file.export_html_plain" => {
                let plain = id == "file.export_html_plain";
                if let Some(dest) = rfd::FileDialog::new()
                    .set_title(format!("{} {}", self.t("Export"), self.t("HTML")))
                    .add_filter(tr(&self.prefs.ui_language, "HTML files"), &["html", "htm"])
                    .set_file_name("export.html")
                    .save_file()
                {
                    let tab = self.current_tab();
                    let export_title = if tab.session.file_path().is_none() {
                        tr(&self.prefs.ui_language, "Untitled")
                    } else {
                        tab.session.display_name()
                    };
                    let html = if plain {
                        render_html_fragment(tab.session.source())
                    } else {
                        export_themed_html(&export_title, tab.session.source(), &self.active_theme)
                    };
                    match std::fs::write(&dest, html) {
                        Ok(()) => {
                            self.status_message =
                                Some(self.tf("Exported HTML to %1", &[&dest.display()]));
                        }
                        Err(err) => {
                            let message = trf(&self.prefs.ui_language, "I/O error: %1", &[&err]);
                            self.status_message =
                                Some(self.tf("HTML export failed: %1", &[&message]));
                        }
                    }
                }
            }
            "file.export_pdf" | "file.export_image" | "file.export_docx" => {
                self.status_message =
                    Some(self.t("Export format queued — see docs/PARITY_MATRIX.md for roadmap."));
            }
            "file.preferences" => {
                self.show_preferences = true;
            }
            "file.close" => self.request_close_tab(self.active_tab),
            "app.quit" => {
                if self.tabs.iter().any(|tab| tab.session.is_modified()) {
                    self.pending_quit = true;
                } else {
                    self.persist_session();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            "edit.undo" => {
                self.current_tab_mut().session.undo();
            }
            "edit.redo" => {
                self.current_tab_mut().session.redo();
            }
            "edit.copy_markdown" => {
                let text = self.current_tab().session.source().to_string();
                ctx.copy_text(text);
                self.status_message = Some(self.t("Copied Markdown to clipboard"));
            }
            "edit.copy_html" => {
                let html = render_html_fragment(self.current_tab().session.source());
                ctx.copy_text(html);
                self.status_message = Some(self.t("Copied HTML to clipboard"));
            }
            "edit.move_line_up" => {
                self.apply_source_transform(|src, cur| move_line(src, cur, true))
            }
            "edit.move_line_down" => {
                self.apply_source_transform(|src, cur| move_line(src, cur, false));
            }
            "edit.linebreak_crlf" => {
                self.current_tab_mut()
                    .session
                    .set_line_ending(LineEnding::Crlf);
            }
            "edit.linebreak_lf" => {
                self.current_tab_mut()
                    .session
                    .set_line_ending(LineEnding::Lf);
            }
            "edit.find" => {
                let tab = self.current_tab_mut();
                tab.find_bar.visible = true;
                tab.find_bar.show_replace = false;
                tab.find_bar.focus_query = true;
                recompute_matches(tab);
            }
            "edit.replace" => {
                let tab = self.current_tab_mut();
                tab.find_bar.visible = true;
                tab.find_bar.show_replace = true;
                tab.find_bar.focus_query = true;
                recompute_matches(tab);
            }
            "edit.find_in_folder" => {
                self.prefs.show_sidebar = true;
                self.sidebar.active_tab = SidebarTab::Search;
            }
            "edit.lock_editing" => {
                let tab = self.current_tab_mut();
                let next = !tab.session.is_locked();
                tab.session.set_locked(next);
                if next {
                    tab.editing_block_index = None;
                }
            }
            "paragraph.heading_1" => {
                self.apply_source_transform(|src, cur| set_line_heading(src, cur, 1));
            }
            "paragraph.heading_2" => {
                self.apply_source_transform(|src, cur| set_line_heading(src, cur, 2));
            }
            "paragraph.heading_3" => {
                self.apply_source_transform(|src, cur| set_line_heading(src, cur, 3));
            }
            "paragraph.heading_4" => {
                self.apply_source_transform(|src, cur| set_line_heading(src, cur, 4));
            }
            "paragraph.heading_5" => {
                self.apply_source_transform(|src, cur| set_line_heading(src, cur, 5));
            }
            "paragraph.heading_6" => {
                self.apply_source_transform(|src, cur| set_line_heading(src, cur, 6));
            }
            "paragraph.paragraph" => {
                self.apply_source_transform(|src, cur| set_line_heading(src, cur, 0));
            }
            "paragraph.quote" => {
                self.apply_source_transform(|src, cur| toggle_line_prefix(src, cur, "> "));
            }
            "paragraph.ordered_list" => {
                self.apply_source_transform(|src, cur| toggle_line_prefix(src, cur, "1. "));
            }
            "paragraph.unordered_list" => {
                self.apply_source_transform(|src, cur| toggle_line_prefix(src, cur, "- "));
            }
            "paragraph.task_list" => {
                self.apply_source_transform(|src, cur| toggle_line_prefix(src, cur, "- [ ] "));
            }
            "table.insert_table" => {
                let snippet = table_snippet(2, 3, &tr(&self.prefs.ui_language, "Column"));
                self.apply_source_transform(|src, cur| insert_block(src, cur, &snippet));
            }
            "paragraph.math_block" => {
                self.apply_source_transform(|src, cur| insert_block(src, cur, "$$\nE = mc^2\n$$"));
            }
            "paragraph.code_block" => {
                self.apply_source_transform(|src, cur| insert_block(src, cur, "```rust\n\n```"));
            }
            "paragraph.mermaid_block" => {
                let snippet = format!(
                    "```mermaid\nflowchart TD\n    A[{}] --> B[{}]\n```",
                    tr(&self.prefs.ui_language, "Start"),
                    tr(&self.prefs.ui_language, "End")
                );
                self.apply_source_transform(|src, cur| insert_block(src, cur, &snippet));
            }
            "paragraph.insert_alert_note" => self.insert_alert(AlertKind::Note),
            "paragraph.insert_alert_tip" => self.insert_alert(AlertKind::Tip),
            "paragraph.insert_alert_important" => self.insert_alert(AlertKind::Important),
            "paragraph.insert_alert_warning" => self.insert_alert(AlertKind::Warning),
            "paragraph.insert_alert_caution" => self.insert_alert(AlertKind::Caution),
            "paragraph.yaml" => self.insert_front_matter(FrontMatterFormat::Yaml),
            "paragraph.toml" => self.insert_front_matter(FrontMatterFormat::Toml),
            "paragraph.json" => self.insert_front_matter(FrontMatterFormat::Json),
            "paragraph.hr" => {
                self.apply_source_transform(|src, cur| insert_block(src, cur, "---"));
            }
            "paragraph.footnote" => {
                let snippet = format!("[^1]: {}", tr(&self.prefs.ui_language, "Footnote text"));
                self.apply_source_transform(|src, cur| insert_block(src, cur, &snippet));
            }
            "format.bold" => {
                let placeholder = tr(&self.prefs.ui_language, "Bold");
                self.apply_source_transform(|src, cur| {
                    wrap_inline(src, cur, cur, "**", "**", &placeholder)
                });
            }
            "format.italic" => {
                let placeholder = tr(&self.prefs.ui_language, "Italic");
                self.apply_source_transform(|src, cur| {
                    wrap_inline(src, cur, cur, "*", "*", &placeholder)
                });
            }
            "format.code" => {
                let placeholder = tr(&self.prefs.ui_language, "Code");
                self.apply_source_transform(|src, cur| {
                    wrap_inline(src, cur, cur, "`", "`", &placeholder)
                });
            }
            "format.inline_math" => {
                self.apply_source_transform(|src, cur| wrap_inline(src, cur, cur, "$", "$", "x^2"));
            }
            "format.strike" => {
                let placeholder = tr(&self.prefs.ui_language, "Strikethrough");
                self.apply_source_transform(|src, cur| {
                    wrap_inline(src, cur, cur, "~~", "~~", &placeholder)
                });
            }
            "format.highlight" => {
                let placeholder = tr(&self.prefs.ui_language, "Highlight");
                self.apply_source_transform(|src, cur| {
                    wrap_inline(src, cur, cur, "==", "==", &placeholder)
                });
            }
            "format.link" => {
                let placeholder = tr(&self.prefs.ui_language, "Hyperlink");
                self.apply_source_transform(|src, cur| {
                    wrap_inline(src, cur, cur, "[", "](https://)", &placeholder)
                });
            }
            "image.insert" => {
                let placeholder = tr(&self.prefs.ui_language, "Image");
                self.apply_source_transform(|src, cur| {
                    wrap_inline(src, cur, cur, "![", "](path/to/image.png)", &placeholder)
                });
            }
            "view.sidebar" => {
                self.prefs.show_sidebar = !self.prefs.show_sidebar;
                let _ = self.prefs.save(&self.paths);
            }
            "view.outline" => {
                self.prefs.show_sidebar = true;
                self.sidebar.active_tab = SidebarTab::Outline;
            }
            "view.file_tree" => {
                self.prefs.show_sidebar = true;
                self.sidebar.active_tab = SidebarTab::Files;
            }
            "view.source_mode" => {
                let tab = self.current_tab_mut();
                tab.view_mode = if tab.view_mode == EditorViewMode::Source {
                    EditorViewMode::Wysiwyg
                } else {
                    EditorViewMode::Source
                };
            }
            "view.split" => {
                let tab = self.current_tab_mut();
                tab.view_mode = if tab.view_mode == EditorViewMode::Split {
                    EditorViewMode::Wysiwyg
                } else {
                    EditorViewMode::Split
                };
            }
            "view.focus" => {
                self.prefs.focus_mode = !self.prefs.focus_mode;
                let _ = self.prefs.save(&self.paths);
            }
            "view.typewriter" => {
                self.prefs.typewriter_mode = !self.prefs.typewriter_mode;
                let _ = self.prefs.save(&self.paths);
            }
            "view.status_bar" => {
                self.prefs.show_status_bar = !self.prefs.show_status_bar;
                let _ = self.prefs.save(&self.paths);
            }
            "view.actual_size" => {
                self.prefs.zoom_percent = 100;
                let _ = self.prefs.save(&self.paths);
            }
            "view.zoom_in" => {
                self.prefs.zoom_percent = (self.prefs.zoom_percent + 10).min(250);
                let _ = self.prefs.save(&self.paths);
            }
            "view.zoom_out" => {
                self.prefs.zoom_percent = self.prefs.zoom_percent.saturating_sub(10).max(50);
                let _ = self.prefs.save(&self.paths);
            }
            "view.next_tab" => {
                if self.tabs.len() > 1 {
                    self.active_tab = (self.active_tab + 1) % self.tabs.len();
                }
            }
            "view.previous_tab" => {
                if self.tabs.len() > 1 {
                    self.active_tab = (self.active_tab + self.tabs.len() - 1) % self.tabs.len();
                }
            }
            "view.always_on_top" => {
                self.always_on_top = !self.always_on_top;
                let level = if self.always_on_top {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                };
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
            }
            "help.quick_start" => self.help_topic = Some(HelpTopic::QuickStart),
            "help.markdown_ref" => self.help_topic = Some(HelpTopic::MarkdownReference),
            "help.acknowledgements" => self.help_topic = Some(HelpTopic::Acknowledgements),
            "help.about" => self.show_about = true,
            _ => {}
        }
    }

    fn apply_source_transform(&mut self, f: impl FnOnce(&str, usize) -> (String, usize)) {
        let tab = self.current_tab_mut();
        if tab.session.is_locked() {
            return;
        }
        let (next, cursor) = f(tab.session.source(), tab.cursor_offset);
        tab.session.set_source(next);
        tab.cursor_offset = cursor;
    }

    fn insert_alert(&mut self, kind: AlertKind) {
        let snippet = alert_snippet(kind);
        self.apply_source_transform(|src, cur| insert_block(src, cur, &snippet));
    }

    fn insert_front_matter(&mut self, format: FrontMatterFormat) {
        let snippet = front_matter_snippet(format);
        self.apply_source_transform(|src, _| (format!("{snippet}{src}"), snippet.len()));
    }

    fn is_command_checked(&self, id: &str) -> bool {
        let tab = self.current_tab();
        match id {
            "edit.linebreak_crlf" => tab.session.line_ending() == LineEnding::Crlf,
            "edit.linebreak_lf" => tab.session.line_ending() == LineEnding::Lf,
            "edit.lock_editing" => tab.session.is_locked(),
            "view.sidebar" => self.prefs.show_sidebar,
            "view.outline" => {
                self.prefs.show_sidebar && self.sidebar.active_tab == SidebarTab::Outline
            }
            "view.file_tree" => {
                self.prefs.show_sidebar && self.sidebar.active_tab == SidebarTab::Files
            }
            "view.source_mode" => tab.view_mode == EditorViewMode::Source,
            "view.split" => tab.view_mode == EditorViewMode::Split,
            "view.focus" => self.prefs.focus_mode,
            "view.typewriter" => self.prefs.typewriter_mode,
            "view.status_bar" => self.prefs.show_status_bar,
            "view.always_on_top" => self.always_on_top,
            _ => false,
        }
    }

    fn handle_global_shortcuts(&mut self, ctx: &egui::Context) {
        let mut triggered: Option<&'static str> = None;
        ctx.input_mut(|i| {
            let cmd = Modifiers::COMMAND;
            let cmd_shift = Modifiers::COMMAND | Modifiers::SHIFT;

            if i.consume_key(cmd, Key::N) {
                triggered = Some("file.new");
            } else if i.consume_key(cmd_shift, Key::O) {
                triggered = Some("file.open_folder");
            } else if i.consume_key(cmd, Key::O) {
                triggered = Some("file.open");
            } else if i.consume_key(cmd, Key::P) {
                triggered = Some("file.quick_open");
            } else if i.consume_key(cmd_shift, Key::S) {
                triggered = Some("file.save_as");
            } else if i.consume_key(cmd, Key::S) {
                triggered = Some("file.save");
            } else if i.consume_key(cmd, Key::W) {
                triggered = Some("file.close");
            } else if i.consume_key(cmd_shift, Key::F) {
                triggered = Some("edit.find_in_folder");
            } else if i.consume_key(cmd, Key::F) {
                triggered = Some("edit.find");
            } else if i.consume_key(cmd, Key::H) {
                triggered = Some("edit.replace");
            } else if i.consume_key(cmd, Key::Slash) {
                triggered = Some("view.source_mode");
            } else if i.consume_key(cmd_shift, Key::L) {
                triggered = Some("view.sidebar");
            } else if i.consume_key(Modifiers::NONE, Key::F8) {
                triggered = Some("view.focus");
            } else if i.consume_key(Modifiers::NONE, Key::F9) {
                triggered = Some("view.typewriter");
            } else if i.consume_key(cmd, Key::Equals) || i.consume_key(cmd, Key::Plus) {
                triggered = Some("view.zoom_in");
            } else if i.consume_key(cmd, Key::Minus) {
                triggered = Some("view.zoom_out");
            } else if i.consume_key(cmd_shift, Key::Num0) {
                triggered = Some("view.actual_size");
            } else if i.consume_key(cmd, Key::Comma) {
                triggered = Some("file.preferences");
            } else if i.consume_key(cmd, Key::Num1) {
                triggered = Some("paragraph.heading_1");
            } else if i.consume_key(cmd, Key::Num2) {
                triggered = Some("paragraph.heading_2");
            } else if i.consume_key(cmd, Key::Num3) {
                triggered = Some("paragraph.heading_3");
            } else if i.consume_key(cmd, Key::Num4) {
                triggered = Some("paragraph.heading_4");
            } else if i.consume_key(cmd, Key::Num5) {
                triggered = Some("paragraph.heading_5");
            } else if i.consume_key(cmd, Key::Num6) {
                triggered = Some("paragraph.heading_6");
            } else if i.consume_key(cmd, Key::Num0) {
                triggered = Some("paragraph.paragraph");
            } else if i.consume_key(cmd, Key::B) {
                triggered = Some("format.bold");
            } else if i.consume_key(cmd, Key::I) {
                triggered = Some("format.italic");
            } else if i.consume_key(cmd, Key::K) {
                triggered = Some("format.link");
            } else if i.consume_key(cmd_shift, Key::Tab) {
                triggered = Some("view.previous_tab");
            } else if i.consume_key(cmd, Key::Tab) {
                triggered = Some("view.next_tab");
            }
        });

        if let Some(cmd_id) = triggered {
            self.dispatch_command(ctx, cmd_id);
        }
    }

    fn render_menu_bar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let lang = self.prefs.ui_language.clone();
        let specs = main_menu_spec();
        let mut pending_cmd: Option<&'static str> = None;
        let mut pending_theme: Option<String> = None;
        let mut pending_recent: Option<PathBuf> = None;

        MenuBar::new().ui(ui, |ui| {
            for spec in &specs {
                ui.menu_button(tr(&lang, spec.title), |ui| {
                    if spec.dynamic_id == DynamicMenu::Themes {
                        for theme in self.theme_manager.themes() {
                            let active = self.active_theme.id == theme.id;
                            let label = if active {
                                format!("✓ {}", theme.label)
                            } else {
                                format!("   {}", theme.label)
                            };
                            if ui.button(label).clicked() {
                                pending_theme = Some(theme.id.clone());
                                ui.close();
                            }
                        }
                        ui.separator();
                        if ui.button(tr(&lang, "Open Themes Folder")).clicked() {
                            let _ = self.paths.ensure_dirs();
                            let _ = open::that(&self.paths.themes_dir);
                            ui.close();
                        }
                        if ui.button(tr(&lang, "Refresh Themes")).clicked() {
                            self.theme_manager.refresh();
                            ui.close();
                        }
                    } else {
                        self.render_menu_items(
                            ui,
                            &spec.items,
                            &lang,
                            &mut pending_cmd,
                            &mut pending_recent,
                        );
                    }
                });
            }
        });

        if let Some(cmd_id) = pending_cmd {
            self.dispatch_command(&ctx, cmd_id);
        }
        if let Some(theme_id) = pending_theme {
            self.apply_theme(&ctx, &theme_id);
        }
        if let Some(path) = pending_recent {
            self.open_file_path(path);
        }
    }

    fn render_menu_items(
        &self,
        ui: &mut Ui,
        items: &[MenuItem],
        lang: &str,
        pending_cmd: &mut Option<&'static str>,
        pending_recent: &mut Option<PathBuf>,
    ) {
        let locked = self.current_tab().session.is_locked();
        for item in items {
            match item {
                MenuItem::Separator => {
                    ui.separator();
                }
                MenuItem::Action(id) => {
                    let Some(decl) = find_command(id) else {
                        continue;
                    };
                    let enabled = !locked || !decl.requires_editable_document;
                    let raw_label = if *id == "edit.lock_editing" && locked {
                        tr(lang, "Unlock Editing")
                    } else {
                        tr(lang, decl.label)
                    };
                    let label = if decl.checkable {
                        if self.is_command_checked(id) {
                            format!("✓ {raw_label}")
                        } else {
                            format!("   {raw_label}")
                        }
                    } else {
                        raw_label.to_string()
                    };
                    let mut btn = egui::Button::new(label);
                    if !decl.shortcut.is_empty() {
                        btn = btn.shortcut_text(decl.shortcut);
                    }
                    if ui.add_enabled(enabled, btn).clicked() {
                        *pending_cmd = Some(id);
                        ui.close();
                    }
                }
                MenuItem::Submenu { title, children } => {
                    ui.menu_button(tr(lang, title), |ui| {
                        self.render_menu_items(ui, children, lang, pending_cmd, pending_recent);
                    });
                }
                MenuItem::DynamicSubmenu { title, dynamic_id } => {
                    ui.menu_button(tr(lang, title), |ui| {
                        if *dynamic_id == DynamicMenu::RecentFiles {
                            if self.prefs.recent_files.is_empty() {
                                ui.weak(tr(lang, "No recent files"));
                            } else {
                                for path in &self.prefs.recent_files {
                                    let label = path.display().to_string();
                                    if ui.button(label).clicked() {
                                        *pending_recent = Some(path.clone());
                                        ui.close();
                                    }
                                }
                            }
                        }
                    });
                }
            }
        }
    }

    fn render_tab_bar(&mut self, ui: &mut Ui) {
        // Exact Muffin behavior: tab bar appears when 2+ documents are open and hides when 1 remains.
        if self.tabs.len() < 2 {
            return;
        }
        let mut switch_to = None;
        let mut close_idx = None;
        let mut add_new = false;
        let lang = self.prefs.ui_language.clone();

        ui.horizontal(|ui| {
            for (idx, tab) in self.tabs.iter().enumerate() {
                let is_active = idx == self.active_tab;
                let resp = ui.selectable_label(is_active, tab.title_with_lang(&lang));
                if resp.clicked() {
                    switch_to = Some(idx);
                }
                if resp.middle_clicked() {
                    close_idx = Some(idx);
                }
                if ui.small_button("×").clicked() {
                    close_idx = Some(idx);
                }
                ui.separator();
            }
            if ui
                .small_button("+")
                .on_hover_text(format!("{} (Ctrl+N)", self.t("New Tab")))
                .clicked()
            {
                add_new = true;
            }
        });

        if let Some(idx) = switch_to {
            self.active_tab = idx;
        }
        if let Some(idx) = close_idx {
            self.request_close_tab(idx);
        }
        if add_new {
            let tab = self.create_tab(String::new(), None);
            self.tabs.push(tab);
            self.active_tab = self.tabs.len() - 1;
        }
    }

    fn render_status_bar(&mut self, ui: &mut Ui) {
        let lang = self.prefs.ui_language.clone();
        let tab = self.current_tab();
        let stats = tab.session.stats();
        let lc = line_col_from_offset(tab.session.source(), tab.cursor_offset);
        let parse_ms = tab.session.last_parse_duration().as_secs_f64() * 1000.0;
        let line_ending = tab.session.line_ending().label();
        let view_mode = tab.view_mode;
        let locked = tab.session.is_locked();

        let mut toggle_sidebar = false;
        let mut next_mode = None;
        let mut toggle_stats = false;

        ui.horizontal(|ui| {
            let sidebar_icon = if self.prefs.show_sidebar {
                "◧"
            } else {
                "□"
            };
            let sidebar_hint = if self.prefs.show_sidebar {
                tr(&lang, "Hide sidebar")
            } else {
                tr(&lang, "Show sidebar")
            };
            if ui
                .small_button(sidebar_icon)
                .on_hover_text(format!("{sidebar_hint} (Ctrl+Shift+L)"))
                .clicked()
            {
                toggle_sidebar = true;
            }

            ui.separator();
            for mode in [
                EditorViewMode::Wysiwyg,
                EditorViewMode::Source,
                EditorViewMode::Split,
            ] {
                let mode_hint = match mode {
                    EditorViewMode::Wysiwyg => tr(&lang, "Switch to rendered mode"),
                    EditorViewMode::Source => tr(&lang, "Switch to source mode"),
                    EditorViewMode::Split => tr(&lang, "Source and preview side by side"),
                };
                if ui
                    .selectable_label(view_mode == mode, view_mode_label(&lang, mode))
                    .on_hover_text(mode_hint)
                    .clicked()
                {
                    next_mode = Some(mode);
                }
            }

            if locked {
                ui.separator();
                ui.label(RichText::new(format!("🔒 {}", self.t("Locked"))).small());
            }

            if let Some(msg) = &self.status_message {
                ui.separator();
                ui.weak(msg);
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .small_button(trf(&lang, "%1 words", &[&stats.words]))
                    .on_hover_text(tr(&lang, "Click to view document statistics"))
                    .clicked()
                {
                    toggle_stats = true;
                }
                ui.separator();
                ui.weak(format!("{}%", self.prefs.zoom_percent));
                ui.separator();
                ui.weak(line_ending)
                    .on_hover_text(tr(&lang, "File encoding · line ending"));
                ui.separator();
                ui.weak(trf(&lang, "Ln %1, Col %2", &[&lc.line, &lc.column]))
                    .on_hover_text(tr(&lang, "Cursor position (line : column)"));
                ui.separator();
                ui.weak(format!("{parse_ms:.1} ms"));
            });
        });

        if toggle_sidebar {
            self.prefs.show_sidebar = !self.prefs.show_sidebar;
            let _ = self.prefs.save(&self.paths);
        }
        if let Some(mode) = next_mode {
            self.current_tab_mut().view_mode = mode;
        }
        if toggle_stats {
            self.show_stats_popup = !self.show_stats_popup;
        }
    }

    fn render_dialogs(&mut self, ctx: &egui::Context) {
        if self.show_recovery {
            let lang = self.prefs.ui_language.clone();
            let mut open = self.show_recovery;
            let mut recover_idx: Option<usize> = None;
            let mut discard_idx: Option<usize> = None;
            let mut recover_all = false;
            let mut discard_all = false;
            Window::new(tr(&lang, "Unsaved Drafts Found"))
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_width(560.0)
                .show(ctx, |ui| {
                    ui.label(tr(
                        &lang,
                        "Muffrs found unsaved work from a previous session. Recover a draft to keep editing it, or discard it permanently.",
                    ));
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .max_height(320.0)
                        .show(ui, |ui| {
                            for (idx, draft) in self.pending_recovery.iter().enumerate() {
                                Frame::NONE
                                    .stroke(Stroke::new(
                                        1.0,
                                        to_color32(self.active_theme.colors.border),
                                    ))
                                    .inner_margin(Margin::symmetric(10, 8))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.strong(if draft.original_path.is_none() {
                                                tr(&lang, "Untitled")
                                            } else {
                                                draft.title.clone()
                                            });
                                            ui.weak(draft.original_path.as_ref().map_or_else(
                                                || tr(&lang, "(untitled)"),
                                                |p| p.display().to_string(),
                                            ));
                                        });
                                        ui.weak(trf(
                                            &lang,
                                            "Saved %1 · %2 characters",
                                            &[
                                                &format_age(&lang, draft.age_seconds()),
                                                &draft.source.chars().count(),
                                            ],
                                        ));
                                        let preview: String = draft
                                            .source
                                            .lines()
                                            .find(|line| !line.trim().is_empty())
                                            .unwrap_or("")
                                            .chars()
                                            .take(110)
                                            .collect();
                                        if !preview.is_empty() {
                                            ui.label(RichText::new(preview).italics().size(12.0));
                                        }
                                        ui.horizontal(|ui| {
                                            if ui.button(tr(&lang, "Restore")).clicked() {
                                                recover_idx = Some(idx);
                                            }
                                            if ui.button(tr(&lang, "Discard")).clicked() {
                                                discard_idx = Some(idx);
                                            }
                                        });
                                    });
                                ui.add_space(4.0);
                            }
                        });
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button(tr(&lang, "Recover All")).clicked() {
                            recover_all = true;
                        }
                        if ui.button(tr(&lang, "Discard All")).clicked() {
                            discard_all = true;
                        }
                    });
                });
            self.show_recovery = open;

            if let Some(idx) = recover_idx {
                self.recover_draft(idx);
            } else if let Some(idx) = discard_idx {
                if idx < self.pending_recovery.len() {
                    let draft = self.pending_recovery.remove(idx);
                    let _ = self.drafts.remove(&draft.id);
                }
            } else if recover_all {
                while !self.pending_recovery.is_empty() {
                    self.recover_draft(0);
                }
                self.show_recovery = false;
            } else if discard_all {
                let _ = self.drafts.remove_all();
                self.pending_recovery.clear();
                self.show_recovery = false;
            }
        }

        if let Some(idx) = self.pending_close {
            if idx >= self.tabs.len() {
                self.pending_close = None;
            } else {
                let lang = self.prefs.ui_language.clone();
                let tab_title = self.tabs[idx].title_with_lang(&lang);
                let mut open = true;
                let mut save = false;
                let mut discard = false;
                Window::new(tr(&lang, "Unsaved Changes"))
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui.label(trf(
                            &lang,
                            "“%1” has unsaved changes. Save before closing?",
                            &[&tab_title],
                        ));
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui.button(tr(&lang, "Save")).clicked() {
                                save = true;
                            }
                            if ui.button(tr(&lang, "Discard")).clicked() {
                                discard = true;
                            }
                            if ui.button(tr(&lang, "Cancel")).clicked() {
                                ui.close();
                            }
                        });
                    });
                if save {
                    self.save_tab(idx, false);
                    if !self.tabs[idx].session.is_modified() {
                        self.pending_close = None;
                        self.remove_tab(idx);
                    }
                } else if discard {
                    self.pending_close = None;
                    self.remove_tab(idx);
                } else if !open {
                    self.pending_close = None;
                }
            }
        }

        if self.pending_quit {
            let lang = self.prefs.ui_language.clone();
            let mut open = true;
            let mut save_all = false;
            let mut discard_quit = false;
            Window::new(tr(&lang, "Unsaved Changes"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    let modified = self
                        .tabs
                        .iter()
                        .filter(|tab| tab.session.is_modified())
                        .count();
                    ui.label(trf(
                        &lang,
                        "%1 document(s) have unsaved changes. Save before quitting?",
                        &[&modified],
                    ));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(tr(&lang, "Save All")).clicked() {
                            save_all = true;
                        }
                        if ui.button(tr(&lang, "Quit")).clicked() {
                            discard_quit = true;
                        }
                        if ui.button(tr(&lang, "Cancel")).clicked() {
                            ui.close();
                        }
                    });
                });
            if save_all {
                for idx in 0..self.tabs.len() {
                    if self.tabs[idx].session.is_modified() {
                        self.save_tab(idx, false);
                    }
                }
                if !self.tabs.iter().any(|tab| tab.session.is_modified()) {
                    self.pending_quit = false;
                    self.persist_session();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            } else if discard_quit {
                for tab in &self.tabs {
                    let _ = self.drafts.remove(&tab.draft_id);
                }
                self.pending_quit = false;
                self.persist_session();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else if !open {
                self.pending_quit = false;
            }
        }

        if self.show_quick_open {
            let lang = self.prefs.ui_language.clone();
            let mut open = self.show_quick_open;
            let mut chosen: Option<PathBuf> = None;
            Window::new(format!("{} (Ctrl+P)", tr(&lang, "Quick Open...")))
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_width(440.0)
                .show(ctx, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.quick_open_query)
                            .hint_text(tr(&lang, "Type filename or path..."))
                            .desired_width(f32::INFINITY),
                    );
                    ui.separator();
                    let query = self.quick_open_query.trim().to_ascii_lowercase();
                    let candidates: Vec<PathBuf> = if !self.sidebar.file_cache.is_empty() {
                        self.sidebar.file_cache.clone()
                    } else {
                        self.prefs.recent_files.clone()
                    };
                    egui::ScrollArea::vertical()
                        .max_height(260.0)
                        .show(ui, |ui| {
                            let mut shown = 0usize;
                            for path in &candidates {
                                let display = path.display().to_string();
                                if !query.is_empty()
                                    && !display.to_ascii_lowercase().contains(&query)
                                {
                                    continue;
                                }
                                if ui.selectable_label(false, display).clicked() {
                                    chosen = Some(path.clone());
                                }
                                shown += 1;
                                if shown >= 50 {
                                    break;
                                }
                            }
                            if shown == 0 {
                                ui.weak(tr(&lang, "No matching files"));
                            }
                        });
                });
            self.show_quick_open = open;
            if let Some(path) = chosen {
                self.show_quick_open = false;
                self.open_file_path(path);
            }
        }

        if self.show_stats_popup {
            let lang = self.prefs.ui_language.clone();
            let mut open = self.show_stats_popup;
            let stats = self.current_tab().session.stats();
            Window::new(tr(&lang, "Document Statistics"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    egui::Grid::new("stats_grid").num_columns(2).show(ui, |ui| {
                        ui.label(label_with_colon(&lang, "Words"));
                        ui.strong(stats.words.to_string());
                        ui.end_row();
                        ui.label(label_with_colon(&lang, "Characters"));
                        ui.strong(stats.characters.to_string());
                        ui.end_row();
                        ui.label(label_with_colon(&lang, "Characters (no spaces)"));
                        ui.strong(stats.characters_no_spaces.to_string());
                        ui.end_row();
                        ui.label(label_with_colon(&lang, "Lines"));
                        ui.strong(stats.lines.to_string());
                        ui.end_row();
                        ui.label(label_with_colon(&lang, "Reading time"));
                        let reading = if stats.reading_minutes == 0 {
                            tr(&lang, "< 1 min")
                        } else {
                            trf(&lang, "%1 min", &[&stats.reading_minutes])
                        };
                        ui.strong(reading);
                        ui.end_row();
                    });
                });
            self.show_stats_popup = open;
        }

        if self.show_preferences {
            let lang = self.prefs.ui_language.clone();
            let mut open = self.show_preferences;
            let mut prefs_changed = false;
            let mut theme_to_apply: Option<String> = None;

            Window::new(tr(&lang, "Preferences"))
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_width(480.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.selectable_value(
                            &mut self.prefs_tab,
                            PrefsTab::Appearance,
                            tr(&lang, "Appearance"),
                        );
                        ui.selectable_value(
                            &mut self.prefs_tab,
                            PrefsTab::Editor,
                            tr(&lang, "Editor & Files"),
                        );
                    });
                    ui.separator();

                    match self.prefs_tab {
                        PrefsTab::Appearance => {
                            ui.horizontal(|ui| {
                                ui.label(label_with_colon(&lang, "Theme"));
                                egui::ComboBox::from_id_salt("prefs_theme")
                                    .selected_text(&self.active_theme.label)
                                    .show_ui(ui, |ui| {
                                        for t in self.theme_manager.themes() {
                                            if ui
                                                .selectable_label(
                                                    self.active_theme.id == t.id,
                                                    &t.label,
                                                )
                                                .clicked()
                                            {
                                                theme_to_apply = Some(t.id.clone());
                                            }
                                        }
                                    });
                            });
                            ui.horizontal(|ui| {
                                ui.label(label_with_colon(&lang, "Language"));
                                let current_name =
                                    crate::i18n::native_name(&self.prefs.ui_language);
                                egui::ComboBox::from_id_salt("prefs_lang")
                                    .selected_text(current_name)
                                    .show_ui(ui, |ui| {
                                        for lang in SUPPORTED_LANGUAGES {
                                            if ui
                                                .selectable_label(
                                                    self.prefs.ui_language == lang.code,
                                                    lang.native_name,
                                                )
                                                .clicked()
                                            {
                                                self.prefs.ui_language = lang.code.to_string();
                                                prefs_changed = true;
                                            }
                                        }
                                    });
                            });
                            ui.horizontal(|ui| {
                                ui.label(label_with_colon(&lang, "Font Size (px)"));
                                if ui
                                    .add(
                                        egui::Slider::new(
                                            &mut self.prefs.font_size_px,
                                            12.0..=28.0,
                                        )
                                        .suffix(" px"),
                                    )
                                    .changed()
                                {
                                    prefs_changed = true;
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label(label_with_colon(&lang, "Content Width"));
                                egui::ComboBox::from_id_salt("prefs_width")
                                    .selected_text(content_width_label(
                                        &lang,
                                        self.prefs.content_width,
                                    ))
                                    .show_ui(ui, |ui| {
                                        for w in [
                                            ContentWidth::ThemeDefault,
                                            ContentWidth::Narrow,
                                            ContentWidth::Comfortable,
                                            ContentWidth::Wide,
                                            ContentWidth::FullWidth,
                                        ] {
                                            if ui
                                                .selectable_value(
                                                    &mut self.prefs.content_width,
                                                    w,
                                                    content_width_label(&lang, w),
                                                )
                                                .changed()
                                            {
                                                prefs_changed = true;
                                            }
                                        }
                                    });
                            });
                        }
                        PrefsTab::Editor => {
                            if ui
                                .checkbox(
                                    &mut self.prefs.smart_punctuation,
                                    tr(&lang, "Smart Punctuation"),
                                )
                                .changed()
                            {
                                prefs_changed = true;
                            }
                            if ui
                                .checkbox(
                                    &mut self.prefs.single_newline_hard_break,
                                    tr(&lang, "Break on Single Newline"),
                                )
                                .changed()
                            {
                                prefs_changed = true;
                            }
                            if ui
                                .checkbox(
                                    &mut self.prefs.ensure_trailing_newline,
                                    tr(&lang, "Ensure Trailing Newline on Save"),
                                )
                                .changed()
                            {
                                prefs_changed = true;
                            }
                            if ui
                                .checkbox(
                                    &mut self.prefs.restore_session_on_startup,
                                    tr(&lang, "Restore previous session"),
                                )
                                .changed()
                            {
                                prefs_changed = true;
                            }
                            ui.separator();
                            if ui
                                .checkbox(&mut self.prefs.autosave_enabled, tr(&lang, "Auto Save"))
                                .changed()
                            {
                                prefs_changed = true;
                            }
                            ui.horizontal(|ui| {
                                ui.label(label_with_colon(&lang, "Autosave interval"));
                                if ui
                                    .add(
                                        egui::Slider::new(
                                            &mut self.prefs.autosave_interval_seconds,
                                            5..=300,
                                        )
                                        .suffix(" s"),
                                    )
                                    .changed()
                                {
                                    prefs_changed = true;
                                }
                            });
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.label(label_with_colon(&lang, "When Inserting Images"));
                                let current =
                                    image_action_label(&lang, &self.prefs.image_policy.action);
                                egui::ComboBox::from_id_salt("prefs_image_action")
                                    .selected_text(current)
                                    .show_ui(ui, |ui| {
                                        let actions = [
                                            ImageInsertAction::NoAction,
                                            ImageInsertAction::CopyToCurrentDir,
                                            ImageInsertAction::CopyToAssets,
                                            ImageInsertAction::CopyToFilenameAssets,
                                            ImageInsertAction::CopyToCustomFolder(
                                                "assets".to_string(),
                                            ),
                                        ];
                                        for action in actions {
                                            let label = image_action_label(&lang, &action);
                                            if ui
                                                .selectable_label(
                                                    std::mem::discriminant(
                                                        &self.prefs.image_policy.action,
                                                    ) == std::mem::discriminant(&action),
                                                    label,
                                                )
                                                .clicked()
                                            {
                                                self.prefs.image_policy.action = action;
                                                prefs_changed = true;
                                            }
                                        }
                                    });
                            });
                            if let ImageInsertAction::CopyToCustomFolder(folder) =
                                &mut self.prefs.image_policy.action
                            {
                                ui.horizontal(|ui| {
                                    ui.label(label_with_colon(&lang, "Folder"));
                                    if ui.text_edit_singleline(folder).changed() {
                                        prefs_changed = true;
                                    }
                                });
                            }
                            if ui
                                .checkbox(
                                    &mut self.prefs.image_policy.prefer_relative_path,
                                    tr(&lang, "Prefer relative paths"),
                                )
                                .changed()
                            {
                                prefs_changed = true;
                            }
                            if ui
                                .checkbox(
                                    &mut self.prefs.image_policy.url_escape_spaces,
                                    tr(&lang, "Auto-escape image URLs on insertion"),
                                )
                                .changed()
                            {
                                prefs_changed = true;
                            }
                        }
                    }
                });

            self.show_preferences = open;
            if let Some(id) = theme_to_apply {
                self.apply_theme(ctx, &id);
            }
            if prefs_changed {
                let _ = self.prefs.save(&self.paths);
                for tab in &mut self.tabs {
                    let mut opts = tab.session.parse_options().clone();
                    opts.smart_punctuation = self.prefs.smart_punctuation;
                    opts.single_newline_hard_break = self.prefs.single_newline_hard_break;
                    tab.session.set_parse_options(opts);
                }
            }
        }

        if let Some(topic) = self.help_topic {
            let lang = self.prefs.ui_language.clone();
            let mut open = true;
            let (title, topic_key) = match topic {
                HelpTopic::QuickStart => (tr(&lang, "Quick Start"), "quick-start"),
                HelpTopic::MarkdownReference => {
                    (tr(&lang, "Markdown Reference"), "markdown-reference")
                }
                HelpTopic::Acknowledgements => (tr(&lang, "Acknowledgements"), "acknowledgements"),
            };
            let body = help_document(&lang, topic_key);
            Window::new(title)
                .open(&mut open)
                .default_width(540.0)
                .default_height(420.0)
                .show(ctx, |ui| {
                    let document = parse_markdown(body, &ParseOptions::default());
                    let mut actions = Vec::new();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for (idx, block) in document.blocks.iter().enumerate() {
                            render_block(
                                ui,
                                idx,
                                block,
                                BlockRenderContext {
                                    theme: &self.active_theme,
                                    base_font_size: self.prefs.font_size_px,
                                    dimmed: false,
                                    locked: true,
                                    document_dir: None,
                                    language: &lang,
                                },
                                &mut actions,
                            );
                        }
                    });
                    for action in actions {
                        if let RenderAction::OpenLink(url) = action {
                            let _ = open::that(url);
                        }
                    }
                });
            if !open {
                self.help_topic = None;
            }
        }

        if self.show_about {
            let lang = self.prefs.ui_language.clone();
            let mut open = self.show_about;
            Window::new(tr(&lang, "About Muffrs"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.heading(format!("Muffrs {}", env!("CARGO_PKG_VERSION")));
                    ui.label(tr(
                        &lang,
                        "A native, lightweight, WYSIWYG Markdown editor written in Rust & egui.",
                    ));
                    ui.add_space(6.0);
                    ui.weak(tr(
                        &lang,
                        "1:1 replica of Muffin (https://github.com/jstzwj/Muffin)",
                    ));
                    ui.weak(tr(&lang, "License: MIT"));
                });
            self.show_about = open;
        }
    }
}

impl eframe::App for MuffrsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // Keep egui visuals & zoom synchronized whenever theme or zoom changes.
        let desired_key = (self.active_theme.id.clone(), self.prefs.zoom_percent);
        if self.last_applied_theme_key != desired_key {
            apply_theme_to_egui(&ctx, &self.active_theme, self.prefs.zoom_percent);
            self.last_applied_theme_key = desired_key;
        }

        // Sync window title to active document.
        let win_title = format!(
            "{} — Muffrs",
            self.current_tab().title_with_lang(&self.prefs.ui_language)
        );
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(win_title));

        self.handle_global_shortcuts(&ctx);
        self.handle_dropped_files(&ctx);
        self.autosave_tick(&ctx);
        self.check_external_changes(&ctx);

        let chrome_bg = to_color32(self.active_theme.colors.chrome_background);
        let border_stroke = Stroke::new(1.0, to_color32(self.active_theme.colors.border));

        // Top Menu Bar
        egui::Panel::top("muffrs_menu_bar")
            .frame(
                Frame::NONE
                    .fill(chrome_bg)
                    .inner_margin(Margin::symmetric(8, 3))
                    .stroke(border_stroke),
            )
            .show(ui, |ui| {
                self.render_menu_bar(ui);
            });

        // Auto-hiding Document Tab Bar (2+ tabs)
        if self.tabs.len() >= 2 {
            egui::Panel::top("muffrs_tab_bar")
                .frame(
                    Frame::NONE
                        .fill(chrome_bg)
                        .inner_margin(Margin::symmetric(8, 3))
                        .stroke(border_stroke),
                )
                .show(ui, |ui| {
                    self.render_tab_bar(ui);
                });
        }

        // Bottom Status Bar
        if self.prefs.show_status_bar {
            egui::Panel::bottom("muffrs_status_bar")
                .frame(
                    Frame::NONE
                        .fill(chrome_bg)
                        .inner_margin(Margin::symmetric(10, 4))
                        .stroke(border_stroke),
                )
                .show(ui, |ui| {
                    self.render_status_bar(ui);
                });
        }

        // External-change banner (file modified by another process while dirty).
        if self.tabs[self.active_tab.min(self.tabs.len() - 1)].external_change {
            let lang = self.prefs.ui_language.clone();
            let warning = Color32::from_rgb(154, 103, 0);
            let mut do_reload = false;
            let mut do_keep = false;
            egui::Panel::top("muffrs_external_change")
                .frame(
                    Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(154, 103, 0, 28))
                        .inner_margin(Margin::symmetric(12, 6))
                        .stroke(Stroke::new(1.0, warning)),
                )
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(tr(&lang, "File Changed on Disk"))
                                .strong()
                                .color(warning),
                        );
                        ui.label(tr(
                            &lang,
                            "This file changed on disk while you have unsaved edits.",
                        ));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button(tr(&lang, "Keep Local Edits")).clicked() {
                                do_keep = true;
                            }
                            if ui.button(tr(&lang, "Reload from Disk")).clicked() {
                                do_reload = true;
                            }
                        });
                    });
                });
            if do_reload {
                self.reload_tab_from_disk(self.active_tab);
            } else if do_keep {
                self.keep_local_version(self.active_tab);
            }
        }

        // Left Sidebar (Outline / File Tree / Folder Search)
        if self.prefs.show_sidebar {
            let outline = self.current_tab().session.document().outline.clone();
            let active_file = self.current_tab().session.file_path().cloned();
            let lang = self.prefs.ui_language.clone();
            let mut sidebar_action = None;

            egui::Panel::left("muffrs_sidebar")
                .resizable(true)
                .default_size(240.0)
                .size_range(160.0..=420.0)
                .frame(
                    Frame::NONE
                        .fill(to_color32(self.active_theme.colors.surface))
                        .inner_margin(Margin::symmetric(8, 8))
                        .stroke(border_stroke),
                )
                .show(ui, |ui| {
                    sidebar_action = show_sidebar(
                        ui,
                        &mut self.sidebar,
                        &outline,
                        active_file.as_deref(),
                        &lang,
                    );
                });

            if let Some(action) = sidebar_action {
                match action {
                    SidebarAction::JumpToBlock(block_idx, offset) => {
                        let tab = self.current_tab_mut();
                        tab.cursor_offset = offset;
                        tab.scroll_to_block = Some(block_idx);
                    }
                    SidebarAction::OpenFile(path) => self.open_file_path(path),
                    SidebarAction::OpenFolderDialog => {
                        self.dispatch_command(&ctx, "file.open_folder")
                    }
                    SidebarAction::CreateNewFileInFolder(root) => {
                        let candidate = root.join("Untitled.md");
                        let tab = self.create_tab(String::new(), Some(candidate));
                        self.tabs.push(tab);
                        self.active_tab = self.tabs.len() - 1;
                    }
                }
            }
        }

        // Main Editor Surface
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(to_color32(self.active_theme.colors.background)))
            .show(ui, |ui| {
                let theme = self.active_theme.clone();
                let prefs = self.prefs.clone();
                let lang = self.prefs.ui_language.clone();
                let tab = self.current_tab_mut();
                show_find_bar(ui, tab, &lang);
                show_editor_surface(ui, tab, &theme, &prefs);
            });

        self.render_dialogs(&ctx);
    }

    fn save(&mut self, _storage: &mut dyn eframe::Storage) {
        self.save_drafts();
        self.persist_session();
    }
}

fn is_image_path(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "png"
                    | "jpg"
                    | "jpeg"
                    | "gif"
                    | "webp"
                    | "bmp"
                    | "svg"
                    | "avif"
                    | "ico"
                    | "tif"
                    | "tiff"
            )
        })
}

fn localized_io_error(lang: &str, error: &IoError) -> String {
    match error {
        IoError::Std(inner) => trf(lang, "I/O error: %1", &[inner]),
        IoError::Json(inner) => trf(lang, "JSON serialization error: %1", &[inner]),
    }
}

fn localized_image_error(lang: &str, error: &ImageInsertError) -> String {
    match error {
        ImageInsertError::Io(inner) => trf(lang, "image I/O error: %1", &[inner]),
        ImageInsertError::UploadNotConfigured => {
            tr(lang, "upload actions require a custom upload command")
        }
        ImageInsertError::DocumentNotSaved => tr(
            lang,
            "the document must be saved before copying images beside it",
        ),
    }
}

fn view_mode_label(lang: &str, mode: EditorViewMode) -> String {
    match mode {
        EditorViewMode::Wysiwyg => "WYSIWYG".to_string(),
        EditorViewMode::Source => tr(lang, "Source Code Mode"),
        EditorViewMode::Split => tr(lang, "Split layout"),
    }
}

fn content_width_label(lang: &str, width: ContentWidth) -> String {
    match width {
        ContentWidth::ThemeDefault => tr(lang, "Theme Default"),
        ContentWidth::Narrow => tr(lang, "Narrow (860 px)"),
        ContentWidth::Comfortable => tr(lang, "Comfortable (1024 px)"),
        ContentWidth::Wide => tr(lang, "Wide (1200 px)"),
        ContentWidth::FullWidth => tr(lang, "Full Width"),
    }
}

fn image_action_label(lang: &str, action: &ImageInsertAction) -> String {
    match action {
        ImageInsertAction::NoAction => tr(lang, "No automatic action"),
        ImageInsertAction::CopyToCurrentDir => tr(lang, "Copy image to current folder (./)"),
        ImageInsertAction::CopyToAssets => tr(lang, "Copy image to ./assets folder"),
        ImageInsertAction::CopyToFilenameAssets => {
            trf(lang, "Copy image to ./%1 folder", &[&"<filename>.assets"])
        }
        ImageInsertAction::Upload => tr(lang, "Upload image"),
        ImageInsertAction::CopyToCustomFolder(folder) => {
            trf(lang, "Copy image to ./%1 folder", &[folder])
        }
    }
}

fn format_age(lang: &str, seconds: u64) -> String {
    match seconds {
        0..=59 => tr(lang, "just now"),
        60..=3599 => trf(lang, "%1 min ago", &[&(seconds / 60)]),
        3600..=86_399 => trf(lang, "%1 h ago", &[&(seconds / 3600)]),
        _ => trf(lang, "%1 d ago", &[&(seconds / 86_400)]),
    }
}
