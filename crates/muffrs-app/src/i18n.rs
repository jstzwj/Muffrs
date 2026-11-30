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
        .map(|text| clean_translation(text.clone()))
        .unwrap_or_else(|| key.to_string())
}

/// Removes Qt `(&X)` keyboard accelerators that do not apply to egui menus.
fn clean_translation(mut text: String) -> String {
    if text.ends_with(')')
        && let Some(start) = text.rfind("(&")
    {
        let accelerator = &text[start + 2..text.len() - 1];
        if !accelerator.is_empty() && accelerator.chars().all(|ch| ch.is_ascii_alphanumeric()) {
            text.truncate(start);
            text = text.trim_end().to_string();
        }
    }
    text
}

/// Returns the locale-appropriate colon separator for `Label: value` rows.
pub fn colon(lang: &str) -> &'static str {
    match lang {
        "zh_CN" | "zh_TW" | "ja" => "：",
        "fr" => " :",
        _ => ":",
    }
}

/// Formats a localized `Label` plus locale-appropriate colon.
pub fn label_with_colon(lang: &str, key: &str) -> String {
    format!("{}{}", tr(lang, key), colon(lang))
}

/// Translates a source string and substitutes Muffin-style `%1`..`%N` placeholders.
pub fn trf(lang: &str, key: &str, args: &[&dyn std::fmt::Display]) -> String {
    let mut text = tr(lang, key);
    for (index, arg) in args.iter().enumerate() {
        text = text.replace(&format!("%{}", index + 1), &arg.to_string());
    }
    text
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
            parse_catalog(
                include_str!("../../../resources/translations/zh_CN.json"),
                include_str!("../../../resources/translations/overrides/zh_CN.json"),
            )
        })),
        "zh_TW" => Some(ZH_TW.get_or_init(|| {
            parse_catalog(
                include_str!("../../../resources/translations/zh_TW.json"),
                include_str!("../../../resources/translations/overrides/zh_TW.json"),
            )
        })),
        "ja" => Some(JA.get_or_init(|| {
            parse_catalog(
                include_str!("../../../resources/translations/ja.json"),
                include_str!("../../../resources/translations/overrides/ja.json"),
            )
        })),
        "ko" => Some(KO.get_or_init(|| {
            parse_catalog(
                include_str!("../../../resources/translations/ko.json"),
                include_str!("../../../resources/translations/overrides/ko.json"),
            )
        })),
        "vi" => Some(VI.get_or_init(|| {
            parse_catalog(
                include_str!("../../../resources/translations/vi.json"),
                include_str!("../../../resources/translations/overrides/vi.json"),
            )
        })),
        "fr" => Some(FR.get_or_init(|| {
            parse_catalog(
                include_str!("../../../resources/translations/fr.json"),
                include_str!("../../../resources/translations/overrides/fr.json"),
            )
        })),
        "es" => Some(ES.get_or_init(|| {
            parse_catalog(
                include_str!("../../../resources/translations/es.json"),
                include_str!("../../../resources/translations/overrides/es.json"),
            )
        })),
        "de" => Some(DE.get_or_init(|| {
            parse_catalog(
                include_str!("../../../resources/translations/de.json"),
                include_str!("../../../resources/translations/overrides/de.json"),
            )
        })),
        "pt_BR" => Some(PT_BR.get_or_init(|| {
            parse_catalog(
                include_str!("../../../resources/translations/pt_BR.json"),
                include_str!("../../../resources/translations/overrides/pt_BR.json"),
            )
        })),
        "ru" => Some(RU.get_or_init(|| {
            parse_catalog(
                include_str!("../../../resources/translations/ru.json"),
                include_str!("../../../resources/translations/overrides/ru.json"),
            )
        })),
        "it" => Some(IT.get_or_init(|| {
            parse_catalog(
                include_str!("../../../resources/translations/it.json"),
                include_str!("../../../resources/translations/overrides/it.json"),
            )
        })),
        "tr" => Some(TR.get_or_init(|| {
            parse_catalog(
                include_str!("../../../resources/translations/tr.json"),
                include_str!("../../../resources/translations/overrides/tr.json"),
            )
        })),
        "pl" => Some(PL.get_or_init(|| {
            parse_catalog(
                include_str!("../../../resources/translations/pl.json"),
                include_str!("../../../resources/translations/overrides/pl.json"),
            )
        })),
        "nl" => Some(NL.get_or_init(|| {
            parse_catalog(
                include_str!("../../../resources/translations/nl.json"),
                include_str!("../../../resources/translations/overrides/nl.json"),
            )
        })),
        _ => None,
    }
}

macro_rules! help_files {
    ($topic:ident, $dir:literal) => {
        match $topic {
            "quick-start" => {
                include_str!(concat!("../../../resources/help/", $dir, "quick-start.md"))
            }
            "markdown-reference" => include_str!(concat!(
                "../../../resources/help/",
                $dir,
                "markdown-reference.md"
            )),
            _ => include_str!(concat!(
                "../../../resources/help/",
                $dir,
                "acknowledgements.md"
            )),
        }
    };
}

/// Returns the embedded, localized help document for a topic.
pub fn help_document(lang: &str, topic: &str) -> &'static str {
    match lang {
        "de" => help_files!(topic, "de/"),
        "es" => help_files!(topic, "es/"),
        "fr" => help_files!(topic, "fr/"),
        "it" => help_files!(topic, "it/"),
        "ja" => help_files!(topic, "ja/"),
        "ko" => help_files!(topic, "ko/"),
        "nl" => help_files!(topic, "nl/"),
        "pl" => help_files!(topic, "pl/"),
        "pt_BR" => help_files!(topic, "pt_BR/"),
        "ru" => help_files!(topic, "ru/"),
        "tr" => help_files!(topic, "tr/"),
        "vi" => help_files!(topic, "vi/"),
        "zh_CN" => help_files!(topic, "zh_CN/"),
        "zh_TW" => help_files!(topic, "zh_TW/"),
        _ => help_files!(topic, ""),
    }
}

fn parse_catalog(json: &str, overrides: &str) -> HashMap<String, String> {
    let mut catalog = serde_json::from_str::<HashMap<String, String>>(json).unwrap_or_default();
    if let Ok(localized) = serde_json::from_str::<HashMap<String, String>>(overrides) {
        catalog.extend(localized);
    }
    catalog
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

    #[test]
    fn all_command_and_menu_labels_are_translated() {
        use muffrs_core::commands::MenuItem;

        fn check_items(items: &[MenuItem], map: &HashMap<String, String>, lang: &str) {
            for item in items {
                match item {
                    MenuItem::Action(_) | MenuItem::Separator => {}
                    MenuItem::Submenu { title, children } => {
                        assert!(
                            map.contains_key(*title),
                            "{} is missing submenu title {:?}",
                            lang,
                            title
                        );
                        check_items(children, map, lang);
                    }
                    MenuItem::DynamicSubmenu { title, .. } => {
                        assert!(
                            map.contains_key(*title),
                            "{} is missing dynamic submenu title {:?}",
                            lang,
                            title
                        );
                    }
                }
            }
        }

        let specs = muffrs_core::commands::main_menu_spec();
        let commands = muffrs_core::commands::command_declarations();
        for lang in SUPPORTED_LANGUAGES {
            if lang.code == "en" {
                continue;
            }
            let map = catalog(lang.code).expect("catalog");
            for command in commands {
                assert!(
                    map.contains_key(command.label),
                    "{} is missing command label {:?}",
                    lang.code,
                    command.label
                );
            }
            for spec in &specs {
                assert!(
                    map.contains_key(spec.title),
                    "{} is missing menu title {:?}",
                    lang.code,
                    spec.title
                );
                check_items(&spec.items, map, lang.code);
            }
        }
    }

    #[test]
    fn no_hardcoded_ui_strings_in_view_code() {
        const SOURCES: &[(&str, &str)] = &[
            ("app.rs", include_str!("app.rs")),
            ("editor.rs", include_str!("editor.rs")),
            ("render.rs", include_str!("render.rs")),
            ("sidebar.rs", include_str!("sidebar.rs")),
        ];
        const PATTERNS: &[&str] = &[
            "ui.label(\"",
            "ui.button(\"",
            "ui.small_button(\"",
            "ui.weak(\"",
            "ui.strong(\"",
            "ui.heading(\"",
            "RichText::new(\"",
            ".hint_text(\"",
            ".on_hover_text(\"",
            "Window::new(\"",
        ];
        for (name, source) in SOURCES {
            for (line_no, line) in source.lines().enumerate() {
                for pattern in PATTERNS {
                    if let Some(start) = line.find(pattern) {
                        let rest = &line[start + pattern.len()..];
                        if let Some(end) = rest.find('"') {
                            let literal = &rest[..end];
                            if literal.chars().any(|c| c.is_ascii_alphabetic())
                                && literal.contains(' ')
                            {
                                panic!(
                                    "{name}:{} has hardcoded UI text {literal:?}; wrap it in tr()/trf()",
                                    line_no + 1
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn all_localized_help_documents_load() {
        for lang in SUPPORTED_LANGUAGES {
            for topic in ["quick-start", "markdown-reference", "acknowledgements"] {
                let body = help_document(lang.code, topic);
                assert!(
                    body.len() > 100,
                    "{} help document {} is too short",
                    lang.code,
                    topic
                );
            }
        }
    }

    #[test]
    fn qt_accelerators_are_removed() {
        assert_eq!(clean_translation("文件(&F)".to_string()), "文件");
        assert_eq!(clean_translation("Bestand".to_string()), "Bestand");
        assert_eq!(clean_translation("A (B)".to_string()), "A (B)");
    }

    #[test]
    fn locale_colons_are_applied() {
        assert_eq!(colon("en"), ":");
        assert_eq!(colon("de"), ":");
        assert_eq!(colon("fr"), " :");
        assert_eq!(colon("zh_CN"), "：");
        assert_eq!(colon("ja"), "：");
        assert!(label_with_colon("fr", "Theme").ends_with(" :"));
        assert!(label_with_colon("zh_CN", "Theme").ends_with('：'));
    }

    #[test]
    fn overrides_and_placeholders_are_localized() {
        for lang in SUPPORTED_LANGUAGES {
            let saved = tr(lang.code, "Saved %1 · %2 characters");
            assert!(
                !saved.is_empty(),
                "{} is missing the saved message",
                lang.code
            );
            let rendered = trf(lang.code, "Saved %1 · %2 characters", &[&3, &42]);
            assert!(!rendered.contains("%1") && !rendered.contains("%2"));
            assert!(rendered.contains('3') && rendered.contains("42"));
            assert!(!tr(lang.code, "No automatic action").is_empty());
            assert!(!tr(lang.code, "About Muffrs").is_empty());
        }
    }
}
