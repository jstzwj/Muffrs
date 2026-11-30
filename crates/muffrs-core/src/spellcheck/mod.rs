//! Spell checking foundation — mirrors `G:\github\Muffin\src\spellcheck\`.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

/// The 11 bundled dictionary language codes supported by Muffin.
pub const BUNDLED_DICTIONARY_LANGUAGES: &[&str] = &[
    "en_US", "en_GB", "de_DE", "es_ES", "fr_FR", "it_IT", "nl_NL", "pl_PL", "pt_BR", "ru_RU",
    "tr_TR",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpellCheckConfig {
    pub enabled: bool,
    pub language: String,
    pub ignored_words: HashSet<String>,
}

impl Default for SpellCheckConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            language: "en_US".to_string(),
            ignored_words: HashSet::new(),
        }
    }
}
