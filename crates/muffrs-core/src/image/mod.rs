//! Image insertion policy — mirrors `G:\github\Muffin\src\image\`.

use serde::{Deserialize, Serialize};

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
