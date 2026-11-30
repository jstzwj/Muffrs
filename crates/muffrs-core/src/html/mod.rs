//! HTML block parsing & layout foundation — mirrors `G:\github\Muffin\src\html\`.

/// Extracts the leading HTML tag name from a raw HTML block, if present.
pub fn leading_tag_name(raw_html: &str) -> Option<&str> {
    let trimmed = raw_html.trim_start();
    let rest = trimmed.strip_prefix('<')?;
    let rest = rest.strip_prefix('/').unwrap_or(rest);
    let end = rest
        .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
        .unwrap_or(rest.len());
    let name = &rest[..end];
    if name.is_empty() { None } else { Some(name) }
}
