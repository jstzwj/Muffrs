//! Image insertion policy and file operations — mirrors `G:\github\Muffin\src\image\`.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// The 6 configurable image insertion actions supported by Muffin.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ImageInsertAction {
    #[default]
    NoAction,
    CopyToCurrentDir,
    CopyToAssets,
    CopyToFilenameAssets,
    Upload,
    CopyToCustomFolder(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImagePolicy {
    pub action: ImageInsertAction,
    pub prefer_relative_path: bool,
    pub leading_slash: bool,
    pub url_escape_spaces: bool,
    pub custom_upload_command: String,
}

impl Default for ImagePolicy {
    fn default() -> Self {
        Self {
            action: ImageInsertAction::NoAction,
            prefer_relative_path: true,
            leading_slash: false,
            url_escape_spaces: true,
            custom_upload_command: String::new(),
        }
    }
}

#[derive(Debug, Error)]
pub enum ImageInsertError {
    #[error("image I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("upload actions require a custom upload command")]
    UploadNotConfigured,
    #[error("the document must be saved before copying images beside it")]
    DocumentNotSaved,
}

/// Result of applying the insertion policy to one image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageInsertion {
    /// Path to write inside the Markdown image link.
    pub markdown_path: String,
    /// Destination file when the policy copied the image.
    pub copied_to: Option<PathBuf>,
}

/// Copies (when configured) an image and returns the Markdown-safe link path.
pub fn apply_image_policy(
    source: &Path,
    document_path: Option<&Path>,
    policy: &ImagePolicy,
) -> Result<ImageInsertion, ImageInsertError> {
    let document_dir = document_path.and_then(Path::parent);
    let (destination_dir, copy) = match &policy.action {
        ImageInsertAction::NoAction | ImageInsertAction::Upload => (None, false),
        ImageInsertAction::CopyToCurrentDir => (
            Some(
                document_dir
                    .ok_or(ImageInsertError::DocumentNotSaved)?
                    .to_path_buf(),
            ),
            true,
        ),
        ImageInsertAction::CopyToAssets => {
            let dir = document_dir.ok_or(ImageInsertError::DocumentNotSaved)?;
            (Some(dir.join("assets")), true)
        }
        ImageInsertAction::CopyToFilenameAssets => {
            let dir = document_dir.ok_or(ImageInsertError::DocumentNotSaved)?;
            let stem = document_path.and_then(Path::file_stem).map_or_else(
                || "document".to_string(),
                |s| s.to_string_lossy().into_owned(),
            );
            (Some(dir.join(format!("{stem}.assets"))), true)
        }
        ImageInsertAction::CopyToCustomFolder(folder) => {
            let path = PathBuf::from(folder);
            let dir = if path.is_absolute() {
                path
            } else {
                document_dir
                    .ok_or(ImageInsertError::DocumentNotSaved)?
                    .join(path)
            };
            (Some(dir), true)
        }
    };

    if matches!(policy.action, ImageInsertAction::Upload) {
        return Err(ImageInsertError::UploadNotConfigured);
    }

    let mut copied_to = None;
    let effective = if copy {
        let dir = destination_dir.expect("copy policy has a destination");
        fs::create_dir_all(&dir)?;
        let file_name = source.file_name().map_or_else(
            || "image.png".to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let target = unique_destination(&dir, &file_name);
        if source != target {
            fs::copy(source, &target)?;
        }
        copied_to = Some(target.clone());
        target
    } else {
        source.to_path_buf()
    };

    let markdown_path = format_link_path(&effective, document_dir, policy);
    Ok(ImageInsertion {
        markdown_path,
        copied_to,
    })
}

/// Formats a link path relative to the document (or absolute) with the policy's escaping rules.
pub fn format_link_path(path: &Path, document_dir: Option<&Path>, policy: &ImagePolicy) -> String {
    let relative = if policy.prefer_relative_path {
        document_dir
            .and_then(|dir| pathdiff(path, dir))
            .unwrap_or_else(|| path.to_path_buf())
    } else {
        path.to_path_buf()
    };
    let mut out = relative.to_string_lossy().replace('\\', "/");
    if policy.url_escape_spaces {
        out = out.replace(' ', "%20");
    }
    if policy.leading_slash && !out.starts_with('/') && !out.contains("://") {
        out.insert(0, '/');
    }
    out
}

fn unique_destination(dir: &Path, file_name: &str) -> PathBuf {
    let initial = dir.join(file_name);
    if !initial.exists() {
        return initial;
    }
    let stem = Path::new(file_name)
        .file_stem()
        .map_or_else(|| "image".to_string(), |s| s.to_string_lossy().into_owned());
    let extension = Path::new(file_name)
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    for index in 1..10_000 {
        let candidate = dir.join(format!("{stem}-{index}{extension}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(format!("{stem}-copy{extension}"))
}

/// Returns `path` relative to `base` when possible, without touching the filesystem.
fn pathdiff(path: &Path, base: &Path) -> Option<PathBuf> {
    let path_components: Vec<_> = path.components().collect();
    let base_components: Vec<_> = base.components().collect();
    let common = path_components
        .iter()
        .zip(base_components.iter())
        .take_while(|(a, b)| a == b)
        .count();
    if common == 0 {
        return None;
    }
    let mut out = PathBuf::new();
    for _ in common..base_components.len() {
        out.push("..");
    }
    for component in &path_components[common..] {
        out.push(component);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "muffrs-image-test-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn copy_to_assets_creates_folder_and_relative_link() {
        let root = temp_dir("assets");
        let docs = root.join("notes");
        fs::create_dir_all(&docs).unwrap();
        let image = root.join("shot one.png");
        fs::write(&image, b"png").unwrap();
        let document = docs.join("note.md");
        let policy = ImagePolicy {
            action: ImageInsertAction::CopyToAssets,
            ..Default::default()
        };
        let insertion = apply_image_policy(&image, Some(&document), &policy).unwrap();
        assert_eq!(insertion.markdown_path, "assets/shot%20one.png");
        assert!(docs.join("assets").join("shot one.png").is_file());
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn no_action_uses_absolute_path_when_no_document_exists() {
        let root = temp_dir("noaction");
        let image = root.join("a.png");
        fs::write(&image, b"x").unwrap();
        let insertion = apply_image_policy(&image, None, &ImagePolicy::default()).unwrap();
        assert!(insertion.copied_to.is_none());
        assert!(insertion.markdown_path.ends_with("a.png"));
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn filename_assets_uses_document_stem() {
        let root = temp_dir("stem");
        let image = root.join("px.png");
        fs::write(&image, b"x").unwrap();
        let document = root.join("My Note.md");
        let policy = ImagePolicy {
            action: ImageInsertAction::CopyToFilenameAssets,
            ..Default::default()
        };
        let insertion = apply_image_policy(&image, Some(&document), &policy).unwrap();
        assert_eq!(insertion.markdown_path, "My%20Note.assets/px.png");
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn custom_folder_relative_to_document() {
        let root = temp_dir("custom");
        let image = root.join("px.png");
        fs::write(&image, b"x").unwrap();
        let document = root.join("doc.md");
        let policy = ImagePolicy {
            action: ImageInsertAction::CopyToCustomFolder("media/2026".to_string()),
            ..Default::default()
        };
        let insertion = apply_image_policy(&image, Some(&document), &policy).unwrap();
        assert_eq!(insertion.markdown_path, "media/2026/px.png");
        assert!(root.join("media/2026/px.png").is_file());
        fs::remove_dir_all(&root).ok();
    }
}
