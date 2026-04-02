use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use petgraph::graph::{DiGraph, NodeIndex};
use petgraph::visit::EdgeRef;
use petgraph::Direction;

use crate::error::Result;
use crate::layer::detect_layer;
use crate::parser::{MultiParser, ParseResult};
use crate::types::*;

/// The main knowledge graph built from source code analysis.
pub struct CodeGraph {
    /// The petgraph directed graph
    graph: DiGraph<CodeNode, CodeEdge>,
    /// Map from node ID to graph index for fast lookup
    id_to_index: HashMap<String, NodeIndex>,
    /// Root directory being analyzed
    root_path: PathBuf,
    /// Languages detected
    languages: HashSet<Language>,
    /// Total files analyzed
    total_files: usize,
    /// Analysis duration
    analysis_duration_ms: u64,
}

impl CodeGraph {
    /// Create a new empty CodeGraph.
    pub fn new(root_path: PathBuf) -> Self {
        Self {
            graph: DiGraph::new(),
            id_to_index: HashMap::new(),
            root_path,
            languages: HashSet::new(),
            total_files: 0,
            analysis_duration_ms: 0,
        }
    }

    /// Build a knowledge graph by analyzing all supported files in a directory.
    pub fn analyze(root_path: &Path) -> Result<Self> {
        let start = Instant::now();
        let parser = MultiParser::new()?;
        let mut graph = Self::new(root_path.to_path_buf());

        let files = Self::discover_files(root_path)?;

        for file_path in &files {
            let source = match std::fs::read_to_string(file_path) {
                Ok(s) => s,
                Err(_) => continue, // Skip files that can't be read (binary, etc.)
            };

            match parser.parse_file(file_path, &source) {
                Ok(result) => {
                    graph.merge_parse_result(result, root_path);
                    graph.total_files += 1;
                }
                Err(_) => continue, // Skip files that fail to parse
            }
        }

        // Resolve cross-file references
        graph.resolve_references();

        graph.analysis_duration_ms = start.elapsed().as_millis() as u64;
        Ok(graph)
    }

    /// Build from a list of already-parsed results (useful for testing).
    pub fn from_parse_results(root_path: &Path, results: Vec<ParseResult>) -> Self {
        let mut graph = Self::new(root_path.to_path_buf());

        for result in results {
            graph.merge_parse_result(result, root_path);
            graph.total_files += 1;
        }

        graph.resolve_references();
        graph
    }

    /// Merge a parse result into the graph.
    fn merge_parse_result(&mut self, result: ParseResult, root_path: &Path) {
        self.languages.insert(result.language);

        for mut node in result.nodes {
            // Apply layer detection
            node.layer = detect_layer(&node.file_path, root_path, &node.name, node.kind);

            let id = node.id.clone();
            if !self.id_to_index.contains_key(&id) {
                let idx = self.graph.add_node(node);
                self.id_to_index.insert(id, idx);
            }
        }

        for edge in result.edges {
            // Ensure source node exists
            let src_idx = match self.id_to_index.get(&edge.source) {
                Some(&idx) => idx,
                None => continue,
            };

            // If target exists, add the edge directly
            if let Some(&tgt_idx) = self.id_to_index.get(&edge.target) {
                self.graph.add_edge(src_idx, tgt_idx, edge);
            } else if edge.target.starts_with("*::") {
                // Cross-file reference: create a placeholder node for the target
                let ref_name = edge.target.strip_prefix("*::").unwrap_or(&edge.target).to_string();
                let placeholder = CodeNode::new(
                    edge.target.clone(),
                    ref_name,
                    NodeKind::Function, // Default kind for unresolved refs
                    PathBuf::new(),
                    LineRange { start: 0, end: 0 },
                    result.language,
                );
                let tgt_idx = self.graph.add_node(placeholder);
                self.id_to_index.insert(edge.target.clone(), tgt_idx);
                self.graph.add_edge(src_idx, tgt_idx, edge);
            }
        }
    }

    /// Resolve cross-file references (calls to functions in other files).
    fn resolve_references(&mut self) {
        // Build a name-to-index map for all non-file nodes
        let mut name_to_indices: HashMap<String, Vec<NodeIndex>> = HashMap::new();
        for (_id, &idx) in &self.id_to_index {
            let node = &self.graph[idx];
            if node.kind != NodeKind::File && node.kind != NodeKind::Import {
                name_to_indices
                    .entry(node.name.clone())
                    .or_default()
                    .push(idx);
            }
        }

        // Best-effort resolution: for now we index by name for potential future use.
        // Cross-file call resolution requires more sophisticated analysis.
        let _ = name_to_indices;
    }

    /// Discover all supported source files in a directory.
    fn discover_files(root: &Path) -> Result<Vec<PathBuf>> {
        let mut files = Vec::new();

        for entry in walkdir::WalkDir::new(root)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| {
                let name = e.file_name().to_string_lossy();
                // The root directory itself should always pass
                if e.depth() == 0 {
                    return true;
                }
                // Skip hidden directories, node_modules, target, vendor, etc.
                !name.starts_with('.')
                    && name != "node_modules"
                    && name != "target"
                    && name != "vendor"
                    && name != "dist"
                    && name != "build"
                    && name != "__pycache__"
                    && name != ".git"
                    && name != "venv"
                    && name != "env"
            })
        {
            let entry = entry?;
            if entry.file_type().is_file() {
                if let Some(ext) = entry.path().extension().and_then(|e| e.to_str()) {
                    if MultiParser::is_supported(ext) {
                        files.push(entry.path().to_path_buf());
                    }
                }
            }
        }

        Ok(files)
    }

    /// Get a node by its ID.
    pub fn get_node(&self, id: &str) -> Option<&CodeNode> {
        self.id_to_index.get(id).map(|&idx| &self.graph[idx])
    }

    /// Get all nodes in the graph.
    pub fn nodes(&self) -> impl Iterator<Item = &CodeNode> {
        self.graph.node_weights()
    }

    /// Get all edges in the graph.
    pub fn edges(&self) -> Vec<&CodeEdge> {
        self.graph.edge_weights().collect()
    }

    /// Get the total number of nodes.
    pub fn node_count(&self) -> usize {
        self.graph.node_count()
    }

    /// Get the total number of edges.
    pub fn edge_count(&self) -> usize {
        self.graph.edge_count()
    }

    /// Get all nodes of a specific kind.
    pub fn nodes_by_kind(&self, kind: NodeKind) -> Vec<&CodeNode> {
        self.graph.node_weights().filter(|n| n.kind == kind).collect()
    }

    /// Get all nodes in a specific file.
    pub fn nodes_in_file(&self, file_path: &Path) -> Vec<&CodeNode> {
        let normalized = file_path.to_string_lossy().replace('\\', "/");
        self.graph
            .node_weights()
            .filter(|n| n.file_path.to_string_lossy().replace('\\', "/") == normalized
                || n.id.starts_with(&normalized))
            .collect()
    }

    /// Get all nodes in a specific layer.
    pub fn nodes_by_layer(&self, layer: ArchLayer) -> Vec<&CodeNode> {
        self.graph.node_weights().filter(|n| n.layer == layer).collect()
    }

    /// Get all incoming edges (callers, importers) for a node.
    pub fn incoming(&self, id: &str) -> Vec<(&CodeNode, &CodeEdge)> {
        let idx = match self.id_to_index.get(id) {
            Some(&idx) => idx,
            None => return Vec::new(),
        };

        self.graph
            .edges_directed(idx, Direction::Incoming)
            .map(|edge| {
                let source_idx = edge.source();
                (&self.graph[source_idx], edge.weight())
            })
            .collect()
    }

    /// Get all outgoing edges (callees, imports) for a node.
    pub fn outgoing(&self, id: &str) -> Vec<(&CodeNode, &CodeEdge)> {
        let idx = match self.id_to_index.get(id) {
            Some(&idx) => idx,
            None => return Vec::new(),
        };

        self.graph
            .edges_directed(idx, Direction::Outgoing)
            .map(|edge| {
                let target_idx = edge.target();
                (&self.graph[target_idx], edge.weight())
            })
            .collect()
    }

    /// Find the shortest path between two nodes.
    pub fn shortest_path(&self, from_id: &str, to_id: &str) -> Option<Vec<String>> {
        let from_idx = *self.id_to_index.get(from_id)?;
        let to_idx = *self.id_to_index.get(to_id)?;

        // BFS for shortest path
        let mut visited = HashSet::new();
        let mut queue = std::collections::VecDeque::new();
        let mut parent: HashMap<NodeIndex, NodeIndex> = HashMap::new();

        visited.insert(from_idx);
        queue.push_back(from_idx);

        while let Some(current) = queue.pop_front() {
            if current == to_idx {
                // Reconstruct path
                let mut path = vec![self.graph[to_idx].id.clone()];
                let mut node = to_idx;
                while let Some(&prev) = parent.get(&node) {
                    path.push(self.graph[prev].id.clone());
                    node = prev;
                }
                path.reverse();
                return Some(path);
            }

            for neighbor in self.graph.neighbors(current) {
                if visited.insert(neighbor) {
                    parent.insert(neighbor, current);
                    queue.push_back(neighbor);
                }
            }
        }

        None
    }

    /// Get dependency chain: all nodes reachable from a given node.
    pub fn dependency_chain(&self, id: &str) -> Vec<&CodeNode> {
        let idx = match self.id_to_index.get(id) {
            Some(&idx) => idx,
            None => return Vec::new(),
        };

        let mut visited = HashSet::new();
        let mut result = Vec::new();
        let mut stack = vec![idx];

        while let Some(current) = stack.pop() {
            if !visited.insert(current) {
                continue;
            }
            if current != idx {
                result.push(&self.graph[current]);
            }
            for neighbor in self.graph.neighbors_directed(current, Direction::Outgoing) {
                stack.push(neighbor);
            }
        }

        result
    }

    /// Get reverse dependency chain: all nodes that depend on a given node.
    pub fn reverse_dependencies(&self, id: &str) -> Vec<&CodeNode> {
        let idx = match self.id_to_index.get(id) {
            Some(&idx) => idx,
            None => return Vec::new(),
        };

        let mut visited = HashSet::new();
        let mut result = Vec::new();
        let mut stack = vec![idx];

        while let Some(current) = stack.pop() {
            if !visited.insert(current) {
                continue;
            }
            if current != idx {
                result.push(&self.graph[current]);
            }
            for neighbor in self.graph.neighbors_directed(current, Direction::Incoming) {
                stack.push(neighbor);
            }
        }

        result
    }

    /// Compute graph statistics.
    pub fn stats(&self) -> GraphStats {
        let mut stats = GraphStats {
            total_nodes: self.graph.node_count(),
            total_edges: self.graph.edge_count(),
            ..Default::default()
        };

        for node in self.graph.node_weights() {
            match node.kind {
                NodeKind::File => stats.files += 1,
                NodeKind::Function => stats.functions += 1,
                NodeKind::Method => stats.methods += 1,
                NodeKind::Class => stats.classes += 1,
                NodeKind::Struct => stats.structs += 1,
                NodeKind::Enum => stats.enums += 1,
                NodeKind::Interface => stats.interfaces += 1,
                NodeKind::Trait => stats.traits += 1,
                NodeKind::Import => stats.imports += 1,
                NodeKind::Export => stats.exports += 1,
                NodeKind::Constant => stats.constants += 1,
                NodeKind::Variable => stats.variables += 1,
                NodeKind::TypeAlias => stats.type_aliases += 1,
                NodeKind::Module => stats.modules += 1,
            }

            *stats.layers.entry(node.layer).or_insert(0) += 1;
            *stats.languages.entry(node.language).or_insert(0) += 1;
        }

        stats
    }

    /// Export the graph to a serializable KnowledgeGraph.
    pub fn to_knowledge_graph(&self) -> KnowledgeGraph {
        let nodes: Vec<CodeNode> = self.graph.node_weights().cloned().collect();
        let edges: Vec<CodeEdge> = self.graph.edge_weights().cloned().collect();

        let languages: Vec<Language> = self.languages.iter().copied().collect();

        KnowledgeGraph {
            metadata: AnalysisMetadata {
                root_path: self.root_path.clone(),
                languages,
                total_files: self.total_files,
                total_nodes: nodes.len(),
                total_edges: edges.len(),
                analysis_duration_ms: self.analysis_duration_ms,
                version: env!("CARGO_PKG_VERSION").to_string(),
            },
            nodes,
            edges,
        }
    }

    /// Get the root path.
    pub fn root_path(&self) -> &Path {
        &self.root_path
    }

    /// Get all node IDs.
    pub fn node_ids(&self) -> Vec<&str> {
        self.id_to_index.keys().map(|s| s.as_str()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::MultiParser;

    fn build_test_graph() -> CodeGraph {
        let parser = MultiParser::new().unwrap();

        let rust_source = r#"
use std::io;

pub struct Config {
    pub name: String,
}

impl Config {
    pub fn new(name: String) -> Self {
        Self { name }
    }
}

pub fn run(config: Config) -> Result<(), io::Error> {
    Ok(())
}
"#;

        let result = parser
            .parse_file(Path::new("src/lib.rs"), rust_source)
            .unwrap();

        CodeGraph::from_parse_results(Path::new("."), vec![result])
    }

    #[test]
    fn test_build_graph() {
        let graph = build_test_graph();
        assert!(graph.node_count() > 0);
        assert!(graph.edge_count() > 0);
    }

    #[test]
    fn test_nodes_by_kind() {
        let graph = build_test_graph();
        let structs = graph.nodes_by_kind(NodeKind::Struct);
        assert_eq!(structs.len(), 1);
        assert_eq!(structs[0].name, "Config");
    }

    #[test]
    fn test_nodes_in_file() {
        let graph = build_test_graph();
        let file_nodes = graph.nodes_in_file(Path::new("src/lib.rs"));
        assert!(file_nodes.len() > 0);
    }

    #[test]
    fn test_outgoing_edges() {
        let graph = build_test_graph();
        let file_id = "src/lib.rs";
        let outgoing = graph.outgoing(file_id);
        assert!(outgoing.len() > 0);
    }

    #[test]
    fn test_stats() {
        let graph = build_test_graph();
        let stats = graph.stats();
        assert_eq!(stats.files, 1);
        assert!(stats.structs >= 1);
        assert!(stats.total_nodes > 0);
        assert!(stats.total_edges > 0);
    }

    #[test]
    fn test_to_knowledge_graph() {
        let graph = build_test_graph();
        let kg = graph.to_knowledge_graph();
        assert!(kg.nodes.len() > 0);
        assert!(kg.edges.len() > 0);
        assert_eq!(kg.metadata.version, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn test_get_node() {
        let graph = build_test_graph();
        let node = graph.get_node("src/lib.rs");
        assert!(node.is_some());
        assert_eq!(node.unwrap().kind, NodeKind::File);
    }

    #[test]
    fn test_multi_file_graph() {
        let parser = MultiParser::new().unwrap();

        let file1 = r#"
pub fn helper() -> i32 { 42 }
pub struct Data { pub value: i32 }
"#;
        let file2 = r#"
use crate::helper;

pub fn main_func() {
    let x = helper();
}
"#;
        let r1 = parser.parse_file(Path::new("src/helper.rs"), file1).unwrap();
        let r2 = parser.parse_file(Path::new("src/main.rs"), file2).unwrap();

        let graph = CodeGraph::from_parse_results(Path::new("."), vec![r1, r2]);
        assert_eq!(graph.stats().files, 2);
        assert!(graph.stats().functions >= 2);
    }

    #[test]
    fn test_dependency_chain() {
        let parser = MultiParser::new().unwrap();
        let source = r#"
pub struct A {}
pub struct B {}
pub fn foo() {}
"#;
        let result = parser.parse_file(Path::new("test.rs"), source).unwrap();
        let graph = CodeGraph::from_parse_results(Path::new("."), vec![result]);

        // File should contain structs and function
        let chain = graph.dependency_chain("test.rs");
        assert!(chain.len() > 0);
    }

    #[test]
    fn test_empty_graph() {
        let graph = CodeGraph::new(PathBuf::from("."));
        assert_eq!(graph.node_count(), 0);
        assert_eq!(graph.edge_count(), 0);
        assert!(graph.stats().total_nodes == 0);
    }

    #[test]
    fn test_node_ids() {
        let graph = build_test_graph();
        let ids = graph.node_ids();
        assert!(ids.len() > 0);
        assert!(ids.contains(&"src/lib.rs"));
    }

    #[test]
    fn test_discover_files() {
        let dir = tempfile::tempdir().unwrap();
        let dir_path = dir.path().to_path_buf();
        std::fs::write(dir_path.join("main.rs"), "fn main() {}").unwrap();
        std::fs::write(dir_path.join("lib.py"), "def foo(): pass").unwrap();
        std::fs::write(dir_path.join("readme.md"), "# readme").unwrap(); // should be skipped

        let files = CodeGraph::discover_files(&dir_path).unwrap();
        // Should find .rs and .py files but not .md
        let supported_count = files
            .iter()
            .filter(|f| {
                let ext = f.extension().and_then(|e| e.to_str()).unwrap_or("");
                ext == "rs" || ext == "py"
            })
            .count();
        assert_eq!(supported_count, 2);
    }
}
