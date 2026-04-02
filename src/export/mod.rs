use std::fmt::Write as FmtWrite;
use std::io::Write;
use std::path::Path;

use crate::error::{Result, UnderstandError};
use crate::graph::CodeGraph;
use crate::types::*;

/// Export format for the knowledge graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Json,
    Dot,
    Mermaid,
    Csv,
}

impl ExportFormat {
    /// Parse from string.
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "json" => Some(ExportFormat::Json),
            "dot" | "graphviz" => Some(ExportFormat::Dot),
            "mermaid" | "mmd" => Some(ExportFormat::Mermaid),
            "csv" => Some(ExportFormat::Csv),
            _ => None,
        }
    }

    /// Get the file extension.
    pub fn extension(&self) -> &str {
        match self {
            ExportFormat::Json => "json",
            ExportFormat::Dot => "dot",
            ExportFormat::Mermaid => "mmd",
            ExportFormat::Csv => "csv",
        }
    }
}

/// Export the knowledge graph to a string in the specified format.
pub fn export_to_string(graph: &CodeGraph, format: ExportFormat) -> Result<String> {
    match format {
        ExportFormat::Json => export_json(graph),
        ExportFormat::Dot => export_dot(graph),
        ExportFormat::Mermaid => export_mermaid(graph),
        ExportFormat::Csv => export_csv(graph),
    }
}

/// Export the knowledge graph to a file.
pub fn export_to_file(graph: &CodeGraph, format: ExportFormat, path: &Path) -> Result<()> {
    let content = export_to_string(graph, format)?;
    let mut file = std::fs::File::create(path).map_err(|e| UnderstandError::Export(e.to_string()))?;
    file.write_all(content.as_bytes())
        .map_err(|e| UnderstandError::Export(e.to_string()))?;
    Ok(())
}

/// Export as JSON (the full knowledge graph).
fn export_json(graph: &CodeGraph) -> Result<String> {
    let kg = graph.to_knowledge_graph();
    serde_json::to_string_pretty(&kg).map_err(|e| UnderstandError::Export(e.to_string()))
}

/// Export as DOT (Graphviz) format.
fn export_dot(graph: &CodeGraph) -> Result<String> {
    let mut dot = String::new();
    writeln!(dot, "digraph knowledge_graph {{").map_err(|e| UnderstandError::Export(e.to_string()))?;
    writeln!(dot, "  rankdir=LR;").map_err(|e| UnderstandError::Export(e.to_string()))?;
    writeln!(dot, "  node [shape=box, style=filled];").map_err(|e| UnderstandError::Export(e.to_string()))?;
    writeln!(dot).map_err(|e| UnderstandError::Export(e.to_string()))?;

    // Add nodes with styling based on kind
    for node in graph.nodes() {
        let color = node_color(node.kind);
        let shape = node_shape(node.kind);
        let label = escape_dot_label(&format!("{}\n[{}]", node.name, node.kind));
        let safe_id = escape_dot_id(&node.id);
        writeln!(
            dot,
            "  \"{}\" [label=\"{}\", fillcolor=\"{}\", shape={}];",
            safe_id, label, color, shape
        )
        .map_err(|e| UnderstandError::Export(e.to_string()))?;
    }

    writeln!(dot).map_err(|e| UnderstandError::Export(e.to_string()))?;

    // Add edges
    for edge in graph.edges() {
        let style = edge_style(edge.kind);
        let safe_source = escape_dot_id(&edge.source);
        let safe_target = escape_dot_id(&edge.target);
        writeln!(
            dot,
            "  \"{}\" -> \"{}\" [label=\"{}\", {}];",
            safe_source, safe_target, edge.kind, style
        )
        .map_err(|e| UnderstandError::Export(e.to_string()))?;
    }

    writeln!(dot, "}}").map_err(|e| UnderstandError::Export(e.to_string()))?;
    Ok(dot)
}

/// Export as Mermaid diagram.
fn export_mermaid(graph: &CodeGraph) -> Result<String> {
    let mut mmd = String::new();
    writeln!(mmd, "graph LR").map_err(|e| UnderstandError::Export(e.to_string()))?;
    writeln!(mmd).map_err(|e| UnderstandError::Export(e.to_string()))?;

    // Map node IDs to safe mermaid IDs
    let mut id_map = std::collections::HashMap::new();
    for (i, node) in graph.nodes().enumerate() {
        let safe_id = format!("n{}", i);
        id_map.insert(node.id.clone(), safe_id.clone());

        let (open, close) = mermaid_brackets(node.kind);
        let label = escape_mermaid_label(&format!("{}<br/>{}", node.name, node.kind));
        writeln!(mmd, "  {}{}\"{}\"{}",safe_id, open, label, close)
            .map_err(|e| UnderstandError::Export(e.to_string()))?;
    }

    writeln!(mmd).map_err(|e| UnderstandError::Export(e.to_string()))?;

    // Add edges
    for edge in graph.edges() {
        if let (Some(src), Some(tgt)) = (id_map.get(&edge.source), id_map.get(&edge.target)) {
            let arrow = mermaid_arrow(edge.kind);
            writeln!(mmd, "  {} {}|{}| {}", src, arrow, edge.kind, tgt)
                .map_err(|e| UnderstandError::Export(e.to_string()))?;
        }
    }

    Ok(mmd)
}

/// Export as CSV.
fn export_csv(graph: &CodeGraph) -> Result<String> {
    let mut csv = String::new();

    // Nodes
    writeln!(csv, "# Nodes").map_err(|e| UnderstandError::Export(e.to_string()))?;
    writeln!(csv, "id,name,kind,file_path,start_line,end_line,layer,language,visibility")
        .map_err(|e| UnderstandError::Export(e.to_string()))?;

    for node in graph.nodes() {
        let file_path_normalized = node.file_path.to_string_lossy().replace('\\', "/");
        writeln!(
            csv,
            "{},{},{},{},{},{},{},{},{}",
            escape_csv(&node.id),
            escape_csv(&node.name),
            node.kind,
            escape_csv(&file_path_normalized),
            node.line_range.start,
            node.line_range.end,
            node.layer,
            node.language,
            node.visibility.as_deref().unwrap_or(""),
        )
        .map_err(|e| UnderstandError::Export(e.to_string()))?;
    }

    writeln!(csv).map_err(|e| UnderstandError::Export(e.to_string()))?;

    // Edges
    writeln!(csv, "# Edges").map_err(|e| UnderstandError::Export(e.to_string()))?;
    writeln!(csv, "source,target,kind").map_err(|e| UnderstandError::Export(e.to_string()))?;

    for edge in graph.edges() {
        writeln!(
            csv,
            "{},{},{}",
            escape_csv(&edge.source),
            escape_csv(&edge.target),
            edge.kind,
        )
        .map_err(|e| UnderstandError::Export(e.to_string()))?;
    }

    Ok(csv)
}

fn node_color(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::File => "#E8F5E9",
        NodeKind::Function | NodeKind::Method => "#E3F2FD",
        NodeKind::Class | NodeKind::Struct => "#FFF3E0",
        NodeKind::Enum => "#F3E5F5",
        NodeKind::Interface | NodeKind::Trait => "#E0F7FA",
        NodeKind::Import => "#EFEBE9",
        NodeKind::Export => "#FFF9C4",
        NodeKind::Constant | NodeKind::Variable => "#F1F8E9",
        NodeKind::TypeAlias => "#FCE4EC",
        NodeKind::Module => "#E8EAF6",
    }
}

fn node_shape(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::File => "folder",
        NodeKind::Function | NodeKind::Method => "box",
        NodeKind::Class | NodeKind::Struct => "record",
        NodeKind::Enum => "diamond",
        NodeKind::Interface | NodeKind::Trait => "ellipse",
        NodeKind::Import | NodeKind::Export => "parallelogram",
        NodeKind::Constant | NodeKind::Variable => "plaintext",
        NodeKind::TypeAlias => "hexagon",
        NodeKind::Module => "tab",
    }
}

fn edge_style(kind: EdgeKind) -> &'static str {
    match kind {
        EdgeKind::Imports => "style=dashed, color=gray",
        EdgeKind::Calls => "color=blue",
        EdgeKind::Extends => "color=red, style=bold",
        EdgeKind::Implements => "color=green, style=bold",
        EdgeKind::Contains => "color=black, style=dotted",
        EdgeKind::References => "color=purple, style=dashed",
        EdgeKind::Exports => "color=orange",
        EdgeKind::TypeDependency => "color=brown, style=dashed",
    }
}

fn mermaid_brackets(kind: NodeKind) -> (&'static str, &'static str) {
    match kind {
        NodeKind::File => ("[", "]"),
        NodeKind::Function | NodeKind::Method => ("(", ")"),
        NodeKind::Class | NodeKind::Struct => ("[[", "]]"),
        NodeKind::Enum => ("{", "}"),
        NodeKind::Interface | NodeKind::Trait => ("([", "])"),
        NodeKind::Import | NodeKind::Export => ("[/", "/]"),
        _ => ("[", "]"),
    }
}

fn mermaid_arrow(kind: EdgeKind) -> &'static str {
    match kind {
        EdgeKind::Imports => "-.->" ,
        EdgeKind::Calls => "-->",
        EdgeKind::Extends => "==>" ,
        EdgeKind::Implements => "-.->",
        EdgeKind::Contains => "---",
        EdgeKind::References => "-.->",
        EdgeKind::Exports => "-->",
        EdgeKind::TypeDependency => "-.->",
    }
}

fn escape_dot_label(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

fn escape_dot_id(s: &str) -> String {
    s.replace('\\', "/")
        .replace('"', "_")
}

fn escape_mermaid_label(s: &str) -> String {
    s.replace('"', "'")
        .replace('(', "[")
        .replace(')', "]")
}

fn escape_csv(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::CodeGraph;
    use crate::parser::MultiParser;

    fn build_test_graph() -> CodeGraph {
        let parser = MultiParser::new().unwrap();
        let source = r#"
use std::io;

pub struct Config {
    pub name: String,
}

impl Config {
    pub fn new(name: String) -> Self {
        Self { name }
    }
}

pub fn run() {}
"#;
        let result = parser.parse_file(Path::new("src/lib.rs"), source).unwrap();
        CodeGraph::from_parse_results(Path::new("."), vec![result])
    }

    #[test]
    fn test_export_json() {
        let graph = build_test_graph();
        let json = export_to_string(&graph, ExportFormat::Json).unwrap();
        assert!(json.contains("metadata"));
        assert!(json.contains("nodes"));
        assert!(json.contains("edges"));
        // Verify it's valid JSON
        let _: serde_json::Value = serde_json::from_str(&json).unwrap();
    }

    #[test]
    fn test_export_dot() {
        let graph = build_test_graph();
        let dot = export_to_string(&graph, ExportFormat::Dot).unwrap();
        assert!(dot.starts_with("digraph"));
        assert!(dot.contains("->"));
        assert!(dot.contains("Config"));
    }

    #[test]
    fn test_export_mermaid() {
        let graph = build_test_graph();
        let mmd = export_to_string(&graph, ExportFormat::Mermaid).unwrap();
        assert!(mmd.starts_with("graph LR"));
        assert!(mmd.contains("Config"));
    }

    #[test]
    fn test_export_csv() {
        let graph = build_test_graph();
        let csv = export_to_string(&graph, ExportFormat::Csv).unwrap();
        assert!(csv.contains("# Nodes"));
        assert!(csv.contains("# Edges"));
        assert!(csv.contains("id,name,kind"));
        assert!(csv.contains("source,target,kind"));
    }

    #[test]
    fn test_export_to_file() {
        let graph = build_test_graph();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("graph.json");
        export_to_file(&graph, ExportFormat::Json, &path).unwrap();
        assert!(path.exists());
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("nodes"));
    }

    #[test]
    fn test_export_format_from_str() {
        assert_eq!(ExportFormat::from_str("json"), Some(ExportFormat::Json));
        assert_eq!(ExportFormat::from_str("dot"), Some(ExportFormat::Dot));
        assert_eq!(ExportFormat::from_str("graphviz"), Some(ExportFormat::Dot));
        assert_eq!(ExportFormat::from_str("mermaid"), Some(ExportFormat::Mermaid));
        assert_eq!(ExportFormat::from_str("mmd"), Some(ExportFormat::Mermaid));
        assert_eq!(ExportFormat::from_str("csv"), Some(ExportFormat::Csv));
        assert_eq!(ExportFormat::from_str("unknown"), None);
    }

    #[test]
    fn test_export_format_extension() {
        assert_eq!(ExportFormat::Json.extension(), "json");
        assert_eq!(ExportFormat::Dot.extension(), "dot");
        assert_eq!(ExportFormat::Mermaid.extension(), "mmd");
        assert_eq!(ExportFormat::Csv.extension(), "csv");
    }

    #[test]
    fn test_escape_dot_label() {
        assert_eq!(escape_dot_label("hello\nworld"), "hello\\nworld");
        assert_eq!(escape_dot_label("a\"b"), "a\\\"b");
    }

    #[test]
    fn test_escape_csv() {
        assert_eq!(escape_csv("hello"), "hello");
        assert_eq!(escape_csv("hello,world"), "\"hello,world\"");
        assert_eq!(escape_csv("a\"b"), "\"a\"\"b\"");
    }

    #[test]
    fn test_json_roundtrip() {
        let graph = build_test_graph();
        let json = export_to_string(&graph, ExportFormat::Json).unwrap();
        let kg: KnowledgeGraph = serde_json::from_str(&json).unwrap();
        assert!(kg.nodes.len() > 0);
        assert!(kg.edges.len() > 0);
        assert_eq!(kg.metadata.version, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn test_dot_special_characters() {
        let parser = MultiParser::new().unwrap();
        let source = "pub fn path_with_slash() {}";
        let result = parser.parse_file(Path::new("src/path/to/file.rs"), source).unwrap();
        let graph = CodeGraph::from_parse_results(Path::new("."), vec![result]);
        let dot = export_to_string(&graph, ExportFormat::Dot).unwrap();
        assert!(dot.contains("path_with_slash"));
    }

    #[test]
    fn test_empty_graph_export() {
        let graph = CodeGraph::new(std::path::PathBuf::from("."));
        let json = export_to_string(&graph, ExportFormat::Json).unwrap();
        let kg: KnowledgeGraph = serde_json::from_str(&json).unwrap();
        assert_eq!(kg.nodes.len(), 0);
        assert_eq!(kg.edges.len(), 0);
    }
}
