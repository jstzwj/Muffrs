//! Main application window — mirrors `G:\github\Muffin\src\app\MainWindow.*`.

use std::path::PathBuf;

use egui::{Align, Frame, Key, Layout, Margin, MenuBar, Modifiers, RichText, Stroke, Ui, Window};
use muffrs_core::commands::{DynamicMenu, MenuItem, find_command, main_menu_spec};
use muffrs_core::document::{AlertKind, FrontMatterFormat};
use muffrs_core::edit::{
    alert_snippet, front_matter_snippet, insert_block, move_line, set_line_heading, table_snippet,
    toggle_line_prefix, wrap_inline,
};
use muffrs_core::export::{export_themed_html, render_html_fragment};
use muffrs_core::io::{
    AppPreferences, ApplicationPaths, LineEnding, read_markdown_file, write_markdown_file,
};
use muffrs_core::projection::line_col_from_offset;
use muffrs_core::theme::{ContentWidth, ThemeDefinition, ThemeManager};

use crate::editor::{recompute_matches, show_editor_surface, show_find_bar};
use crate::i18n::{SUPPORTED_LANGUAGES, tr};
use crate::render::{apply_theme_to_egui, to_color32};
use crate::sidebar::{SidebarAction, SidebarState, SidebarTab, show_sidebar};
use crate::tab::{DocumentTab, EditorViewMode};

const QUICK_START_MD: &str = r#"# Welcome to Muffrs

**Muffrs** is a native Rust + `egui` 1:1 replica of **Muffin**.

> [!TIP]
> Double-click any rendered block to edit its Markdown inline, or press `Ctrl+/` to switch to **Source Code Mode**.

## Key Shortcuts

- `Ctrl+N` / `Ctrl+O` / `Ctrl+S` — New, Open, Save
- `Ctrl+P` — Quick Open files
- `Ctrl+/` — Toggle Source Code Mode
- `Ctrl+F` / `Ctrl+H` — Find & Replace
- `F8` — Focus Mode · `F9` — Typewriter Mode
- `Ctrl+Shift+L` — Toggle Sidebar

## Extended Markdown

- GitHub Alerts (`[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]`, `[!CAUTION]`)
- ==Highlighted text==, ~~strikethrough~~, inline math $E = mc^2$
- Interactive task lists:
  - [x] Initialize Muffrs workspace
  - [ ] Explore all 5 built-in themes under **Theme** menu

```rust
fn main() {
    println!("Hello from Muffrs!");
}
```
"#;

const MARKDOWN_REF_MD: &str = r#"# Markdown Reference

## Headings
Use `#` through `######` (or `Ctrl+1` .. `Ctrl+6`).

## Inline Formatting
- **Strong** (`**text**`, `Ctrl+B`)
- *Emphasis* (`*text*`, `Ctrl+I`)
- `Inline Code` (`` `code` ``)
- ~~Strikethrough~~ (`~~text~~`)
- ==Highlight== (`==text==`)
- Inline Math: `$a^2 + b^2 = c^2$`

## Tables
| Feature | Muffin (C++/Qt) | Muffrs (Rust/egui) |
| --- | --- | --- |
| Built-in Themes | 5 CSS themes | 5 built-in + custom CSS/JSON |
| Editor Modes | WYSIWYG / Source | WYSIWYG / Source / Split |
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HelpTopic {
    QuickStart,
    MarkdownReference,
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
        };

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
            let tab = app.create_tab(QUICK_START_MD.to_string(), None);
            app.tabs.push(tab);
        }

        app
    }

    fn create_tab(&mut self, source: String, path: Option<PathBuf>) -> DocumentTab {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let mut tab = DocumentTab::new(id, source, path);
        let mut opts = tab.session.parse_options().clone();
        opts.smart_punctuation = self.prefs.smart_punctuation;
        opts.single_newline_hard_break = self.prefs.single_newline_hard_break;
        tab.session.set_parse_options(opts);
        tab
    }

    fn current_tab(&self) -> &DocumentTab {
        &self.tabs[self.active_tab.min(self.tabs.len().saturating_sub(1))]
    }

    fn current_tab_mut(&mut self) -> &mut DocumentTab {
        let idx = self.active_tab.min(self.tabs.len().saturating_sub(1));
        &mut self.tabs[idx]
    }

    fn open_folder(&mut self, folder: PathBuf) {
        self.sidebar.set_workspace(Some(folder));
        self.sidebar.active_tab = SidebarTab::Files;
        self.prefs.show_sidebar = true;
    }

    fn open_file_path(&mut self, path: PathBuf) {
        if let Some(existing) = self
            .tabs
            .iter()
            .position(|t| t.session.file_path().is_some_and(|p| p == &path))
        {
            self.active_tab = existing;
            return;
        }
        match read_markdown_file(&path) {
            Ok(content) => {
                let tab = self.create_tab(content, Some(path.clone()));
                self.tabs.push(tab);
                self.active_tab = self.tabs.len() - 1;
                self.prefs.record_recent_file(path);
                let _ = self.prefs.save(&self.paths);
                self.status_message = None;
            }
            Err(err) => {
                self.status_message = Some(format!("Failed to open file: {err}"));
            }
        }
    }

    fn save_tab(&mut self, idx: usize, save_as: bool) {
        let current_path = self.tabs[idx].session.file_path().cloned();
        let target_path = if save_as || current_path.is_none() {
            rfd::FileDialog::new()
                .add_filter("Markdown", &["md", "markdown", "txt"])
                .set_file_name(self.tabs[idx].session.display_name())
                .save_file()
        } else {
            current_path
        };

        let Some(path) = target_path else {
            return;
        };

        let line_ending = self.tabs[idx].session.line_ending();
        let trailing = self.prefs.ensure_trailing_newline;
        match write_markdown_file(
            &path,
            self.tabs[idx].session.source(),
            line_ending,
            trailing,
        ) {
            Ok(()) => {
                self.tabs[idx].session.set_file_path(Some(path.clone()));
                self.tabs[idx].session.mark_saved();
                self.prefs.record_recent_file(path.clone());
                let _ = self.prefs.save(&self.paths);
                self.status_message = Some(format!("Saved {}", path.display()));
            }
            Err(err) => {
                self.status_message = Some(format!("Save failed: {err}"));
            }
        }
    }

    fn close_tab(&mut self, idx: usize) {
        if self.tabs.len() <= 1 {
            self.tabs[0] = self.create_tab(String::new(), None);
            self.active_tab = 0;
            return;
        }
        self.tabs.remove(idx);
        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        }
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
                    .add_filter("Markdown & Text", &["md", "markdown", "mdown", "txt"])
                    .pick_file()
                {
                    self.open_file_path(path);
                }
            }
            "file.open_folder" => {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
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
                    .add_filter("HTML", &["html", "htm"])
                    .set_file_name("export.html")
                    .save_file()
                {
                    let tab = self.current_tab();
                    let html = if plain {
                        render_html_fragment(tab.session.source())
                    } else {
                        export_themed_html(
                            &tab.session.display_name(),
                            tab.session.source(),
                            &self.active_theme,
                        )
                    };
                    match std::fs::write(&dest, html) {
                        Ok(()) => {
                            self.status_message =
                                Some(format!("Exported HTML to {}", dest.display()));
                        }
                        Err(err) => {
                            self.status_message = Some(format!("HTML export failed: {err}"));
                        }
                    }
                }
            }
            "file.export_pdf" | "file.export_image" | "file.export_docx" => {
                self.status_message = Some(
                    "Export format queued — see docs/PARITY_MATRIX.md for roadmap.".to_string(),
                );
            }
            "file.preferences" => {
                self.show_preferences = true;
            }
            "file.close" => self.close_tab(self.active_tab),
            "app.quit" => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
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
                self.status_message = Some("Copied Markdown to clipboard".to_string());
            }
            "edit.copy_html" => {
                let html = render_html_fragment(self.current_tab().session.source());
                ctx.copy_text(html);
                self.status_message = Some("Copied HTML to clipboard".to_string());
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
                recompute_matches(tab);
            }
            "edit.replace" => {
                let tab = self.current_tab_mut();
                tab.find_bar.visible = true;
                tab.find_bar.show_replace = true;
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
                let snippet = table_snippet(2, 3);
                self.apply_source_transform(|src, cur| insert_block(src, cur, &snippet));
            }
            "paragraph.math_block" => {
                self.apply_source_transform(|src, cur| insert_block(src, cur, "$$\nE = mc^2\n$$"));
            }
            "paragraph.code_block" => {
                self.apply_source_transform(|src, cur| insert_block(src, cur, "```rust\n\n```"));
            }
            "paragraph.mermaid_block" => {
                self.apply_source_transform(|src, cur| {
                    insert_block(
                        src,
                        cur,
                        "```mermaid\nflowchart TD\n    A[Start] --> B[End]\n```",
                    )
                });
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
                self.apply_source_transform(|src, cur| {
                    insert_block(src, cur, "[^1]: Footnote text")
                });
            }
            "format.bold" => {
                self.apply_source_transform(|src, cur| {
                    wrap_inline(src, cur, cur, "**", "**", "bold")
                });
            }
            "format.italic" => {
                self.apply_source_transform(|src, cur| {
                    wrap_inline(src, cur, cur, "*", "*", "italic")
                });
            }
            "format.code" => {
                self.apply_source_transform(|src, cur| {
                    wrap_inline(src, cur, cur, "`", "`", "code")
                });
            }
            "format.inline_math" => {
                self.apply_source_transform(|src, cur| wrap_inline(src, cur, cur, "$", "$", "x^2"));
            }
            "format.strike" => {
                self.apply_source_transform(|src, cur| {
                    wrap_inline(src, cur, cur, "~~", "~~", "strikethrough")
                });
            }
            "format.highlight" => {
                self.apply_source_transform(|src, cur| {
                    wrap_inline(src, cur, cur, "==", "==", "highlight")
                });
            }
            "format.link" => {
                self.apply_source_transform(|src, cur| {
                    wrap_inline(src, cur, cur, "[", "](https://)", "link")
                });
            }
            "image.insert" => {
                self.apply_source_transform(|src, cur| {
                    wrap_inline(src, cur, cur, "![", "](path/to/image.png)", "alt")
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
                        if ui.button("Open Themes Folder...").clicked() {
                            let _ = self.paths.ensure_dirs();
                            let _ = open::that(&self.paths.themes_dir);
                            ui.close();
                        }
                        if ui.button("Refresh Themes").clicked() {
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
                                ui.weak("(No recent files)");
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

        ui.horizontal(|ui| {
            for (idx, tab) in self.tabs.iter().enumerate() {
                let is_active = idx == self.active_tab;
                let resp = ui.selectable_label(is_active, tab.title());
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
                .on_hover_text("New Tab (Ctrl+N)")
                .clicked()
            {
                add_new = true;
            }
        });

        if let Some(idx) = switch_to {
            self.active_tab = idx;
        }
        if let Some(idx) = close_idx {
            self.close_tab(idx);
        }
        if add_new {
            let tab = self.create_tab(String::new(), None);
            self.tabs.push(tab);
            self.active_tab = self.tabs.len() - 1;
        }
    }

    fn render_status_bar(&mut self, ui: &mut Ui) {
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
            if ui
                .small_button(sidebar_icon)
                .on_hover_text("Toggle Sidebar (Ctrl+Shift+L)")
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
                if ui
                    .selectable_label(view_mode == mode, mode.label())
                    .clicked()
                {
                    next_mode = Some(mode);
                }
            }

            if locked {
                ui.separator();
                ui.label(RichText::new("🔒 Locked").small());
            }

            if let Some(msg) = &self.status_message {
                ui.separator();
                ui.weak(msg);
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .small_button(format!("{} words", stats.words))
                    .on_hover_text("Click for document statistics")
                    .clicked()
                {
                    toggle_stats = true;
                }
                ui.separator();
                ui.weak(format!("{}%", self.prefs.zoom_percent));
                ui.separator();
                ui.weak(line_ending);
                ui.separator();
                ui.weak(format!("Ln {}, Col {}", lc.line, lc.column));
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
        if self.show_quick_open {
            let mut open = self.show_quick_open;
            let mut chosen: Option<PathBuf> = None;
            Window::new("Quick Open (Ctrl+P)")
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_width(440.0)
                .show(ctx, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.quick_open_query)
                            .hint_text("Type filename or path...")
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
                                ui.weak("No matching files.");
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
            let mut open = self.show_stats_popup;
            let stats = self.current_tab().session.stats();
            Window::new("Document Statistics")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    egui::Grid::new("stats_grid").num_columns(2).show(ui, |ui| {
                        ui.label("Words:");
                        ui.strong(stats.words.to_string());
                        ui.end_row();
                        ui.label("Characters:");
                        ui.strong(stats.characters.to_string());
                        ui.end_row();
                        ui.label("Characters (no spaces):");
                        ui.strong(stats.characters_no_spaces.to_string());
                        ui.end_row();
                        ui.label("Lines:");
                        ui.strong(stats.lines.to_string());
                        ui.end_row();
                        ui.label("Reading time:");
                        ui.strong(format!("~{} min", stats.reading_minutes));
                        ui.end_row();
                    });
                });
            self.show_stats_popup = open;
        }

        if self.show_preferences {
            let mut open = self.show_preferences;
            let mut prefs_changed = false;
            let mut theme_to_apply: Option<String> = None;

            Window::new("Preferences")
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_width(480.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.selectable_value(
                            &mut self.prefs_tab,
                            PrefsTab::Appearance,
                            "Appearance",
                        );
                        ui.selectable_value(
                            &mut self.prefs_tab,
                            PrefsTab::Editor,
                            "Editor & Files",
                        );
                    });
                    ui.separator();

                    match self.prefs_tab {
                        PrefsTab::Appearance => {
                            ui.horizontal(|ui| {
                                ui.label("Theme:");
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
                                ui.label("UI Language:");
                                let current_name = SUPPORTED_LANGUAGES
                                    .iter()
                                    .find(|l| l.code == self.prefs.ui_language)
                                    .map_or("English", |l| l.native_name);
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
                                ui.label("Font Size:");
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
                                ui.label("Content Width:");
                                egui::ComboBox::from_id_salt("prefs_width")
                                    .selected_text(self.prefs.content_width.label())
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
                                                    w.label(),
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
                                    "Smart punctuation (curly quotes, dashes, ellipsis)",
                                )
                                .changed()
                            {
                                prefs_changed = true;
                            }
                            if ui
                                .checkbox(
                                    &mut self.prefs.single_newline_hard_break,
                                    "Treat single newline as hard line break",
                                )
                                .changed()
                            {
                                prefs_changed = true;
                            }
                            if ui
                                .checkbox(
                                    &mut self.prefs.ensure_trailing_newline,
                                    "Ensure trailing newline on save",
                                )
                                .changed()
                            {
                                prefs_changed = true;
                            }
                            if ui
                                .checkbox(
                                    &mut self.prefs.restore_session_on_startup,
                                    "Restore previous session on startup",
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
            let mut open = true;
            let (title, body) = match topic {
                HelpTopic::QuickStart => ("Quick Start", QUICK_START_MD),
                HelpTopic::MarkdownReference => ("Markdown Reference", MARKDOWN_REF_MD),
            };
            Window::new(title)
                .open(&mut open)
                .default_width(540.0)
                .default_height(420.0)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.monospace(body);
                    });
                });
            if !open {
                self.help_topic = None;
            }
        }

        if self.show_about {
            let mut open = self.show_about;
            Window::new("About Muffrs")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.heading(format!("Muffrs {}", env!("CARGO_PKG_VERSION")));
                    ui.label(
                        "A native, lightweight, WYSIWYG Markdown editor written in Rust & egui.",
                    );
                    ui.add_space(6.0);
                    ui.weak("1:1 replica of Muffin (https://github.com/jstzwj/Muffin)");
                    ui.weak("License: MIT");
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
        let win_title = format!("{} — Muffrs", self.current_tab().title());
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(win_title));

        self.handle_global_shortcuts(&ctx);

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
                let tab = self.current_tab_mut();
                show_find_bar(ui, tab);
                show_editor_surface(ui, tab, &theme, &prefs);
            });

        self.render_dialogs(&ctx);
    }
}
