//! Document tab state — mirrors `G:\github\Muffin\src\app\DocumentTab.*`.

use std::path::PathBuf;

use muffrs_core::document::DocumentSession;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorViewMode {
    #[default]
    Wysiwyg,
    Source,
    Split,
}

impl EditorViewMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Wysiwyg => "WYSIWYG",
            Self::Source => "Source",
            Self::Split => "Split",
        }
    }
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
    pub regex_error: Option<String>,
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
}

impl DocumentTab {
    pub fn new(id: u64, source: String, path: Option<PathBuf>) -> Self {
        Self {
            id,
            session: DocumentSession::from_markdown(source, path),
            view_mode: EditorViewMode::Wysiwyg,
            cursor_offset: 0,
            editing_block_index: None,
            scroll_to_block: None,
            find_bar: FindBarState::default(),
        }
    }

    pub fn title(&self) -> String {
        let name = self.session.display_name();
        if self.session.is_modified() {
            format!("{name} •")
        } else {
            name
        }
    }
}
