//! UI localization catalog mirroring Muffin's 15 supported UI languages.
//!
//! The catalogs are generated from Muffin's Qt Linguist sources (`translations/muffin_*.ts`)
//! and embedded at build time. English is the source language and falls back to the key.

use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiLanguage {
    pub code: &'static str,
    pub native_name: &'static str,
    pub english_name: &'static str,
}

/// All 15 UI languages supported by Muffin.
pub const SUPPORTED_LANGUAGES: &[UiLanguage] = &[
    UiLanguage {
        code: "en",
        native_name: "English",
        english_name: "English",
    },
    UiLanguage {
        code: "zh_CN",
        native_name: "简体中文",
        english_name: "Simplified Chinese",
    },
    UiLanguage {
        code: "zh_TW",
        native_name: "繁體中文",
        english_name: "Traditional Chinese",
    },
    UiLanguage {
        code: "ja",
        native_name: "日本語",
        english_name: "Japanese",
    },
    UiLanguage {
        code: "ko",
        native_name: "한국어",
        english_name: "Korean",
    },
    UiLanguage {
        code: "vi",
        native_name: "Tiếng Việt",
        english_name: "Vietnamese",
    },
    UiLanguage {
        code: "fr",
        native_name: "Français",
        english_name: "French",
    },
    UiLanguage {
        code: "es",
        native_name: "Español",
        english_name: "Spanish",
    },
    UiLanguage {
        code: "de",
        native_name: "Deutsch",
        english_name: "German",
    },
    UiLanguage {
        code: "pt_BR",
        native_name: "Português (Brasil)",
        english_name: "Portuguese (Brazil)",
    },
    UiLanguage {
        code: "ru",
        native_name: "Русский",
        english_name: "Russian",
    },
    UiLanguage {
        code: "it",
        native_name: "Italiano",
        english_name: "Italian",
    },
    UiLanguage {
        code: "tr",
        native_name: "Türkçe",
        english_name: "Turkish",
    },
    UiLanguage {
        code: "pl",
        native_name: "Polski",
        english_name: "Polish",
    },
    UiLanguage {
        code: "nl",
        native_name: "Nederlands",
        english_name: "Dutch",
    },
];

/// Returns the native display name for a language code.
pub fn native_name(code: &str) -> &'static str {
    SUPPORTED_LANGUAGES
        .iter()
        .find(|lang| lang.code == code)
        .map_or("English", |lang| lang.native_name)
}

/// Translates a source string for the requested UI language.
///
/// Unknown keys and the `en` catalog return the key unchanged, matching Qt's source-string
/// fallback behavior.
pub fn tr(lang: &str, key: &str) -> String {
    if lang == "en" {
        return key.to_string();
    }
    catalog(lang)
        .and_then(|map| map.get(key))
        .cloned()
        .unwrap_or_else(|| key.to_string())
}

fn catalog(lang: &str) -> Option<&'static HashMap<String, String>> {
    static ZH_CN: OnceLock<HashMap<String, String>> = OnceLock::new();
    static ZH_TW: OnceLock<HashMap<String, String>> = OnceLock::new();
    static JA: OnceLock<HashMap<String, String>> = OnceLock::new();
    static KO: OnceLock<HashMap<String, String>> = OnceLock::new();
    static VI: OnceLock<HashMap<String, String>> = OnceLock::new();
    static FR: OnceLock<HashMap<String, String>> = OnceLock::new();
    static ES: OnceLock<HashMap<String, String>> = OnceLock::new();
    static DE: OnceLock<HashMap<String, String>> = OnceLock::new();
    static PT_BR: OnceLock<HashMap<String, String>> = OnceLock::new();
    static RU: OnceLock<HashMap<String, String>> = OnceLock::new();
    static IT: OnceLock<HashMap<String, String>> = OnceLock::new();
    static TR: OnceLock<HashMap<String, String>> = OnceLock::new();
    static PL: OnceLock<HashMap<String, String>> = OnceLock::new();
    static NL: OnceLock<HashMap<String, String>> = OnceLock::new();

    match lang {
        "zh_CN" => Some(ZH_CN.get_or_init(|| {
            parse_catalog(include_str!("../../../resources/translations/zh_CN.json"))
        })),
        "zh_TW" => Some(ZH_TW.get_or_init(|| {
            parse_catalog(include_str!("../../../resources/translations/zh_TW.json"))
        })),
        "ja" => Some(JA.get_or_init(|| {
            parse_catalog(include_str!("../../../resources/translations/ja.json"))
        })),
        "ko" => Some(KO.get_or_init(|| {
            parse_catalog(include_str!("../../../resources/translations/ko.json"))
        })),
        "vi" => Some(VI.get_or_init(|| {
            parse_catalog(include_str!("../../../resources/translations/vi.json"))
        })),
        "fr" => Some(FR.get_or_init(|| {
            parse_catalog(include_str!("../../../resources/translations/fr.json"))
        })),
        "es" => Some(ES.get_or_init(|| {
            parse_catalog(include_str!("../../../resources/translations/es.json"))
        })),
        "de" => Some(DE.get_or_init(|| {
            parse_catalog(include_str!("../../../resources/translations/de.json"))
        })),
        "pt_BR" => Some(PT_BR.get_or_init(|| {
            parse_catalog(include_str!("../../../resources/translations/pt_BR.json"))
        })),
        "ru" => Some(RU.get_or_init(|| {
            parse_catalog(include_str!("../../../resources/translations/ru.json"))
        })),
        "it" => Some(IT.get_or_init(|| {
            parse_catalog(include_str!("../../../resources/translations/it.json"))
        })),
        "tr" => Some(TR.get_or_init(|| {
            parse_catalog(include_str!("../../../resources/translations/tr.json"))
        })),
        "pl" => Some(PL.get_or_init(|| {
            parse_catalog(include_str!("../../../resources/translations/pl.json"))
        })),
        "nl" => Some(NL.get_or_init(|| {
            parse_catalog(include_str!("../../../resources/translations/nl.json"))
        })),
        _ => None,
    }
}

fn parse_catalog(json: &str) -> HashMap<String, String> {
    serde_json::from_str::<HashMap<String, String>>(json).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_catalogs_parse_and_translate_menu_labels() {
        for lang in SUPPORTED_LANGUAGES {
            assert_eq!(tr("en", "File"), "File");
            if lang.code == "en" {
                continue;
            }
            assert!(
                !catalog(lang.code).is_some_and(HashMap::is_empty),
                "{} catalog failed to parse",
                lang.code
            );
            let translated = tr(lang.code, "Preferences...");
            assert!(
                !translated.is_empty() && translated != "Preferences...",
                "{} is missing the Preferences label",
                lang.code
            );
        }
    }

    #[test]
    fn unknown_keys_fall_back_to_source() {
        assert_eq!(
            tr("de", "A key that does not exist"),
            "A key that does not exist"
        );
    }
}
