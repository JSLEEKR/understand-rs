use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;

use crate::graph::CodeGraph;
use crate::types::*;

/// Query types supported by the knowledge graph.
#[derive(Debug, Clone)]
pub enum Query {
    /// Find nodes by name (fuzzy matching)
    Search(String),
    /// Find all callers of a function/method
    Callers(String),
    /// Find all callees of a function/method
    Callees(String),
    /// Find all imports in/of a file or module
    Imports(String),
    /// Find all nodes of a specific kind
    ByKind(NodeKind),
    /// Find all nodes in a specific layer
    ByLayer(ArchLayer),
    /// Find all nodes in a specific language
    ByLanguage(Language),
    /// Find the dependency chain starting from a node
    DependencyChain(String),
    /// Find reverse dependencies (who depends on this?)
    ReverseDeps(String),
    /// Find shortest path between two nodes
    ShortestPath(String, String),
    /// Get graph statistics
    Stats,
}

/// A single query result item.
#[derive(Debug, Clone)]
pub struct QueryResult {
    pub node_id: String,
    pub name: String,
    pub kind: NodeKind,
    pub file_path: String,
    pub line_range: LineRange,
    pub layer: ArchLayer,
    pub language: Language,
    pub score: i64,
    pub relationship: Option<String>,
}

impl QueryResult {
    pub fn from_node(node: &CodeNode, score: i64) -> Self {
        Self {
            node_id: node.id.clone(),
            name: node.name.clone(),
            kind: node.kind,
            file_path: node.file_path.to_string_lossy().replace('\\', "/"),
            line_range: node.line_range.clone(),
            layer: node.layer,
            language: node.language,
            score,
            relationship: None,
        }
    }

    pub fn with_relationship(mut self, rel: String) -> Self {
        self.relationship = Some(rel);
        self
    }
}

/// Check if a node is a placeholder (unresolved cross-file reference).
fn is_placeholder(node: &CodeNode) -> bool {
    node.id.starts_with("*::")
}

/// Execute a query against the code graph.
pub fn execute(graph: &CodeGraph, query: &Query) -> Vec<QueryResult> {
    match query {
        Query::Search(pattern) => search_fuzzy(graph, pattern),
        Query::Callers(name) => find_callers(graph, name),
        Query::Callees(name) => find_callees(graph, name),
        Query::Imports(name) => find_imports(graph, name),
        Query::ByKind(kind) => by_kind(graph, *kind),
        Query::ByLayer(layer) => by_layer(graph, *layer),
        Query::ByLanguage(lang) => by_language(graph, *lang),
        Query::DependencyChain(name) => dependency_chain(graph, name),
        Query::ReverseDeps(name) => reverse_deps(graph, name),
        Query::ShortestPath(from, to) => shortest_path(graph, from, to),
        Query::Stats => Vec::new(), // Stats are handled separately
    }
}

/// Fuzzy search across all node names.
fn search_fuzzy(graph: &CodeGraph, pattern: &str) -> Vec<QueryResult> {
    let matcher = SkimMatcherV2::default();
    let mut results: Vec<QueryResult> = graph
        .nodes()
        .filter(|node| !is_placeholder(node))
        .filter_map(|node| {
            // Search in name and ID
            let name_score = matcher.fuzzy_match(&node.name, pattern).unwrap_or(0);
            let id_score = matcher.fuzzy_match(&node.id, pattern).unwrap_or(0);
            let score = name_score.max(id_score);
            if score > 0 {
                Some(QueryResult::from_node(node, score))
            } else {
                None
            }
        })
        .collect();

    results.sort_by(|a, b| b.score.cmp(&a.score));
    results
}

/// Find all callers of a named function/method.
fn find_callers(graph: &CodeGraph, name: &str) -> Vec<QueryResult> {
    let target_id = find_node_id_by_name(graph, name);
    match target_id {
        Some(id) => {
            graph
                .incoming(&id)
                .into_iter()
                .filter(|(_, edge)| edge.kind == EdgeKind::Calls)
                .map(|(node, edge)| {
                    QueryResult::from_node(node, 100)
                        .with_relationship(format!("calls {}", edge.target))
                })
                .collect()
        }
        None => Vec::new(),
    }
}

/// Find all callees of a named function/method.
fn find_callees(graph: &CodeGraph, name: &str) -> Vec<QueryResult> {
    let source_id = find_node_id_by_name(graph, name);
    match source_id {
        Some(id) => {
            graph
                .outgoing(&id)
                .into_iter()
                .filter(|(_, edge)| edge.kind == EdgeKind::Calls)
                .map(|(node, edge)| {
                    QueryResult::from_node(node, 100)
                        .with_relationship(format!("called by {}", edge.source))
                })
                .collect()
        }
        None => Vec::new(),
    }
}

/// Find all imports in a file or of a specific module.
fn find_imports(graph: &CodeGraph, name: &str) -> Vec<QueryResult> {
    let matcher = SkimMatcherV2::default();
    graph
        .nodes()
        .filter(|node| node.kind == NodeKind::Import && !is_placeholder(node))
        .filter_map(|node| {
            let score = matcher.fuzzy_match(&node.name, name).unwrap_or(0)
                .max(matcher.fuzzy_match(&node.id, name).unwrap_or(0));
            if score > 0 {
                Some(QueryResult::from_node(node, score))
            } else {
                None
            }
        })
        .collect()
}

/// Find all nodes of a specific kind.
fn by_kind(graph: &CodeGraph, kind: NodeKind) -> Vec<QueryResult> {
    graph
        .nodes_by_kind(kind)
        .into_iter()
        .filter(|node| !is_placeholder(node))
        .map(|node| QueryResult::from_node(node, 100))
        .collect()
}

/// Find all nodes in a specific layer.
fn by_layer(graph: &CodeGraph, layer: ArchLayer) -> Vec<QueryResult> {
    graph
        .nodes_by_layer(layer)
        .into_iter()
        .filter(|node| !is_placeholder(node))
        .map(|node| QueryResult::from_node(node, 100))
        .collect()
}

/// Find all nodes in a specific language.
fn by_language(graph: &CodeGraph, lang: Language) -> Vec<QueryResult> {
    graph
        .nodes()
        .filter(|node| node.language == lang && !is_placeholder(node))
        .map(|node| QueryResult::from_node(node, 100))
        .collect()
}

/// Find the dependency chain from a node.
fn dependency_chain(graph: &CodeGraph, name: &str) -> Vec<QueryResult> {
    let source_id = find_node_id_by_name(graph, name);
    match source_id {
        Some(id) => {
            graph
                .dependency_chain(&id)
                .into_iter()
                .map(|node| QueryResult::from_node(node, 100))
                .collect()
        }
        None => Vec::new(),
    }
}

/// Find reverse dependencies.
fn reverse_deps(graph: &CodeGraph, name: &str) -> Vec<QueryResult> {
    let target_id = find_node_id_by_name(graph, name);
    match target_id {
        Some(id) => {
            graph
                .reverse_dependencies(&id)
                .into_iter()
                .map(|node| QueryResult::from_node(node, 100))
                .collect()
        }
        None => Vec::new(),
    }
}

/// Find shortest path between two nodes.
fn shortest_path(graph: &CodeGraph, from: &str, to: &str) -> Vec<QueryResult> {
    let from_id = find_node_id_by_name(graph, from);
    let to_id = find_node_id_by_name(graph, to);

    match (from_id, to_id) {
        (Some(fid), Some(tid)) => {
            if let Some(path) = graph.shortest_path(&fid, &tid) {
                path.iter()
                    .filter_map(|id| {
                        graph.get_node(id).map(|node| QueryResult::from_node(node, 100))
                    })
                    .collect()
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    }
}

/// Find a node ID by fuzzy matching the name.
fn find_node_id_by_name(graph: &CodeGraph, name: &str) -> Option<String> {
    let matcher = SkimMatcherV2::default();
    let mut best_score = 0i64;
    let mut best_id = None;

    for node in graph.nodes() {
        // Exact match on name
        if node.name == name {
            return Some(node.id.clone());
        }
        // Exact match on ID
        if node.id == name {
            return Some(node.id.clone());
        }
        // Fuzzy match
        let score = matcher.fuzzy_match(&node.name, name).unwrap_or(0)
            .max(matcher.fuzzy_match(&node.id, name).unwrap_or(0));
        if score > best_score {
            best_score = score;
            best_id = Some(node.id.clone());
        }
    }

    if best_score > 0 {
        best_id
    } else {
        None
    }
}

/// Parse a query string into a Query enum.
pub fn parse_query(input: &str) -> Query {
    let input = input.trim();

    // Check for structured queries
    if let Some(rest) = input.strip_prefix("callers:") {
        return Query::Callers(rest.trim().to_string());
    }
    if let Some(rest) = input.strip_prefix("callees:") {
        return Query::Callees(rest.trim().to_string());
    }
    if let Some(rest) = input.strip_prefix("imports:") {
        return Query::Imports(rest.trim().to_string());
    }
    if let Some(rest) = input.strip_prefix("deps:") {
        return Query::DependencyChain(rest.trim().to_string());
    }
    if let Some(rest) = input.strip_prefix("rdeps:") {
        return Query::ReverseDeps(rest.trim().to_string());
    }
    if let Some(rest) = input.strip_prefix("path:") {
        let parts: Vec<&str> = rest.split("->").map(|s| s.trim()).collect();
        if parts.len() == 2 {
            return Query::ShortestPath(parts[0].to_string(), parts[1].to_string());
        }
    }
    if let Some(rest) = input.strip_prefix("kind:") {
        let kind = match rest.trim() {
            "file" => Some(NodeKind::File),
            "function" | "fn" => Some(NodeKind::Function),
            "method" => Some(NodeKind::Method),
            "class" => Some(NodeKind::Class),
            "struct" => Some(NodeKind::Struct),
            "enum" => Some(NodeKind::Enum),
            "interface" => Some(NodeKind::Interface),
            "trait" => Some(NodeKind::Trait),
            "import" => Some(NodeKind::Import),
            "export" => Some(NodeKind::Export),
            "const" | "constant" => Some(NodeKind::Constant),
            "var" | "variable" => Some(NodeKind::Variable),
            "type" | "type_alias" => Some(NodeKind::TypeAlias),
            "module" | "mod" => Some(NodeKind::Module),
            _ => None,
        };
        if let Some(k) = kind {
            return Query::ByKind(k);
        }
    }
    if let Some(rest) = input.strip_prefix("layer:") {
        let layer = match rest.trim() {
            "api" => Some(ArchLayer::Api),
            "service" => Some(ArchLayer::Service),
            "data" => Some(ArchLayer::Data),
            "ui" => Some(ArchLayer::Ui),
            "utility" | "util" => Some(ArchLayer::Utility),
            "config" => Some(ArchLayer::Config),
            "test" => Some(ArchLayer::Test),
            _ => None,
        };
        if let Some(l) = layer {
            return Query::ByLayer(l);
        }
    }
    if let Some(rest) = input.strip_prefix("lang:") {
        let lang = match rest.trim() {
            "rust" | "rs" => Some(Language::Rust),
            "go" => Some(Language::Go),
            "typescript" | "ts" => Some(Language::TypeScript),
            "javascript" | "js" => Some(Language::JavaScript),
            "python" | "py" => Some(Language::Python),
            _ => None,
        };
        if let Some(l) = lang {
            return Query::ByLanguage(l);
        }
    }
    if input == "stats" {
        return Query::Stats;
    }

    // Default: fuzzy search
    Query::Search(input.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::CodeGraph;
    use crate::parser::MultiParser;
    use std::path::Path;

    fn build_test_graph() -> CodeGraph {
        let parser = MultiParser::new().unwrap();

        let source = r#"
use std::io;

pub struct Config {
    pub name: String,
}

pub enum Status {
    Active,
    Inactive,
}

pub trait Configurable {
    fn configure(&self);
}

impl Config {
    pub fn new(name: String) -> Self {
        Self { name }
    }

    pub fn validate(&self) -> bool {
        true
    }
}

pub fn run(config: Config) -> Result<(), io::Error> {
    config.validate();
    Ok(())
}
"#;
        let result = parser.parse_file(Path::new("src/config.rs"), source).unwrap();
        CodeGraph::from_parse_results(Path::new("."), vec![result])
    }

    #[test]
    fn test_search_by_name() {
        let graph = build_test_graph();
        let results = execute(&graph, &Query::Search("Config".to_string()));
        assert!(results.len() > 0);
        assert!(results[0].name.contains("Config") || results[0].node_id.contains("Config"));
    }

    #[test]
    fn test_search_fuzzy() {
        let graph = build_test_graph();
        let results = execute(&graph, &Query::Search("cnfg".to_string()));
        assert!(results.len() > 0);
    }

    #[test]
    fn test_by_kind_struct() {
        let graph = build_test_graph();
        let results = execute(&graph, &Query::ByKind(NodeKind::Struct));
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "Config");
    }

    #[test]
    fn test_by_kind_function() {
        let graph = build_test_graph();
        let results = execute(&graph, &Query::ByKind(NodeKind::Function));
        assert!(results.len() >= 1);
    }

    #[test]
    fn test_by_kind_enum() {
        let graph = build_test_graph();
        let results = execute(&graph, &Query::ByKind(NodeKind::Enum));
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "Status");
    }

    #[test]
    fn test_by_kind_trait() {
        let graph = build_test_graph();
        let results = execute(&graph, &Query::ByKind(NodeKind::Trait));
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "Configurable");
    }

    #[test]
    fn test_imports() {
        let graph = build_test_graph();
        let results = execute(&graph, &Query::Imports("io".to_string()));
        assert!(results.len() > 0);
    }

    #[test]
    fn test_dependency_chain() {
        let graph = build_test_graph();
        let results = execute(&graph, &Query::DependencyChain("src/config.rs".to_string()));
        assert!(results.len() > 0);
    }

    #[test]
    fn test_parse_query_search() {
        match parse_query("Config") {
            Query::Search(s) => assert_eq!(s, "Config"),
            _ => panic!("Expected Search query"),
        }
    }

    #[test]
    fn test_parse_query_callers() {
        match parse_query("callers: foo") {
            Query::Callers(s) => assert_eq!(s, "foo"),
            _ => panic!("Expected Callers query"),
        }
    }

    #[test]
    fn test_parse_query_callees() {
        match parse_query("callees:bar") {
            Query::Callees(s) => assert_eq!(s, "bar"),
            _ => panic!("Expected Callees query"),
        }
    }

    #[test]
    fn test_parse_query_imports() {
        match parse_query("imports: std") {
            Query::Imports(s) => assert_eq!(s, "std"),
            _ => panic!("Expected Imports query"),
        }
    }

    #[test]
    fn test_parse_query_kind() {
        match parse_query("kind: struct") {
            Query::ByKind(NodeKind::Struct) => {}
            _ => panic!("Expected ByKind(Struct) query"),
        }
        match parse_query("kind:fn") {
            Query::ByKind(NodeKind::Function) => {}
            _ => panic!("Expected ByKind(Function) query"),
        }
    }

    #[test]
    fn test_parse_query_layer() {
        match parse_query("layer: api") {
            Query::ByLayer(ArchLayer::Api) => {}
            _ => panic!("Expected ByLayer(Api) query"),
        }
    }

    #[test]
    fn test_parse_query_lang() {
        match parse_query("lang: rust") {
            Query::ByLanguage(Language::Rust) => {}
            _ => panic!("Expected ByLanguage(Rust) query"),
        }
    }

    #[test]
    fn test_parse_query_deps() {
        match parse_query("deps: Config") {
            Query::DependencyChain(s) => assert_eq!(s, "Config"),
            _ => panic!("Expected DependencyChain query"),
        }
    }

    #[test]
    fn test_parse_query_rdeps() {
        match parse_query("rdeps:Config") {
            Query::ReverseDeps(s) => assert_eq!(s, "Config"),
            _ => panic!("Expected ReverseDeps query"),
        }
    }

    #[test]
    fn test_parse_query_path() {
        match parse_query("path: Config -> run") {
            Query::ShortestPath(a, b) => {
                assert_eq!(a, "Config");
                assert_eq!(b, "run");
            }
            _ => panic!("Expected ShortestPath query"),
        }
    }

    #[test]
    fn test_parse_query_stats() {
        match parse_query("stats") {
            Query::Stats => {}
            _ => panic!("Expected Stats query"),
        }
    }

    #[test]
    fn test_by_language() {
        let graph = build_test_graph();
        let results = execute(&graph, &Query::ByLanguage(Language::Rust));
        assert!(results.len() > 0);
        for r in &results {
            assert_eq!(r.language, Language::Rust);
        }
    }

    #[test]
    fn test_empty_search() {
        let graph = build_test_graph();
        let results = execute(&graph, &Query::Search("zzzznonexistent".to_string()));
        assert_eq!(results.len(), 0);
    }

    #[test]
    fn test_by_layer() {
        let graph = build_test_graph();
        // File is src/config.rs, so nodes should be in Config layer
        let config_results = execute(&graph, &Query::ByLayer(ArchLayer::Config));
        let utility_results = execute(&graph, &Query::ByLayer(ArchLayer::Utility));
        // Should have some config-layer or utility-layer nodes
        assert!(config_results.len() + utility_results.len() > 0);
    }
}
