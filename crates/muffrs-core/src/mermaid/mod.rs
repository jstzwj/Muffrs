//! Native Mermaid diagram engine foundation — mirrors `G:\github\Muffin\src\mermaid\`.
//!
//! Tracks all 38 Mermaid 11.16 diagram IDs supported by Muffin.

use serde::{Deserialize, Serialize};

/// All 38 Mermaid 11.16 diagram identifiers targeted for 1:1 parity with Muffin.
pub const SUPPORTED_DIAGRAM_IDS: &[&str] = &[
    "flowchart",
    "flowchart-v2",
    "flowchart-elk",
    "graph",
    "swimlane",
    "sequenceDiagram",
    "classDiagram",
    "classDiagram-v2",
    "stateDiagram",
    "stateDiagram-v2",
    "erDiagram",
    "requirementDiagram",
    "pie",
    "quadrantChart",
    "journey",
    "radar-beta",
    "xychart-beta",
    "timeline",
    "packet-beta",
    "kanban",
    "mindmap",
    "block-beta",
    "gitGraph",
    "C4Context",
    "C4Container",
    "C4Component",
    "C4Dynamic",
    "C4Deployment",
    "treeView-beta",
    "eventmodeling",
    "ishikawa-beta",
    "venn-beta",
    "sankey-beta",
    "treemap-beta",
    "cynefin",
    "wardley-beta",
    "architecture-beta",
    "gantt",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MermaidDiagnosticKind {
    UnrecognizedHeader { token: String },
    EmptyDiagram,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MermaidDiagnostic {
    pub line: usize,
    pub column: usize,
    pub message: String,
    pub kind: MermaidDiagnosticKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MermaidSummary {
    pub diagram_type: Option<String>,
    pub line_count: usize,
    pub diagnostic: Option<MermaidDiagnostic>,
}

/// Detects the Mermaid diagram header and performs initial line/column validation.
pub fn inspect_mermaid(source: &str) -> MermaidSummary {
    let line_count = source.lines().count();
    for (idx, raw_line) in source.lines().enumerate() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with("%%") {
            continue;
        }
        let token = trimmed.split_whitespace().next().unwrap_or("");
        if let Some(matched) = SUPPORTED_DIAGRAM_IDS
            .iter()
            .find(|id| id.eq_ignore_ascii_case(token))
        {
            return MermaidSummary {
                diagram_type: Some((*matched).to_string()),
                line_count,
                diagnostic: None,
            };
        }
        return MermaidSummary {
            diagram_type: None,
            line_count,
            diagnostic: Some(MermaidDiagnostic {
                line: idx + 1,
                column: 1,
                message: format!("Unrecognized Mermaid diagram header: '{token}'"),
                kind: MermaidDiagnosticKind::UnrecognizedHeader {
                    token: token.to_string(),
                },
            }),
        };
    }

    MermaidSummary {
        diagram_type: None,
        line_count,
        diagnostic: Some(MermaidDiagnostic {
            line: 1,
            column: 1,
            message: "Empty Mermaid diagram".to_string(),
            kind: MermaidDiagnosticKind::EmptyDiagram,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_flowchart_header_past_comments() {
        let summary = inspect_mermaid("%% comment\nflowchart TD\n  A --> B\n");
        assert_eq!(summary.diagram_type.as_deref(), Some("flowchart"));
        assert!(summary.diagnostic.is_none());
    }

    #[test]
    fn reports_kinds_for_invalid_and_empty_diagrams() {
        let invalid = inspect_mermaid("not-a-diagram\n");
        assert!(matches!(
            invalid.diagnostic.unwrap().kind,
            MermaidDiagnosticKind::UnrecognizedHeader { .. }
        ));
        let empty = inspect_mermaid("%% only a comment\n");
        assert!(matches!(
            empty.diagnostic.unwrap().kind,
            MermaidDiagnosticKind::EmptyDiagram
        ));
    }
}
