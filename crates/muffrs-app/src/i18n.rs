//! UI localization catalog mirroring Muffin's 15 supported UI languages.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiLanguage {
    pub code: &'static str,
    pub native_name: &'static str,
}

/// All 15 UI languages supported by Muffin.
pub const SUPPORTED_LANGUAGES: &[UiLanguage] = &[
    UiLanguage {
        code: "en",
        native_name: "English",
    },
    UiLanguage {
        code: "zh_CN",
        native_name: "简体中文",
    },
    UiLanguage {
        code: "zh_TW",
        native_name: "繁體中文",
    },
    UiLanguage {
        code: "ja",
        native_name: "日本語",
    },
    UiLanguage {
        code: "ko",
        native_name: "한국어",
    },
    UiLanguage {
        code: "vi",
        native_name: "Tiếng Việt",
    },
    UiLanguage {
        code: "fr",
        native_name: "Français",
    },
    UiLanguage {
        code: "es",
        native_name: "Español",
    },
    UiLanguage {
        code: "de",
        native_name: "Deutsch",
    },
    UiLanguage {
        code: "pt_BR",
        native_name: "Português (Brasil)",
    },
    UiLanguage {
        code: "ru",
        native_name: "Русский",
    },
    UiLanguage {
        code: "it",
        native_name: "Italiano",
    },
    UiLanguage {
        code: "tr",
        native_name: "Türkçe",
    },
    UiLanguage {
        code: "pl",
        native_name: "Polski",
    },
    UiLanguage {
        code: "nl",
        native_name: "Nederlands",
    },
];

pub fn tr<'a>(lang: &str, key: &'a str) -> &'a str {
    if lang.starts_with("zh_CN") {
        match key {
            "File" => "文件",
            "Edit" => "编辑",
            "Paragraph" => "段落",
            "Insert" => "插入",
            "Format" => "格式",
            "View" => "视图",
            "Theme" => "主题",
            "Help" => "帮助",
            "Outline" => "大纲",
            "Files" => "文件",
            "Search" => "搜索",
            "New" => "新建",
            "Open..." => "打开...",
            "Open Folder..." => "打开文件夹...",
            "Quick Open..." => "快速打开...",
            "Open Recent" => "打开最近文件",
            "Save" => "保存",
            "Save As..." => "另存为...",
            "Save All" => "全部保存",
            "Reveal in File Manager" => "在文件管理器中显示",
            "Export" => "导出",
            "Preferences..." => "偏好设置...",
            "Close" => "关闭",
            "Quit" => "退出",
            "Undo" => "撤销",
            "Redo" => "重做",
            "Find..." => "查找...",
            "Replace..." => "替换...",
            "Find in Folder..." => "在文件夹中查找...",
            "Lock Editing" => "锁定编辑",
            "Unlock Editing" => "解锁编辑",
            "Toggle Sidebar" => "切换侧边栏",
            "Source Code Mode" => "源代码模式",
            "Split View" => "分屏视图",
            "Focus Mode" => "专注模式",
            "Typewriter Mode" => "打字机模式",
            "Status Bar" => "状态栏",
            "Actual Size" => "实际大小",
            "Zoom In" => "放大",
            "Zoom Out" => "缩小",
            "Always on Top" => "窗口置顶",
            "Quick Start" => "快速入门",
            "Markdown Reference" => "Markdown 参考",
            "About Muffrs" => "关于 Muffrs",
            _ => key,
        }
    } else {
        key
    }
}
