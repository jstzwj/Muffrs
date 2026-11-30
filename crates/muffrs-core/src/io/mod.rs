//! File I/O, application paths, preferences, and session persistence —
//! mirrors `G:\github\Muffin\src\io\`.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::image::ImagePolicy;
use crate::theme::ContentWidth;

#[derive(Debug, Error)]
pub enum IoError {
    #[error("I/O error: {0}")]
    Std(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LineEnding {
    #[default]
    Lf,
    Crlf,
}

impl LineEnding {
    pub fn label(self) -> &'static str {
        match self {
            Self::Lf => "LF",
            Self::Crlf => "CRLF",
        }
    }
}

/// Resolves config, themes, drafts, and cache paths cleanly across Windows/macOS/Linux.
#[derive(Debug, Clone)]
pub struct ApplicationPaths {
    pub config_dir: PathBuf,
    pub themes_dir: PathBuf,
    pub drafts_dir: PathBuf,
}

impl ApplicationPaths {
    pub fn resolve() -> Self {
        let base = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Muffrs");
        Self {
            themes_dir: base.join("themes"),
            drafts_dir: base.join("drafts"),
            config_dir: base,
        }
    }

    pub fn preferences_file(&self) -> PathBuf {
        self.config_dir.join("preferences.json")
    }

    pub fn session_file(&self) -> PathBuf {
        self.config_dir.join("session.json")
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        fs::create_dir_all(&self.config_dir)?;
        fs::create_dir_all(&self.themes_dir)?;
        fs::create_dir_all(&self.drafts_dir)?;
        Ok(())
    }
}

/// Persisted application preferences — mirrors Muffin's Preferences dialog pages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppPreferences {
    pub theme_id: String,
    pub ui_language: String,
    pub font_size_px: f32,
    pub zoom_percent: u16,
    pub content_width: ContentWidth,
    pub show_status_bar: bool,
    pub show_sidebar: bool,
    pub focus_mode: bool,
    pub typewriter_mode: bool,
    pub smart_punctuation: bool,
    pub single_newline_hard_break: bool,
    pub default_line_ending: LineEnding,
    pub ensure_trailing_newline: bool,
    pub restore_session_on_startup: bool,
    pub autosave_enabled: bool,
    pub indent_size: u8,
    pub image_policy: ImagePolicy,
    pub recent_files: Vec<PathBuf>,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            theme_id: "github".to_string(),
            ui_language: "en".to_string(),
            font_size_px: 16.0,
            zoom_percent: 100,
            content_width: ContentWidth::ThemeDefault,
            show_status_bar: true,
            show_sidebar: true,
            focus_mode: false,
            typewriter_mode: false,
            smart_punctuation: false,
            single_newline_hard_break: false,
            default_line_ending: LineEnding::Lf,
            ensure_trailing_newline: true,
            restore_session_on_startup: true,
            autosave_enabled: false,
            indent_size: 4,
            image_policy: ImagePolicy::default(),
            recent_files: Vec::new(),
        }
    }
}

impl AppPreferences {
    pub fn load(paths: &ApplicationPaths) -> Self {
        fs::read_to_string(paths.preferences_file())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, paths: &ApplicationPaths) -> Result<(), IoError> {
        paths.ensure_dirs()?;
        let json = serde_json::to_string_pretty(self)?;
        fs::write(paths.preferences_file(), json)?;
        Ok(())
    }

    pub fn record_recent_file(&mut self, path: PathBuf) {
        self.recent_files.retain(|p| p != &path);
        self.recent_files.insert(0, path);
        self.recent_files.truncate(15);
    }
}

/// Reads a UTF-8 Markdown file from disk.
pub fn read_markdown_file(path: &Path) -> Result<String, IoError> {
    let bytes = fs::read(path)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Writes Markdown content applying the requested line endings and trailing newline rule.
pub fn write_markdown_file(
    path: &Path,
    content: &str,
    line_ending: LineEnding,
    ensure_trailing_newline: bool,
) -> Result<(), IoError> {
    let mut normalized = content.replace("\r\n", "\n");
    if ensure_trailing_newline && !normalized.is_empty() && !normalized.ends_with('\n') {
        normalized.push('\n');
    }
    let output = match line_ending {
        LineEnding::Lf => normalized,
        LineEnding::Crlf => normalized.replace('\n', "\r\n"),
    };
    fs::write(path, output)?;
    Ok(())
}
