//! Unified theme system — mirrors `G:\github\Muffin\src\theme\`.
//!
//! Includes Muffin's 5 built-in themes (`github`, `newsprint`, `night`, `pixyll`, `whitey`)
//! plus dynamic custom `.css` and `.json` theme loading from the themes folder.

use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;
use serde::{Deserialize, Serialize};

/// Device-independent sRGBA color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RgbaColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl RgbaColor {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn to_css_hex(self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!(
                "rgba({}, {}, {}, {:.2})",
                self.r,
                self.g,
                self.b,
                f32::from(self.a) / 255.0
            )
        }
    }

    pub fn from_css(input: &str) -> Option<Self> {
        let s = input.trim();
        if let Some(hex) = s.strip_prefix('#') {
            return match hex.len() {
                3 => {
                    let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                    let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                    let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                    Some(Self::rgb(r, g, b))
                }
                6 => {
                    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                    Some(Self::rgb(r, g, b))
                }
                8 => {
                    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                    let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                    Some(Self::rgba(r, g, b, a))
                }
                _ => None,
            };
        }
        if let Some(inner) = s.strip_prefix("rgb(").and_then(|v| v.strip_suffix(')')) {
            let parts: Vec<&str> = inner.split(',').collect();
            if parts.len() == 3 {
                let r = parts[0].trim().parse::<u8>().ok()?;
                let g = parts[1].trim().parse::<u8>().ok()?;
                let b = parts[2].trim().parse::<u8>().ok()?;
                return Some(Self::rgb(r, g, b));
            }
        }
        if let Some(inner) = s.strip_prefix("rgba(").and_then(|v| v.strip_suffix(')')) {
            let parts: Vec<&str> = inner.split(',').collect();
            if parts.len() == 4 {
                let r = parts[0].trim().parse::<u8>().ok()?;
                let g = parts[1].trim().parse::<u8>().ok()?;
                let b = parts[2].trim().parse::<u8>().ok()?;
                let af = parts[3].trim().parse::<f32>().ok()?.clamp(0.0, 1.0);
                return Some(Self::rgba(r, g, b, (af * 255.0).round() as u8));
            }
        }
        match s.to_ascii_lowercase().as_str() {
            "white" => Some(Self::rgb(255, 255, 255)),
            "black" => Some(Self::rgb(0, 0, 0)),
            _ => None,
        }
    }

    pub fn relative_luminance(self) -> f32 {
        (0.2126 * f32::from(self.r) + 0.7152 * f32::from(self.g) + 0.0722 * f32::from(self.b))
            / 255.0
    }
}

/// Lightweight metadata for listing themes in the Theme menu without parsing CSS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeDescriptor {
    pub id: String,
    pub label: String,
    pub is_built_in: bool,
    pub source_path: Option<PathBuf>,
}

/// Unified color palette driving both the rendered document and application chrome —
/// mirrors `muffin::ThemeColors`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeColors {
    // Document / editor palette
    pub background: RgbaColor,
    pub text: RgbaColor,
    pub muted: RgbaColor,
    pub link: RgbaColor,
    pub code_background: RgbaColor,
    pub code_block_background: RgbaColor,
    pub code_border: RgbaColor,
    pub quote_border: RgbaColor,
    pub blockquote_background: RgbaColor,
    pub table_border: RgbaColor,
    pub table_header_background: RgbaColor,
    pub table_alternate_background: RgbaColor,
    pub highlight: RgbaColor,
    pub selection: RgbaColor,

    // Chrome / window surface palette
    pub chrome_background: RgbaColor,
    pub chrome_text: RgbaColor,
    pub chrome_muted: RgbaColor,
    pub chrome_disabled: RgbaColor,
    pub surface: RgbaColor,
    pub border: RgbaColor,
    pub hover: RgbaColor,
    pub selected: RgbaColor,
    pub accent: RgbaColor,

    pub serif_body: bool,
    pub is_dark: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ContentWidth {
    #[default]
    ThemeDefault,
    Narrow,
    Comfortable,
    Wide,
    FullWidth,
}

impl ContentWidth {
    pub fn max_width_px(self, theme_default: f32) -> f32 {
        match self {
            Self::ThemeDefault => theme_default,
            Self::Narrow => 680.0,
            Self::Comfortable => 860.0,
            Self::Wide => 1080.0,
            Self::FullWidth => f32::INFINITY,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::ThemeDefault => "Theme Default",
            Self::Narrow => "Narrow (680px)",
            Self::Comfortable => "Comfortable (860px)",
            Self::Wide => "Wide (1080px)",
            Self::FullWidth => "Full Width",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeTypography {
    pub body_size_px: f32,
    pub line_height: f32,
    pub heading_scales: [f32; 6],
    pub max_content_width: f32,
    pub center_headings_1_to_3: bool,
}

impl Default for ThemeTypography {
    fn default() -> Self {
        Self {
            body_size_px: 16.0,
            line_height: 1.6,
            heading_scales: [2.0, 1.5, 1.25, 1.1, 1.0, 0.92],
            max_content_width: 860.0,
            center_headings_1_to_3: false,
        }
    }
}

/// Complete runtime theme definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeDefinition {
    pub id: String,
    pub label: String,
    pub is_built_in: bool,
    pub colors: ThemeColors,
    pub typography: ThemeTypography,
    pub raw_css: Option<String>,
}

impl ThemeDefinition {
    pub fn builtin(id: &str) -> Option<Self> {
        match id.to_ascii_lowercase().as_str() {
            "github" => Some(Self::github()),
            "newsprint" => Some(Self::newsprint()),
            "night" => Some(Self::night()),
            "pixyll" => Some(Self::pixyll()),
            "whitey" => Some(Self::whitey()),
            _ => None,
        }
    }

    /// Built-in GitHub theme — matches `resources/themes/github.css`.
    pub fn github() -> Self {
        Self {
            id: "github".to_string(),
            label: "GitHub".to_string(),
            is_built_in: true,
            colors: ThemeColors {
                background: RgbaColor::rgb(255, 255, 255),
                text: RgbaColor::rgb(51, 51, 51),
                muted: RgbaColor::rgb(119, 119, 119),
                link: RgbaColor::rgb(65, 131, 196),
                code_background: RgbaColor::rgb(243, 244, 244),
                code_block_background: RgbaColor::rgb(248, 248, 248),
                code_border: RgbaColor::rgb(231, 234, 237),
                quote_border: RgbaColor::rgb(223, 226, 229),
                blockquote_background: RgbaColor::rgba(0, 0, 0, 0),
                table_border: RgbaColor::rgb(223, 226, 229),
                table_header_background: RgbaColor::rgb(248, 248, 248),
                table_alternate_background: RgbaColor::rgb(248, 248, 248),
                highlight: RgbaColor::rgb(255, 243, 168),
                selection: RgbaColor::rgba(65, 131, 196, 70),
                chrome_background: RgbaColor::rgb(250, 250, 250),
                chrome_text: RgbaColor::rgb(51, 51, 51),
                chrome_muted: RgbaColor::rgb(119, 119, 119),
                chrome_disabled: RgbaColor::rgb(170, 170, 170),
                surface: RgbaColor::rgb(250, 250, 250),
                border: RgbaColor::rgb(229, 229, 229),
                hover: RgbaColor::rgb(238, 241, 245),
                selected: RgbaColor::rgb(225, 236, 248),
                accent: RgbaColor::rgb(65, 131, 196),
                serif_body: false,
                is_dark: false,
            },
            typography: ThemeTypography {
                body_size_px: 16.0,
                line_height: 1.6,
                heading_scales: [2.1, 1.65, 1.35, 1.15, 1.0, 0.92],
                max_content_width: 860.0,
                center_headings_1_to_3: false,
            },
            raw_css: None,
        }
    }

    /// Built-in Newsprint theme — matches `resources/themes/newsprint.css`.
    pub fn newsprint() -> Self {
        Self {
            id: "newsprint".to_string(),
            label: "Newsprint".to_string(),
            is_built_in: true,
            colors: ThemeColors {
                background: RgbaColor::rgb(243, 242, 238),
                text: RgbaColor::rgb(31, 9, 9),
                muted: RgbaColor::rgb(102, 102, 102),
                link: RgbaColor::rgb(6, 85, 136),
                code_background: RgbaColor::rgb(232, 230, 223),
                code_block_background: RgbaColor::rgb(236, 234, 227),
                code_border: RgbaColor::rgb(213, 210, 200),
                quote_border: RgbaColor::rgb(186, 186, 186),
                blockquote_background: RgbaColor::rgba(0, 0, 0, 0),
                table_border: RgbaColor::rgb(198, 195, 186),
                table_header_background: RgbaColor::rgb(233, 231, 224),
                table_alternate_background: RgbaColor::rgb(238, 236, 230),
                highlight: RgbaColor::rgb(252, 236, 152),
                selection: RgbaColor::rgba(32, 43, 51, 90),
                chrome_background: RgbaColor::rgb(236, 235, 229),
                chrome_text: RgbaColor::rgb(31, 9, 9),
                chrome_muted: RgbaColor::rgb(68, 68, 68),
                chrome_disabled: RgbaColor::rgb(150, 146, 140),
                surface: RgbaColor::rgb(238, 237, 231),
                border: RgbaColor::rgb(212, 209, 201),
                hover: RgbaColor::rgb(225, 223, 216),
                selected: RgbaColor::rgb(212, 214, 216),
                accent: RgbaColor::rgb(32, 43, 51),
                serif_body: true,
                is_dark: false,
            },
            typography: ThemeTypography {
                body_size_px: 16.0,
                line_height: 1.55,
                heading_scales: [2.0, 1.55, 1.3, 1.15, 1.0, 0.92],
                max_content_width: 760.0,
                center_headings_1_to_3: false,
            },
            raw_css: None,
        }
    }

    /// Built-in Night theme — matches `resources/themes/night.css`.
    pub fn night() -> Self {
        Self {
            id: "night".to_string(),
            label: "Night".to_string(),
            is_built_in: true,
            colors: ThemeColors {
                background: RgbaColor::rgb(54, 59, 64),
                text: RgbaColor::rgb(184, 191, 198),
                muted: RgbaColor::rgb(142, 150, 158),
                link: RgbaColor::rgb(109, 193, 231),
                code_background: RgbaColor::rgb(46, 48, 51),
                code_block_background: RgbaColor::rgb(42, 45, 49),
                code_border: RgbaColor::rgb(78, 84, 92),
                quote_border: RgbaColor::rgb(109, 193, 231),
                blockquote_background: RgbaColor::rgb(47, 51, 56),
                table_border: RgbaColor::rgb(82, 88, 96),
                table_header_background: RgbaColor::rgb(46, 48, 51),
                table_alternate_background: RgbaColor::rgb(50, 54, 59),
                highlight: RgbaColor::rgb(122, 102, 40),
                selection: RgbaColor::rgba(74, 137, 220, 120),
                chrome_background: RgbaColor::rgb(46, 48, 51),
                chrome_text: RgbaColor::rgb(183, 183, 183),
                chrome_muted: RgbaColor::rgb(140, 146, 153),
                chrome_disabled: RgbaColor::rgb(104, 108, 114),
                surface: RgbaColor::rgb(46, 48, 51),
                border: RgbaColor::rgb(85, 85, 85),
                hover: RgbaColor::rgb(70, 74, 82),
                selected: RgbaColor::rgb(66, 98, 138),
                accent: RgbaColor::rgb(109, 193, 231),
                serif_body: false,
                is_dark: true,
            },
            typography: ThemeTypography {
                body_size_px: 16.0,
                line_height: 1.62,
                heading_scales: [2.05, 1.6, 1.35, 1.15, 1.0, 0.92],
                max_content_width: 914.0,
                center_headings_1_to_3: false,
            },
            raw_css: None,
        }
    }

    /// Built-in Pixyll theme — matches `resources/themes/pixyll.css` (serif body).
    pub fn pixyll() -> Self {
        Self {
            id: "pixyll".to_string(),
            label: "Pixyll".to_string(),
            is_built_in: true,
            colors: ThemeColors {
                background: RgbaColor::rgb(255, 255, 255),
                text: RgbaColor::rgb(51, 51, 51),
                muted: RgbaColor::rgb(119, 119, 119),
                link: RgbaColor::rgb(0, 118, 223),
                code_background: RgbaColor::rgb(245, 245, 245),
                code_block_background: RgbaColor::rgb(248, 248, 248),
                code_border: RgbaColor::rgb(230, 230, 230),
                quote_border: RgbaColor::rgb(122, 122, 122),
                blockquote_background: RgbaColor::rgba(0, 0, 0, 0),
                table_border: RgbaColor::rgb(221, 221, 221),
                table_header_background: RgbaColor::rgb(247, 247, 247),
                table_alternate_background: RgbaColor::rgb(250, 250, 250),
                highlight: RgbaColor::rgb(255, 242, 160),
                selection: RgbaColor::rgba(0, 118, 223, 65),
                chrome_background: RgbaColor::rgb(250, 250, 250),
                chrome_text: RgbaColor::rgb(51, 51, 51),
                chrome_muted: RgbaColor::rgb(119, 119, 119),
                chrome_disabled: RgbaColor::rgb(172, 172, 172),
                surface: RgbaColor::rgb(250, 250, 250),
                border: RgbaColor::rgb(228, 228, 228),
                hover: RgbaColor::rgb(240, 240, 240),
                selected: RgbaColor::rgb(224, 237, 250),
                accent: RgbaColor::rgb(0, 118, 223),
                serif_body: true,
                is_dark: false,
            },
            typography: ThemeTypography {
                body_size_px: 16.0,
                line_height: 1.65,
                heading_scales: [2.0, 1.5, 1.25, 1.1, 1.0, 0.92],
                max_content_width: 840.0,
                center_headings_1_to_3: false,
            },
            raw_css: None,
        }
    }

    /// Built-in Whitey theme — matches `resources/themes/whitey.css`.
    pub fn whitey() -> Self {
        Self {
            id: "whitey".to_string(),
            label: "Whitey".to_string(),
            is_built_in: true,
            colors: ThemeColors {
                background: RgbaColor::rgb(254, 254, 254),
                text: RgbaColor::rgb(51, 51, 51),
                muted: RgbaColor::rgb(112, 112, 112),
                link: RgbaColor::rgb(36, 132, 193),
                code_background: RgbaColor::rgb(245, 245, 245),
                code_block_background: RgbaColor::rgb(248, 248, 248),
                code_border: RgbaColor::rgb(228, 228, 228),
                quote_border: RgbaColor::rgb(204, 204, 204),
                blockquote_background: RgbaColor::rgba(0, 0, 0, 0),
                table_border: RgbaColor::rgb(224, 224, 224),
                table_header_background: RgbaColor::rgb(247, 247, 247),
                table_alternate_background: RgbaColor::rgb(251, 251, 251),
                highlight: RgbaColor::rgb(255, 245, 170),
                selection: RgbaColor::rgba(36, 132, 193, 65),
                chrome_background: RgbaColor::rgb(250, 250, 250),
                chrome_text: RgbaColor::rgb(51, 51, 51),
                chrome_muted: RgbaColor::rgb(115, 115, 115),
                chrome_disabled: RgbaColor::rgb(175, 175, 175),
                surface: RgbaColor::rgb(250, 250, 250),
                border: RgbaColor::rgb(230, 230, 230),
                hover: RgbaColor::rgb(242, 242, 242),
                selected: RgbaColor::rgb(228, 239, 248),
                accent: RgbaColor::rgb(36, 132, 193),
                serif_body: true,
                is_dark: false,
            },
            typography: ThemeTypography {
                body_size_px: 17.0,
                line_height: 1.53,
                heading_scales: [2.25, 1.65, 1.35, 1.15, 1.0, 0.92],
                max_content_width: 960.0,
                center_headings_1_to_3: true,
            },
            raw_css: None,
        }
    }

    /// Parses a custom CSS theme file (Typora/Muffin `:root` CSS variables + basic rules).
    pub fn from_css(id: String, css: &str) -> Self {
        let mut theme = Self::github();
        theme.id = id.to_ascii_lowercase();
        theme.label = format_theme_label(&theme.id);
        theme.is_built_in = false;
        theme.raw_css = Some(css.to_string());

        let var_re = Regex::new(r"--([a-zA-Z0-9_-]+)\s*:\s*([^;]+);").expect("valid css var regex");
        for cap in var_re.captures_iter(css) {
            let name = cap[1].trim();
            let val = cap[2].trim();
            if let Some(color) = RgbaColor::from_css(val) {
                match name {
                    "bg-color" => theme.colors.background = color,
                    "text-color" => {
                        theme.colors.text = color;
                        theme.colors.chrome_text = color;
                    }
                    "side-bar-bg-color" => {
                        theme.colors.chrome_background = color;
                        theme.colors.surface = color;
                    }
                    "control-text-color" => theme.colors.chrome_muted = color,
                    "primary-color" => {
                        theme.colors.accent = color;
                        theme.colors.link = color;
                    }
                    "select-text-bg-color" => theme.colors.selection = color,
                    "item-hover-bg-color" => theme.colors.hover = color,
                    "active-file-bg-color" => theme.colors.selected = color,
                    _ => {}
                }
            }
        }
        theme.colors.is_dark = theme.colors.background.relative_luminance() < 0.45;
        theme
    }
}

fn format_theme_label(id: &str) -> String {
    id.split(['-', '_'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Discovers and loads built-in and user-installed themes.
#[derive(Debug, Clone)]
pub struct ThemeManager {
    custom_dir: Option<PathBuf>,
    descriptors: Vec<ThemeDescriptor>,
}

impl Default for ThemeManager {
    fn default() -> Self {
        Self::new(None)
    }
}

impl ThemeManager {
    pub fn new(custom_dir: Option<PathBuf>) -> Self {
        let mut mgr = Self {
            custom_dir,
            descriptors: Vec::new(),
        };
        mgr.refresh();
        mgr
    }

    pub fn refresh(&mut self) {
        self.descriptors = ["github", "newsprint", "night", "pixyll", "whitey"]
            .into_iter()
            .filter_map(|id| {
                let def = ThemeDefinition::builtin(id)?;
                Some(ThemeDescriptor {
                    id: def.id,
                    label: def.label,
                    is_built_in: true,
                    source_path: None,
                })
            })
            .collect();

        if let Some(dir) = &self.custom_dir
            && let Ok(entries) = fs::read_dir(dir)
        {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                    continue;
                };
                if !ext.eq_ignore_ascii_case("css") && !ext.eq_ignore_ascii_case("json") {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                let id = stem.to_ascii_lowercase();
                if self.descriptors.iter().any(|d| d.id == id) {
                    continue;
                }
                self.descriptors.push(ThemeDescriptor {
                    label: format_theme_label(&id),
                    id,
                    is_built_in: false,
                    source_path: Some(path),
                });
            }
        }
    }

    pub fn themes(&self) -> &[ThemeDescriptor] {
        &self.descriptors
    }

    pub fn load(&self, id: &str) -> ThemeDefinition {
        if let Some(builtin) = ThemeDefinition::builtin(id) {
            return builtin;
        }
        if let Some(desc) = self
            .descriptors
            .iter()
            .find(|d| d.id.eq_ignore_ascii_case(id))
            && let Some(path) = &desc.source_path
            && let Ok(theme) = load_custom_theme(path, &desc.id)
        {
            return theme;
        }
        ThemeDefinition::github()
    }
}

fn load_custom_theme(path: &Path, id: &str) -> std::io::Result<ThemeDefinition> {
    let raw = fs::read_to_string(path)?;
    if path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        && let Ok(parsed) = serde_json::from_str::<ThemeDefinition>(&raw)
    {
        return Ok(parsed);
    }
    Ok(ThemeDefinition::from_css(id.to_string(), &raw))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_all_five_muffin_builtin_themes() {
        let mgr = ThemeManager::default();
        let ids: Vec<&str> = mgr.themes().iter().map(|t| t.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["github", "newsprint", "night", "pixyll", "whitey"]
        );
        assert!(mgr.load("night").colors.is_dark);
        assert!(!mgr.load("github").colors.is_dark);
        assert!(mgr.load("pixyll").colors.serif_body);
    }

    #[test]
    fn parses_css_theme_variables() {
        let css = ":root { --bg-color: #1e1e2e; --text-color: #cdd6f4; --primary-color: #89b4fa; }";
        let theme = ThemeDefinition::from_css("catppuccin-mocha".to_string(), css);
        assert_eq!(theme.label, "Catppuccin Mocha");
        assert!(theme.colors.is_dark);
        assert_eq!(theme.colors.background, RgbaColor::rgb(0x1e, 0x1e, 0x2e));
        assert_eq!(theme.colors.accent, RgbaColor::rgb(0x89, 0xb4, 0xfa));
    }
}
