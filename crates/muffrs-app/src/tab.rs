//! Document tab state — mirrors `G:\github\Muffin\src\app\DocumentTab.*`.

use std::path::{Path, PathBuf};

use muffrs_core::document::DocumentSession;
use muffrs_core::io::{FileStamp, fnv1a};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EditorViewMode {
    #[default]
    Wysiwyg,
    Source,
    Split,
}

/// One search hit inside the active document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchRange {
    pub start: usize,
    pub end: usize,
}

/// Per-tab Find & Replace state.
#[derive(Debug, Clone, Default)]
pub struct FindBarState {
    pub visible: bool,
    pub show_replace: bool,
    pub query: String,
    pub replacement: String,
    pub case_sensitive: bool,
    pub use_regex: bool,
    pub total_matches: usize,
    pub current_match: usize,
    pub selected: bool,
    pub matches: Vec<MatchRange>,
    pub regex_error: Option<String>,
    /// Set when the query changes so the next frame scrolls to the active match.
    pub focus_match: bool,
    /// Set when the bar opens so the query field receives keyboard focus.
    pub focus_query: bool,
}

impl FindBarState {
    pub fn current_range(&self) -> Option<MatchRange> {
        self.matches.get(self.current_match).copied()
    }

    pub fn next_index(&mut self, forward: bool) -> Option<MatchRange> {
        if self.matches.is_empty() {
            return None;
        }
        if self.selected {
            if forward {
                self.current_match = (self.current_match + 1) % self.matches.len();
            } else {
                self.current_match =
                    (self.current_match + self.matches.len() - 1) % self.matches.len();
            }
        } else {
            self.selected = true;
            self.current_match = if forward { 0 } else { self.matches.len() - 1 };
        }
        self.focus_match = true;
        self.current_range()
    }
}

/// An open document tab with its own session, undo stack, view mode, active block, and find bar.
#[derive(Debug, Clone)]
pub struct DocumentTab {
    pub id: u64,
    pub session: DocumentSession,
    pub view_mode: EditorViewMode,
    pub cursor_offset: usize,
    pub editing_block_index: Option<usize>,
    pub scroll_to_block: Option<usize>,
    pub find_bar: FindBarState,
    /// Stable identity used for the on-disk recovery draft.
    pub draft_id: String,
    /// Last observed on-disk stamp, used to detect external edits.
    pub last_stamp: Option<FileStamp>,
    /// True when the file changed on disk while the tab has local edits.
    pub external_change: bool,
    /// The stamp observed when the external change was detected.
    pub external_stamp: Option<FileStamp>,
}

impl DocumentTab {
    pub fn new(id: u64, source: String, path: Option<PathBuf>) -> Self {
        let draft_id = draft_id_for(id, path.as_deref());
        Self {
            id,
            session: DocumentSession::from_markdown(source, path),
            view_mode: EditorViewMode::Wysiwyg,
            cursor_offset: 0,
            editing_block_index: None,
            scroll_to_block: None,
            find_bar: FindBarState::default(),
            draft_id,
            last_stamp: None,
            external_change: false,
            external_stamp: None,
        }
    }

    pub fn new_with_encoding(
        id: u64,
        source: String,
        path: Option<PathBuf>,
        encoding: muffrs_core::io::FileEncoding,
    ) -> Self {
        let draft_id = draft_id_for(id, path.as_deref());
        Self {
            id,
            session: DocumentSession::from_markdown_with_encoding(source, path, encoding),
            view_mode: EditorViewMode::Wysiwyg,
            cursor_offset: 0,
            editing_block_index: None,
            scroll_to_block: None,
            find_bar: FindBarState::default(),
            draft_id,
            last_stamp: None,
            external_change: false,
            external_stamp: None,
        }
    }

    /// Localized tab/window title; untitled documents use the translated `Untitled` label.
    pub fn title_with_lang(&self, lang: &str) -> String {
        let name = if self.session.file_path().is_none() {
            crate::i18n::tr(lang, "Untitled")
        } else {
            self.session.display_name()
        };
        if self.session.is_modified() {
            format!("{name} *")
        } else {
            name
        }
    }

    /// Re-derives the draft identity after Save As or a path change.
    pub fn refresh_draft_id(&mut self) {
        self.draft_id = draft_id_for(self.id, self.session.file_path().map(PathBuf::as_path));
    }
}

fn draft_id_for(tab_id: u64, path: Option<&Path>) -> String {
    match path {
        Some(path) => format!("path-{:016x}", fnv1a(path.to_string_lossy().as_bytes())),
        None => format!("untitled-{tab_id}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untitled_tab_titles_are_localized_and_marked_dirty() {
        let mut tab = DocumentTab::new(1, String::new(), None);
        assert_eq!(tab.title_with_lang("en"), "Untitled");
        assert_eq!(tab.title_with_lang("zh_CN"), "无标题");
        tab.session.set_source("# Draft".to_string());
        assert_eq!(tab.title_with_lang("zh_CN"), "无标题 *");
    }

    #[test]
    fn pathed_tab_titles_use_the_file_name() {
        let tab = DocumentTab::new(2, String::new(), Some(PathBuf::from("C:/notes/My Note.md")));
        assert_eq!(tab.title_with_lang("zh_CN"), "My Note.md");
    }
}
