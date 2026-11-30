//! Window session persistence — mirrors `G:\github\Muffin\src\app\DocumentTab.*` session restore.

use std::path::PathBuf;

use muffrs_core::io::{ApplicationPaths, IoError, atomic_write};
use serde::{Deserialize, Serialize};

use crate::tab::EditorViewMode;

/// Restorable state for one document tab.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionTab {
    /// Existing file path, if the tab was backed by disk.
    pub path: Option<PathBuf>,
    /// Untitled content, preserved when the tab has no backing file.
    pub unsaved_source: Option<String>,
    pub view_mode: EditorViewMode,
    pub cursor_offset: usize,
    pub modified: bool,
}

/// Persisted tab set, workspace, and active index for startup restore.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionState {
    pub workspace: Option<PathBuf>,
    pub active_index: usize,
    pub sidebar_tab: String,
    pub show_sidebar: bool,
    pub tabs: Vec<SessionTab>,
}

impl SessionState {
    pub fn load(paths: &ApplicationPaths) -> Option<Self> {
        let text = std::fs::read_to_string(paths.session_file()).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn save(&self, paths: &ApplicationPaths) -> Result<(), IoError> {
        paths.ensure_dirs()?;
        let json = serde_json::to_vec_pretty(self)?;
        atomic_write(&paths.session_file(), &json)?;
        Ok(())
    }

    /// Drops empty untitled tabs that carry no useful state.
    pub fn sanitize(&mut self) {
        self.tabs.retain(|tab| {
            tab.path.is_some()
                || tab
                    .unsaved_source
                    .as_ref()
                    .is_some_and(|source| !source.is_empty())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_state_round_trips() {
        let state = SessionState {
            workspace: Some(PathBuf::from("C:/notes")),
            active_index: 1,
            sidebar_tab: "Files".to_string(),
            show_sidebar: true,
            tabs: vec![
                SessionTab {
                    path: Some(PathBuf::from("C:/notes/a.md")),
                    view_mode: EditorViewMode::Source,
                    cursor_offset: 42,
                    ..Default::default()
                },
                SessionTab {
                    unsaved_source: Some("# Draft".to_string()),
                    view_mode: EditorViewMode::Split,
                    ..Default::default()
                },
            ],
        };
        let json = serde_json::to_string(&state).unwrap();
        let restored: SessionState = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, state);
    }

    #[test]
    fn sanitize_drops_empty_untitled_tabs() {
        let mut state = SessionState {
            tabs: vec![
                SessionTab::default(),
                SessionTab {
                    unsaved_source: Some("x".to_string()),
                    ..Default::default()
                },
                SessionTab {
                    path: Some(PathBuf::from("a.md")),
                    ..Default::default()
                },
            ],
            active_index: 0,
            ..Default::default()
        };
        state.sanitize();
        assert_eq!(state.tabs.len(), 2);
    }
}
