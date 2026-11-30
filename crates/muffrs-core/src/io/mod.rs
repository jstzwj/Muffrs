//! File I/O, application paths, preferences, encoding, drafts, and session persistence —
//! mirrors `G:\github\Muffin\src\io\`.

use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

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

/// Text encodings Muffin can detect and re-open with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FileEncoding {
    #[default]
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
}

impl FileEncoding {
    pub fn label(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Utf8Bom => "UTF-8 with BOM",
            Self::Utf16Le => "UTF-16 LE",
            Self::Utf16Be => "UTF-16 BE",
        }
    }

    pub fn decode(self, bytes: &[u8]) -> String {
        match self {
            Self::Utf8 => String::from_utf8_lossy(bytes).into_owned(),
            Self::Utf8Bom => {
                let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
                String::from_utf8_lossy(body).into_owned()
            }
            Self::Utf16Le => decode_utf16(bytes, true),
            Self::Utf16Be => decode_utf16(bytes, false),
        }
    }

    pub fn encode(self, text: &str) -> Vec<u8> {
        match self {
            Self::Utf8 => text.as_bytes().to_vec(),
            Self::Utf8Bom => {
                let mut out = Vec::with_capacity(text.len() + 3);
                out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
                out.extend_from_slice(text.as_bytes());
                out
            }
            Self::Utf16Le => encode_utf16(text, true),
            Self::Utf16Be => encode_utf16(text, false),
        }
    }
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> String {
    let mut units = Vec::with_capacity(bytes.len() / 2);
    for chunk in bytes.chunks_exact(2) {
        let pair = [chunk[0], chunk[1]];
        units.push(if little_endian {
            u16::from_le_bytes(pair)
        } else {
            u16::from_be_bytes(pair)
        });
    }
    if units.first() == Some(&0xFEFF) {
        units.remove(0);
    }
    char::decode_utf16(units)
        .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

fn encode_utf16(text: &str, little_endian: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() * 2 + 2);
    out.extend_from_slice(if little_endian {
        &[0xFF, 0xFE]
    } else {
        &[0xFE, 0xFF]
    });
    for unit in text.encode_utf16() {
        out.extend_from_slice(&if little_endian {
            unit.to_le_bytes()
        } else {
            unit.to_be_bytes()
        });
    }
    out
}

/// Detects a text encoding from a byte-order mark (defaults to UTF-8).
pub fn detect_encoding(bytes: &[u8]) -> FileEncoding {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        FileEncoding::Utf8Bom
    } else if bytes.starts_with(&[0xFF, 0xFE]) {
        FileEncoding::Utf16Le
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        FileEncoding::Utf16Be
    } else {
        FileEncoding::Utf8
    }
}

/// A decoded text file together with its source encoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedText {
    pub text: String,
    pub encoding: FileEncoding,
}

/// Reads any supported text encoding, preserving the detected encoding.
pub fn read_text_file(path: &Path) -> Result<LoadedText, IoError> {
    let bytes = fs::read(path)?;
    let encoding = detect_encoding(&bytes);
    Ok(LoadedText {
        text: encoding.decode(&bytes),
        encoding,
    })
}

/// Reads a UTF-8 Markdown file from disk (kept for API compatibility).
pub fn read_markdown_file(path: &Path) -> Result<String, IoError> {
    Ok(read_text_file(path)?.text)
}

/// Encodes text with the requested line endings, trailing-newline rule, and encoding.
pub fn encode_text(
    content: &str,
    line_ending: LineEnding,
    ensure_trailing_newline: bool,
    encoding: FileEncoding,
) -> Vec<u8> {
    let mut normalized = content.replace("\r\n", "\n");
    if ensure_trailing_newline && !normalized.is_empty() && !normalized.ends_with('\n') {
        normalized.push('\n');
    }
    let output = match line_ending {
        LineEnding::Lf => normalized,
        LineEnding::Crlf => normalized.replace('\n', "\r\n"),
    };
    encoding.encode(&output)
}

/// Writes Markdown content through an atomic replace.
pub fn write_markdown_file(
    path: &Path,
    content: &str,
    line_ending: LineEnding,
    ensure_trailing_newline: bool,
) -> Result<(), IoError> {
    write_text_file(
        path,
        content,
        line_ending,
        ensure_trailing_newline,
        FileEncoding::Utf8,
    )
}

/// Writes text content atomically in the given encoding.
pub fn write_text_file(
    path: &Path,
    content: &str,
    line_ending: LineEnding,
    ensure_trailing_newline: bool,
    encoding: FileEncoding,
) -> Result<(), IoError> {
    let bytes = encode_text(content, line_ending, ensure_trailing_newline, encoding);
    atomic_write(path, &bytes)?;
    Ok(())
}

/// Atomically replaces `path` with `bytes` using a sibling temporary file.
///
/// On platforms where renaming over an existing file is not supported (Windows),
/// the destination is removed and the rename retried. The temporary file is always
/// cleaned up on failure.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(parent) = parent {
        fs::create_dir_all(parent)?;
    }
    let file_name = path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("document");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let temp_path = path.with_file_name(format!(
        ".{file_name}.muffrs-{}-{stamp}.tmp",
        std::process::id()
    ));

    fs::write(&temp_path, bytes)?;
    match fs::rename(&temp_path, path) {
        Ok(()) => Ok(()),
        Err(first_error) => {
            // Windows cannot rename over an existing destination.
            if path.exists() {
                if let Err(remove_error) = fs::remove_file(path) {
                    let _ = fs::remove_file(&temp_path);
                    return Err(remove_error);
                }
                match fs::rename(&temp_path, path) {
                    Ok(()) => Ok(()),
                    Err(error) => {
                        let _ = fs::remove_file(&temp_path);
                        Err(error)
                    }
                }
            } else {
                let _ = fs::remove_file(&temp_path);
                Err(first_error)
            }
        }
    }
}

/// Cheap modification stamp used to detect external edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileStamp {
    pub modified_ms: u64,
    pub len: u64,
}

impl FileStamp {
    pub fn read(path: &Path) -> Option<Self> {
        let metadata = fs::metadata(path).ok()?;
        let modified_ms = metadata
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
            .unwrap_or(0);
        Some(Self {
            modified_ms,
            len: metadata.len(),
        })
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
    pub autosave_interval_seconds: u64,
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
            autosave_interval_seconds: 30,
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
        atomic_write(&paths.preferences_file(), json.as_bytes())?;
        Ok(())
    }

    pub fn record_recent_file(&mut self, path: PathBuf) {
        self.recent_files.retain(|p| p != &path);
        self.recent_files.insert(0, path);
        self.recent_files.truncate(15);
    }
}

/// An unsaved document snapshot used for crash recovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DraftRecord {
    pub id: String,
    pub original_path: Option<PathBuf>,
    pub title: String,
    pub source: String,
    pub saved_at_ms: u64,
    pub cursor_offset: usize,
}

impl Default for DraftRecord {
    fn default() -> Self {
        Self {
            id: String::new(),
            original_path: None,
            title: "Untitled.md".to_string(),
            source: String::new(),
            saved_at_ms: now_ms(),
            cursor_offset: 0,
        }
    }
}

impl DraftRecord {
    pub fn new(
        id: impl Into<String>,
        original_path: Option<PathBuf>,
        title: impl Into<String>,
        source: impl Into<String>,
        cursor_offset: usize,
    ) -> Self {
        Self {
            id: id.into(),
            original_path,
            title: title.into(),
            source: source.into(),
            saved_at_ms: now_ms(),
            cursor_offset,
        }
    }

    /// Age in seconds, used by the recovery dialog.
    pub fn age_seconds(&self) -> u64 {
        now_ms().saturating_sub(self.saved_at_ms) / 1000
    }
}

/// Disk-backed store for crash-recovery drafts.
#[derive(Debug, Clone)]
pub struct DraftStore {
    dir: PathBuf,
}

impl DraftStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path_for(&self, id: &str) -> PathBuf {
        let sanitized: String = id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            .take(48)
            .collect();
        let hash = fnv1a(id.as_bytes());
        self.dir.join(format!("draft-{hash:016x}-{sanitized}.json"))
    }

    pub fn save(&self, draft: &DraftRecord) -> Result<(), IoError> {
        fs::create_dir_all(&self.dir)?;
        let json = serde_json::to_vec_pretty(draft)?;
        atomic_write(&self.path_for(&draft.id), &json)?;
        Ok(())
    }

    pub fn load_all(&self) -> Vec<DraftRecord> {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut drafts = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(OsStr::to_str) != Some("json") {
                continue;
            }
            let Ok(bytes) = fs::read(&path) else {
                continue;
            };
            if let Ok(draft) = serde_json::from_slice::<DraftRecord>(&bytes)
                && !draft.id.is_empty()
            {
                drafts.push(draft);
            }
        }
        drafts.sort_by_key(|b| std::cmp::Reverse(b.saved_at_ms));
        drafts
    }

    pub fn remove(&self, id: &str) -> Result<(), IoError> {
        match fs::remove_file(self.path_for(id)) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err.into()),
        }
    }

    pub fn remove_all(&self) -> Result<usize, IoError> {
        let drafts = self.load_all();
        let mut removed = 0;
        for draft in &drafts {
            if self.remove(&draft.id).is_ok() {
                removed += 1;
            }
        }
        Ok(removed)
    }
}

/// Stable 64-bit FNV-1a hash used for draft identities.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "muffrs-io-test-{name}-{}-{}",
            std::process::id(),
            now_ms()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn detects_and_round_trips_all_encodings() {
        let text = "# héllo — 你好\r\nsecond line";
        for encoding in [
            FileEncoding::Utf8,
            FileEncoding::Utf8Bom,
            FileEncoding::Utf16Le,
            FileEncoding::Utf16Be,
        ] {
            let bytes = encoding.encode(text);
            assert_eq!(detect_encoding(&bytes), encoding);
            assert_eq!(encoding.decode(&bytes), text);
        }
    }

    #[test]
    fn atomic_write_replaces_content_and_cleans_up() {
        let dir = temp_dir("atomic");
        let path = dir.join("doc.md");
        fs::write(&path, "old").unwrap();
        atomic_write(&path, b"new content").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new content");
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".muffrs-"))
            .collect();
        assert!(leftovers.is_empty());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn drafts_round_trip_and_delete() {
        let dir = temp_dir("drafts");
        let store = DraftStore::new(&dir);
        let draft = DraftRecord::new(
            "C:/notes/a.md",
            Some(PathBuf::from("C:/notes/a.md")),
            "a.md",
            "# Unsaved",
            4,
        );
        store.save(&draft).unwrap();
        let loaded = store.load_all();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].source, "# Unsaved");
        store.remove(&draft.id).unwrap();
        assert!(store.load_all().is_empty());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn write_text_file_applies_line_endings_and_encoding() {
        let dir = temp_dir("write");
        let path = dir.join("doc.md");
        write_text_file(&path, "a\nb", LineEnding::Crlf, true, FileEncoding::Utf8Bom).unwrap();
        let loaded = read_text_file(&path).unwrap();
        assert_eq!(loaded.encoding, FileEncoding::Utf8Bom);
        assert_eq!(loaded.text, "a\r\nb\r\n");
        fs::remove_dir_all(&dir).ok();
    }
}
