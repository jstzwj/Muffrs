//! Native and Pandoc-backed export — mirrors `G:\github\Muffin\src\export\`.

use pulldown_cmark::{Options, Parser, html};
use serde::{Deserialize, Serialize};

use crate::theme::ThemeDefinition;

/// Export formats matching Muffin's `ExportFormat` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExportFormat {
    Pdf,
    Html,
    HtmlPlain,
    Png,
    Docx,
    Odt,
    Rtf,
    Epub,
    Latex,
    MediaWiki,
    Rst,
    Textile,
    Opml,
}

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Html | Self::HtmlPlain => "html",
            Self::Png => "png",
            Self::Docx => "docx",
            Self::Odt => "odt",
            Self::Rtf => "rtf",
            Self::Epub => "epub",
            Self::Latex => "tex",
            Self::MediaWiki => "wiki",
            Self::Rst => "rst",
            Self::Textile => "textile",
            Self::Opml => "opml",
        }
    }

    pub fn requires_pandoc(self) -> bool {
        !matches!(self, Self::Pdf | Self::Html | Self::HtmlPlain | Self::Png)
    }
}

/// Renders Markdown to a plain HTML fragment.
pub fn render_html_fragment(markdown: &str) -> String {
    let opts = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_MATH;
    let parser = Parser::new_ext(markdown, opts);
    let mut out = String::new();
    html::push_html(&mut out, parser);
    out
}

/// Renders a standalone themed HTML document matching the active Muffrs theme.
pub fn export_themed_html(title: &str, markdown: &str, theme: &ThemeDefinition) -> String {
    let body = render_html_fragment(markdown);
    let c = &theme.colors;
    let escaped_title = title
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{escaped_title}</title>
<style>
  body {{
    margin: 0;
    padding: 32px;
    background: {bg};
    color: {text};
    font-family: {font};
    font-size: {size}px;
    line-height: {lh};
  }}
  main {{
    max-width: {max_w}px;
    margin: 0 auto;
  }}
  a {{ color: {link}; }}
  code {{
    background: {code_bg};
    border: 1px solid {code_bd};
    border-radius: 3px;
    padding: 0.1em 0.35em;
    font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
  }}
  pre {{
    background: {pre_bg};
    border: 1px solid {code_bd};
    border-radius: 6px;
    padding: 12px 16px;
    overflow-x: auto;
  }}
  pre code {{ border: none; background: transparent; padding: 0; }}
  blockquote {{
    margin-left: 0;
    padding: 4px 16px;
    border-left: 4px solid {quote_bd};
    color: {muted};
  }}
  table {{ border-collapse: collapse; width: 100%; margin: 1em 0; }}
  th, td {{ border: 1px solid {table_bd}; padding: 6px 12px; }}
  th {{ background: {th_bg}; }}
</style>
</head>
<body>
<main>
{body}
</main>
</body>
</html>
"#,
        bg = c.background.to_css_hex(),
        text = c.text.to_css_hex(),
        font = if c.serif_body {
            "Georgia, 'Times New Roman', serif"
        } else {
            "-apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif"
        },
        size = theme.typography.body_size_px,
        lh = theme.typography.line_height,
        max_w = theme.typography.max_content_width,
        link = c.link.to_css_hex(),
        code_bg = c.code_background.to_css_hex(),
        code_bd = c.code_border.to_css_hex(),
        pre_bg = c.code_block_background.to_css_hex(),
        quote_bd = c.quote_border.to_css_hex(),
        muted = c.muted.to_css_hex(),
        table_bd = c.table_border.to_css_hex(),
        th_bg = c.table_header_background.to_css_hex(),
    )
}
