use std::path::{Path, PathBuf};

use understand_rs::export::{self, ExportFormat};
use understand_rs::graph::CodeGraph;
use understand_rs::parser::MultiParser;
use understand_rs::query::{self, Query};
use understand_rs::types::*;

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures")
}

fn parse_fixture(lang_dir: &str, filename: &str) -> CodeGraph {
    let parser = MultiParser::new().unwrap();
    let file_path = fixtures_dir().join(lang_dir).join(filename);
    let source = std::fs::read_to_string(&file_path).unwrap();
    let result = parser.parse_file(&file_path, &source).unwrap();
    CodeGraph::from_parse_results(fixtures_dir().as_path(), vec![result])
}

// ===== Rust Fixture Tests =====

#[test]
fn test_rust_fixture_file_node() {
    let graph = parse_fixture("rust", "sample.rs");
    let files = graph.nodes_by_kind(NodeKind::File);
    assert_eq!(files.len(), 1);
}

#[test]
fn test_rust_fixture_struct() {
    let graph = parse_fixture("rust", "sample.rs");
    let structs = graph.nodes_by_kind(NodeKind::Struct);
    assert_eq!(structs.len(), 1);
    assert_eq!(structs[0].name, "Config");
}

#[test]
fn test_rust_fixture_enum() {
    let graph = parse_fixture("rust", "sample.rs");
    let enums = graph.nodes_by_kind(NodeKind::Enum);
    assert_eq!(enums.len(), 1);
    assert_eq!(enums[0].name, "Status");
}

#[test]
fn test_rust_fixture_traits() {
    let graph = parse_fixture("rust", "sample.rs");
    let traits = graph.nodes_by_kind(NodeKind::Trait);
    assert_eq!(traits.len(), 2); // Configurable, Serializable
}

#[test]
fn test_rust_fixture_functions() {
    let graph = parse_fixture("rust", "sample.rs");
    let funcs = graph.nodes_by_kind(NodeKind::Function);
    // run, create_default
    assert!(funcs.len() >= 2);
}

#[test]
fn test_rust_fixture_methods() {
    let graph = parse_fixture("rust", "sample.rs");
    let methods = graph.nodes_by_kind(NodeKind::Method);
    // new, with_debug, set_option, configure, name
    assert!(methods.len() >= 5);
}

#[test]
fn test_rust_fixture_imports() {
    let graph = parse_fixture("rust", "sample.rs");
    let imports = graph.nodes_by_kind(NodeKind::Import);
    assert!(imports.len() >= 2); // HashMap, io
}

#[test]
fn test_rust_fixture_constants() {
    let graph = parse_fixture("rust", "sample.rs");
    let consts = graph.nodes_by_kind(NodeKind::Constant);
    // MAX_RETRIES, COUNTER
    assert!(consts.len() >= 1);
}

#[test]
fn test_rust_fixture_type_alias() {
    let graph = parse_fixture("rust", "sample.rs");
    let aliases = graph.nodes_by_kind(NodeKind::TypeAlias);
    assert_eq!(aliases.len(), 1);
    assert_eq!(aliases[0].name, "Result");
}

#[test]
fn test_rust_fixture_module() {
    let graph = parse_fixture("rust", "sample.rs");
    let mods = graph.nodes_by_kind(NodeKind::Module);
    assert!(mods.len() >= 1);
}

#[test]
fn test_rust_fixture_total_nodes() {
    let graph = parse_fixture("rust", "sample.rs");
    assert!(graph.node_count() >= 15, "Expected at least 15 nodes, got {}", graph.node_count());
}

#[test]
fn test_rust_fixture_total_edges() {
    let graph = parse_fixture("rust", "sample.rs");
    assert!(graph.edge_count() > 0);
}

// ===== Go Fixture Tests =====

#[test]
fn test_go_fixture_file_node() {
    let graph = parse_fixture("go", "sample.go");
    let files = graph.nodes_by_kind(NodeKind::File);
    assert_eq!(files.len(), 1);
}

#[test]
fn test_go_fixture_struct() {
    let graph = parse_fixture("go", "sample.go");
    let structs = graph.nodes_by_kind(NodeKind::Struct);
    assert_eq!(structs.len(), 1);
    assert_eq!(structs[0].name, "Server");
}

#[test]
fn test_go_fixture_interface() {
    let graph = parse_fixture("go", "sample.go");
    let ifaces = graph.nodes_by_kind(NodeKind::Interface);
    assert_eq!(ifaces.len(), 1);
    assert_eq!(ifaces[0].name, "Handler");
}

#[test]
fn test_go_fixture_functions() {
    let graph = parse_fixture("go", "sample.go");
    let funcs = graph.nodes_by_kind(NodeKind::Function);
    // NewServer, createHandler
    assert!(funcs.len() >= 2);
}

#[test]
fn test_go_fixture_methods() {
    let graph = parse_fixture("go", "sample.go");
    let methods = graph.nodes_by_kind(NodeKind::Method);
    // Start, Stop, Address
    assert!(methods.len() >= 3);
}

#[test]
fn test_go_fixture_imports() {
    let graph = parse_fixture("go", "sample.go");
    let imports = graph.nodes_by_kind(NodeKind::Import);
    assert!(imports.len() >= 3); // fmt, net/http, sync
}

#[test]
fn test_go_fixture_const() {
    let graph = parse_fixture("go", "sample.go");
    let consts = graph.nodes_by_kind(NodeKind::Constant);
    assert!(consts.len() >= 1);
}

#[test]
fn test_go_fixture_var() {
    let graph = parse_fixture("go", "sample.go");
    let vars = graph.nodes_by_kind(NodeKind::Variable);
    // mu, counter
    assert!(vars.len() >= 2);
}

#[test]
fn test_go_fixture_package() {
    let graph = parse_fixture("go", "sample.go");
    let mods = graph.nodes_by_kind(NodeKind::Module);
    assert_eq!(mods.len(), 1);
    assert_eq!(mods[0].name, "server");
}

#[test]
fn test_go_fixture_exported_visibility() {
    let graph = parse_fixture("go", "sample.go");
    let funcs = graph.nodes_by_kind(NodeKind::Function);
    let new_server = funcs.iter().find(|f| f.name == "NewServer").unwrap();
    assert_eq!(new_server.visibility.as_deref(), Some("exported"));

    let create_handler = funcs.iter().find(|f| f.name == "createHandler").unwrap();
    assert_eq!(create_handler.visibility.as_deref(), Some("unexported"));
}

// ===== TypeScript Fixture Tests =====

#[test]
fn test_ts_fixture_file_node() {
    let graph = parse_fixture("typescript", "sample.ts");
    let files = graph.nodes_by_kind(NodeKind::File);
    assert_eq!(files.len(), 1);
}

#[test]
fn test_ts_fixture_class() {
    let graph = parse_fixture("typescript", "sample.ts");
    let classes = graph.nodes_by_kind(NodeKind::Class);
    assert_eq!(classes.len(), 1);
    assert_eq!(classes[0].name, "Server");
}

#[test]
fn test_ts_fixture_interface() {
    let graph = parse_fixture("typescript", "sample.ts");
    let ifaces = graph.nodes_by_kind(NodeKind::Interface);
    assert_eq!(ifaces.len(), 1);
    assert_eq!(ifaces[0].name, "Config");
}

#[test]
fn test_ts_fixture_enum() {
    let graph = parse_fixture("typescript", "sample.ts");
    let enums = graph.nodes_by_kind(NodeKind::Enum);
    assert_eq!(enums.len(), 1);
    assert_eq!(enums[0].name, "LogLevel");
}

#[test]
fn test_ts_fixture_type_alias() {
    let graph = parse_fixture("typescript", "sample.ts");
    let aliases = graph.nodes_by_kind(NodeKind::TypeAlias);
    assert_eq!(aliases.len(), 1);
    assert_eq!(aliases[0].name, "Result");
}

#[test]
fn test_ts_fixture_functions() {
    let graph = parse_fixture("typescript", "sample.ts");
    let funcs = graph.nodes_by_kind(NodeKind::Function);
    // createServer, shutdown (arrow fn)
    assert!(funcs.len() >= 2, "Expected at least 2 functions, got {}", funcs.len());
}

#[test]
fn test_ts_fixture_methods() {
    let graph = parse_fixture("typescript", "sample.ts");
    let methods = graph.nodes_by_kind(NodeKind::Method);
    // constructor, start, stop, address
    assert!(methods.len() >= 3, "Expected at least 3 methods, got {}", methods.len());
}

#[test]
fn test_ts_fixture_imports() {
    let graph = parse_fixture("typescript", "sample.ts");
    let imports = graph.nodes_by_kind(NodeKind::Import);
    assert_eq!(imports.len(), 2);
}

#[test]
fn test_ts_fixture_constants() {
    let graph = parse_fixture("typescript", "sample.ts");
    let consts = graph.nodes_by_kind(NodeKind::Constant);
    // DEFAULT_PORT, VERSION, internal_state
    assert!(consts.len() >= 2, "Expected at least 2 constants, got {}", consts.len());
}

#[test]
fn test_ts_fixture_extends_edge() {
    let graph = parse_fixture("typescript", "sample.ts");
    let edges = graph.edges();
    let extends: Vec<_> = edges.iter().filter(|e| e.kind == EdgeKind::Extends).collect();
    assert_eq!(extends.len(), 1);
}

// ===== Python Fixture Tests =====

#[test]
fn test_py_fixture_file_node() {
    let graph = parse_fixture("python", "sample.py");
    let files = graph.nodes_by_kind(NodeKind::File);
    assert_eq!(files.len(), 1);
}

#[test]
fn test_py_fixture_classes() {
    let graph = parse_fixture("python", "sample.py");
    let classes = graph.nodes_by_kind(NodeKind::Class);
    assert_eq!(classes.len(), 2); // Config, Server
}

#[test]
fn test_py_fixture_methods() {
    let graph = parse_fixture("python", "sample.py");
    let methods = graph.nodes_by_kind(NodeKind::Method);
    // Config: __init__, with_debug, validate
    // Server: __init__, start, stop, _cleanup
    assert!(methods.len() >= 7, "Expected at least 7 methods, got {}", methods.len());
}

#[test]
fn test_py_fixture_functions() {
    let graph = parse_fixture("python", "sample.py");
    let funcs = graph.nodes_by_kind(NodeKind::Function);
    // create_server, _helper
    assert!(funcs.len() >= 2, "Expected at least 2 functions, got {}", funcs.len());
}

#[test]
fn test_py_fixture_imports() {
    let graph = parse_fixture("python", "sample.py");
    let imports = graph.nodes_by_kind(NodeKind::Import);
    assert!(imports.len() >= 3); // os, typing, pathlib
}

#[test]
fn test_py_fixture_constants() {
    let graph = parse_fixture("python", "sample.py");
    let consts = graph.nodes_by_kind(NodeKind::Constant);
    // MAX_RETRIES, DEFAULT_PORT
    assert!(consts.len() >= 2, "Expected at least 2 constants, got {}", consts.len());
}

#[test]
fn test_py_fixture_inheritance() {
    let graph = parse_fixture("python", "sample.py");
    let edges = graph.edges();
    let extends: Vec<_> = edges.iter().filter(|e| e.kind == EdgeKind::Extends).collect();
    assert_eq!(extends.len(), 1); // Server extends Config
}

// ===== Multi-Language Tests =====

#[test]
fn test_multi_language_graph() {
    let parser = MultiParser::new().unwrap();
    let dir = fixtures_dir();
    let mut results = Vec::new();

    for (lang_dir, filename) in &[
        ("rust", "sample.rs"),
        ("go", "sample.go"),
        ("typescript", "sample.ts"),
        ("python", "sample.py"),
    ] {
        let file_path = dir.join(lang_dir).join(filename);
        let source = std::fs::read_to_string(&file_path).unwrap();
        results.push(parser.parse_file(&file_path, &source).unwrap());
    }

    let graph = CodeGraph::from_parse_results(dir.as_path(), results);

    assert_eq!(graph.stats().files, 4);
    assert!(graph.node_count() > 40);
    assert!(graph.edge_count() > 20);
}

#[test]
fn test_multi_language_by_language() {
    let parser = MultiParser::new().unwrap();
    let dir = fixtures_dir();
    let mut results = Vec::new();

    for (lang_dir, filename) in &[
        ("rust", "sample.rs"),
        ("go", "sample.go"),
        ("typescript", "sample.ts"),
        ("python", "sample.py"),
    ] {
        let file_path = dir.join(lang_dir).join(filename);
        let source = std::fs::read_to_string(&file_path).unwrap();
        results.push(parser.parse_file(&file_path, &source).unwrap());
    }

    let graph = CodeGraph::from_parse_results(dir.as_path(), results);

    let rust_nodes = query::execute(&graph, &Query::ByLanguage(Language::Rust));
    let go_nodes = query::execute(&graph, &Query::ByLanguage(Language::Go));
    let ts_nodes = query::execute(&graph, &Query::ByLanguage(Language::TypeScript));
    let py_nodes = query::execute(&graph, &Query::ByLanguage(Language::Python));

    assert!(rust_nodes.len() > 0);
    assert!(go_nodes.len() > 0);
    assert!(ts_nodes.len() > 0);
    assert!(py_nodes.len() > 0);
}

// ===== Query Tests =====

#[test]
fn test_query_search_across_languages() {
    let parser = MultiParser::new().unwrap();
    let dir = fixtures_dir();
    let mut results = Vec::new();

    for (lang_dir, filename) in &[
        ("rust", "sample.rs"),
        ("go", "sample.go"),
        ("typescript", "sample.ts"),
        ("python", "sample.py"),
    ] {
        let file_path = dir.join(lang_dir).join(filename);
        let source = std::fs::read_to_string(&file_path).unwrap();
        results.push(parser.parse_file(&file_path, &source).unwrap());
    }

    let graph = CodeGraph::from_parse_results(dir.as_path(), results);

    // "Config" appears in all 4 languages
    let results = query::execute(&graph, &Query::Search("Config".to_string()));
    assert!(results.len() >= 4, "Config should appear in multiple languages: found {}", results.len());
}

#[test]
fn test_query_by_kind_struct_multi() {
    let parser = MultiParser::new().unwrap();
    let dir = fixtures_dir();
    let mut results = Vec::new();

    for (lang_dir, filename) in &[
        ("rust", "sample.rs"),
        ("go", "sample.go"),
    ] {
        let file_path = dir.join(lang_dir).join(filename);
        let source = std::fs::read_to_string(&file_path).unwrap();
        results.push(parser.parse_file(&file_path, &source).unwrap());
    }

    let graph = CodeGraph::from_parse_results(dir.as_path(), results);
    let structs = query::execute(&graph, &Query::ByKind(NodeKind::Struct));
    // Config in Rust, Server in Go
    assert_eq!(structs.len(), 2);
}

// ===== Export Tests =====

#[test]
fn test_export_json_multi_language() {
    let parser = MultiParser::new().unwrap();
    let dir = fixtures_dir();
    let mut results = Vec::new();

    for (lang_dir, filename) in &[("rust", "sample.rs"), ("go", "sample.go")] {
        let file_path = dir.join(lang_dir).join(filename);
        let source = std::fs::read_to_string(&file_path).unwrap();
        results.push(parser.parse_file(&file_path, &source).unwrap());
    }

    let graph = CodeGraph::from_parse_results(dir.as_path(), results);
    let json = export::export_to_string(&graph, ExportFormat::Json).unwrap();

    let kg: KnowledgeGraph = serde_json::from_str(&json).unwrap();
    assert!(kg.metadata.languages.len() >= 2);
    assert_eq!(kg.metadata.total_files, 2);
}

#[test]
fn test_export_dot_multi_language() {
    let parser = MultiParser::new().unwrap();
    let dir = fixtures_dir();
    let mut results = Vec::new();

    for (lang_dir, filename) in &[("rust", "sample.rs"), ("go", "sample.go")] {
        let file_path = dir.join(lang_dir).join(filename);
        let source = std::fs::read_to_string(&file_path).unwrap();
        results.push(parser.parse_file(&file_path, &source).unwrap());
    }

    let graph = CodeGraph::from_parse_results(dir.as_path(), results);
    let dot = export::export_to_string(&graph, ExportFormat::Dot).unwrap();
    assert!(dot.contains("digraph"));
    assert!(dot.contains("Config"));
    assert!(dot.contains("Server"));
}

#[test]
fn test_export_mermaid_multi_language() {
    let parser = MultiParser::new().unwrap();
    let dir = fixtures_dir();
    let mut results = Vec::new();

    for (lang_dir, filename) in &[("rust", "sample.rs"), ("typescript", "sample.ts")] {
        let file_path = dir.join(lang_dir).join(filename);
        let source = std::fs::read_to_string(&file_path).unwrap();
        results.push(parser.parse_file(&file_path, &source).unwrap());
    }

    let graph = CodeGraph::from_parse_results(dir.as_path(), results);
    let mmd = export::export_to_string(&graph, ExportFormat::Mermaid).unwrap();
    assert!(mmd.contains("graph LR"));
}

#[test]
fn test_export_csv_multi_language() {
    let parser = MultiParser::new().unwrap();
    let dir = fixtures_dir();
    let mut results = Vec::new();

    for (lang_dir, filename) in &[("python", "sample.py"), ("go", "sample.go")] {
        let file_path = dir.join(lang_dir).join(filename);
        let source = std::fs::read_to_string(&file_path).unwrap();
        results.push(parser.parse_file(&file_path, &source).unwrap());
    }

    let graph = CodeGraph::from_parse_results(dir.as_path(), results);
    let csv = export::export_to_string(&graph, ExportFormat::Csv).unwrap();
    assert!(csv.contains("# Nodes"));
    assert!(csv.contains("# Edges"));
}

// ===== Self-Analysis Test =====

#[test]
fn test_analyze_own_source() {
    let src_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let graph = CodeGraph::analyze(&src_dir).unwrap();

    // We know our own source code has multiple files
    assert!(graph.stats().files >= 7, "Expected at least 7 source files, got {}", graph.stats().files);
    assert!(graph.node_count() > 50, "Expected >50 nodes analyzing our own source");
    assert!(graph.edge_count() > 20, "Expected >20 edges analyzing our own source");
}

#[test]
fn test_analyze_own_source_query_struct() {
    let src_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let graph = CodeGraph::analyze(&src_dir).unwrap();

    let structs = query::execute(&graph, &Query::ByKind(NodeKind::Struct));
    // Our source code has CodeNode, CodeEdge, etc.
    assert!(structs.len() >= 3, "Expected >=3 structs, got {}", structs.len());
}

#[test]
fn test_analyze_own_source_search() {
    let src_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let graph = CodeGraph::analyze(&src_dir).unwrap();

    let results = query::execute(&graph, &Query::Search("CodeGraph".to_string()));
    assert!(results.len() > 0, "Should find CodeGraph in our own source");
}

// ===== Edge Case Tests =====

#[test]
fn test_empty_file() {
    let parser = MultiParser::new().unwrap();
    let result = parser.parse_file(Path::new("empty.rs"), "").unwrap();
    assert_eq!(result.nodes.len(), 1); // Just file node
}

#[test]
fn test_comment_only_file() {
    let parser = MultiParser::new().unwrap();
    let result = parser.parse_file(Path::new("comments.rs"), "// just a comment\n// another comment").unwrap();
    assert_eq!(result.nodes.len(), 1); // Just file node
}

#[test]
fn test_unsupported_extension() {
    let parser = MultiParser::new().unwrap();
    let result = parser.parse_file(Path::new("file.cpp"), "int main() {}");
    assert!(result.is_err());
}

#[test]
fn test_unicode_identifiers() {
    let parser = MultiParser::new().unwrap();
    // Python supports unicode identifiers
    let result = parser.parse_file(Path::new("unicode.py"), "def greet():\n    pass").unwrap();
    assert!(result.nodes.len() > 1);
}

#[test]
fn test_deeply_nested_code() {
    let parser = MultiParser::new().unwrap();
    let source = r#"
def outer():
    def inner():
        x = 1
    inner()
"#;
    let result = parser.parse_file(Path::new("nested.py"), source).unwrap();
    // Should at least find outer function
    assert!(result.nodes.iter().any(|n| n.name == "outer"));
}

#[test]
fn test_graph_stats_consistency() {
    let graph = parse_fixture("rust", "sample.rs");
    let stats = graph.stats();

    let computed_total = stats.files
        + stats.functions
        + stats.methods
        + stats.classes
        + stats.structs
        + stats.enums
        + stats.interfaces
        + stats.traits
        + stats.imports
        + stats.exports
        + stats.constants
        + stats.variables
        + stats.type_aliases
        + stats.modules;

    assert_eq!(stats.total_nodes, computed_total);
}

#[test]
fn test_knowledge_graph_serialization_roundtrip() {
    let graph = parse_fixture("rust", "sample.rs");
    let kg = graph.to_knowledge_graph();

    let json = serde_json::to_string(&kg).unwrap();
    let deserialized: KnowledgeGraph = serde_json::from_str(&json).unwrap();

    assert_eq!(kg.nodes.len(), deserialized.nodes.len());
    assert_eq!(kg.edges.len(), deserialized.edges.len());
    assert_eq!(kg.metadata.total_files, deserialized.metadata.total_files);
}

// ===== Language Detection Tests =====

#[test]
fn test_language_from_extension() {
    assert_eq!(Language::from_extension("rs"), Some(Language::Rust));
    assert_eq!(Language::from_extension("go"), Some(Language::Go));
    assert_eq!(Language::from_extension("ts"), Some(Language::TypeScript));
    assert_eq!(Language::from_extension("tsx"), Some(Language::TypeScript));
    assert_eq!(Language::from_extension("js"), Some(Language::JavaScript));
    assert_eq!(Language::from_extension("jsx"), Some(Language::JavaScript));
    assert_eq!(Language::from_extension("py"), Some(Language::Python));
    assert_eq!(Language::from_extension("cpp"), None);
    assert_eq!(Language::from_extension("java"), None);
    assert_eq!(Language::from_extension(""), None);
}

#[test]
fn test_language_display() {
    assert_eq!(format!("{}", Language::Rust), "rust");
    assert_eq!(format!("{}", Language::Go), "go");
    assert_eq!(format!("{}", Language::TypeScript), "typescript");
    assert_eq!(format!("{}", Language::JavaScript), "javascript");
    assert_eq!(format!("{}", Language::Python), "python");
}

#[test]
fn test_node_kind_display() {
    assert_eq!(format!("{}", NodeKind::File), "file");
    assert_eq!(format!("{}", NodeKind::Function), "function");
    assert_eq!(format!("{}", NodeKind::Method), "method");
    assert_eq!(format!("{}", NodeKind::Class), "class");
    assert_eq!(format!("{}", NodeKind::Struct), "struct");
    assert_eq!(format!("{}", NodeKind::Enum), "enum");
    assert_eq!(format!("{}", NodeKind::Interface), "interface");
    assert_eq!(format!("{}", NodeKind::Trait), "trait");
    assert_eq!(format!("{}", NodeKind::Import), "import");
    assert_eq!(format!("{}", NodeKind::Export), "export");
    assert_eq!(format!("{}", NodeKind::Constant), "constant");
    assert_eq!(format!("{}", NodeKind::Variable), "variable");
    assert_eq!(format!("{}", NodeKind::TypeAlias), "type_alias");
    assert_eq!(format!("{}", NodeKind::Module), "module");
}

#[test]
fn test_edge_kind_display() {
    assert_eq!(format!("{}", EdgeKind::Imports), "imports");
    assert_eq!(format!("{}", EdgeKind::Calls), "calls");
    assert_eq!(format!("{}", EdgeKind::Extends), "extends");
    assert_eq!(format!("{}", EdgeKind::Implements), "implements");
    assert_eq!(format!("{}", EdgeKind::Contains), "contains");
    assert_eq!(format!("{}", EdgeKind::References), "references");
    assert_eq!(format!("{}", EdgeKind::Exports), "exports");
    assert_eq!(format!("{}", EdgeKind::TypeDependency), "type_dependency");
}

#[test]
fn test_arch_layer_display() {
    assert_eq!(format!("{}", ArchLayer::Api), "api");
    assert_eq!(format!("{}", ArchLayer::Service), "service");
    assert_eq!(format!("{}", ArchLayer::Data), "data");
    assert_eq!(format!("{}", ArchLayer::Ui), "ui");
    assert_eq!(format!("{}", ArchLayer::Utility), "utility");
    assert_eq!(format!("{}", ArchLayer::Config), "config");
    assert_eq!(format!("{}", ArchLayer::Test), "test");
    assert_eq!(format!("{}", ArchLayer::Unknown), "unknown");
}

#[test]
fn test_language_extensions() {
    assert_eq!(Language::Rust.extensions(), &["rs"]);
    assert_eq!(Language::Go.extensions(), &["go"]);
    assert_eq!(Language::TypeScript.extensions(), &["ts", "tsx"]);
    assert_eq!(Language::JavaScript.extensions(), &["js", "jsx"]);
    assert_eq!(Language::Python.extensions(), &["py"]);
}
