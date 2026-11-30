//! KaTeX-compatible LaTeX math engine foundation — mirrors `G:\github\Muffin\src\math\`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MathDiagnosticKind {
    UnexpectedClosingBrace,
    UnclosedBrace { remaining: usize },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MathDiagnostic {
    pub message: String,
    pub offset: usize,
    pub kind: MathDiagnosticKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MathParseResult {
    pub tex: String,
    pub display_mode: bool,
    pub diagnostic: Option<MathDiagnostic>,
}

/// Validates basic LaTeX brace balance (scaffold for the full native KaTeX-compatible layout engine).
pub fn inspect_tex(tex: &str, display_mode: bool) -> MathParseResult {
    let mut depth = 0i32;
    let mut prev_escape = false;
    let mut error = None;

    for (idx, ch) in tex.char_indices() {
        if prev_escape {
            prev_escape = false;
            continue;
        }
        match ch {
            '\\' => prev_escape = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth < 0 {
                    error = Some(MathDiagnostic {
                        message: "Unexpected closing brace '}'".to_string(),
                        offset: idx,
                        kind: MathDiagnosticKind::UnexpectedClosingBrace,
                    });
                    break;
                }
            }
            _ => {}
        }
    }

    if error.is_none() && depth > 0 {
        error = Some(MathDiagnostic {
            message: format!("Unclosed '{{' ({depth} remaining)"),
            offset: tex.len(),
            kind: MathDiagnosticKind::UnclosedBrace {
                remaining: depth as usize,
            },
        });
    }

    MathParseResult {
        tex: tex.to_string(),
        display_mode,
        diagnostic: error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_structural_errors_with_kinds() {
        let unclosed = inspect_tex(r"\frac{a}{b", true);
        assert!(matches!(
            unclosed.diagnostic.unwrap().kind,
            MathDiagnosticKind::UnclosedBrace { remaining: 1 }
        ));
        let extra = inspect_tex(r"a}", false);
        assert!(matches!(
            extra.diagnostic.unwrap().kind,
            MathDiagnosticKind::UnexpectedClosingBrace
        ));
        assert!(inspect_tex(r"\frac{a}{b}", true).diagnostic.is_none());
    }
}
