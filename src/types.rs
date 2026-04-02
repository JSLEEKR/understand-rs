use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::PathBuf;

/// The type of a node in the knowledge graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    File,
    Function,
    Method,
    Class,
    Struct,
    Enum,
    Interface,
    Trait,
    Import,
    Export,
    Constant,
    Variable,
    TypeAlias,
    Module,
}

impl fmt::Display for NodeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NodeKind::File => write!(f, "file"),
            NodeKind::Function => write!(f, "function"),
            NodeKind::Method => write!(f, "method"),
            NodeKind::Class => write!(f, "class"),
            NodeKind::Struct => write!(f, "struct"),
            NodeKind::Enum => write!(f, "enum"),
            NodeKind::Interface => write!(f, "interface"),
            NodeKind::Trait => write!(f, "trait"),
            NodeKind::Import => write!(f, "import"),
            NodeKind::Export => write!(f, "export"),
            NodeKind::Constant => write!(f, "constant"),
            NodeKind::Variable => write!(f, "variable"),
            NodeKind::TypeAlias => write!(f, "type_alias"),
            NodeKind::Module => write!(f, "module"),
        }
    }
}

/// The type of an edge (relationship) in the knowledge graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    /// File imports another file/module
    Imports,
    /// Function/method calls another function
    Calls,
    /// Class/struct extends/inherits another
    Extends,
    /// Class/struct implements an interface/trait
    Implements,
    /// File contains a symbol (function, class, etc.)
    Contains,
    /// Symbol references another symbol
    References,
    /// Symbol exports another symbol
    Exports,
    /// Type dependency (field type, return type, parameter type)
    TypeDependency,
}

impl fmt::Display for EdgeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EdgeKind::Imports => write!(f, "imports"),
            EdgeKind::Calls => write!(f, "calls"),
            EdgeKind::Extends => write!(f, "extends"),
            EdgeKind::Implements => write!(f, "implements"),
            EdgeKind::Contains => write!(f, "contains"),
            EdgeKind::References => write!(f, "references"),
            EdgeKind::Exports => write!(f, "exports"),
            EdgeKind::TypeDependency => write!(f, "type_dependency"),
        }
    }
}

/// The architectural layer a node belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArchLayer {
    Api,
    Service,
    Data,
    Ui,
    Utility,
    Config,
    Test,
    Unknown,
}

impl fmt::Display for ArchLayer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArchLayer::Api => write!(f, "api"),
            ArchLayer::Service => write!(f, "service"),
            ArchLayer::Data => write!(f, "data"),
            ArchLayer::Ui => write!(f, "ui"),
            ArchLayer::Utility => write!(f, "utility"),
            ArchLayer::Config => write!(f, "config"),
            ArchLayer::Test => write!(f, "test"),
            ArchLayer::Unknown => write!(f, "unknown"),
        }
    }
}

/// A programming language supported by the parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Rust,
    Go,
    TypeScript,
    JavaScript,
    Python,
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Language::Rust => write!(f, "rust"),
            Language::Go => write!(f, "go"),
            Language::TypeScript => write!(f, "typescript"),
            Language::JavaScript => write!(f, "javascript"),
            Language::Python => write!(f, "python"),
        }
    }
}

impl Language {
    /// Detect language from file extension.
    pub fn from_extension(ext: &str) -> Option<Language> {
        match ext {
            "rs" => Some(Language::Rust),
            "go" => Some(Language::Go),
            "ts" | "tsx" => Some(Language::TypeScript),
            "js" | "jsx" => Some(Language::JavaScript),
            "py" => Some(Language::Python),
            _ => None,
        }
    }

    /// Get the file extensions for this language.
    pub fn extensions(&self) -> &[&str] {
        match self {
            Language::Rust => &["rs"],
            Language::Go => &["go"],
            Language::TypeScript => &["ts", "tsx"],
            Language::JavaScript => &["js", "jsx"],
            Language::Python => &["py"],
        }
    }
}

/// A span of lines in a source file.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LineRange {
    pub start: usize,
    pub end: usize,
}

/// A node in the knowledge graph representing a code element.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodeNode {
    /// Unique identifier (typically "file_path::symbol_name")
    pub id: String,
    /// Human-readable name
    pub name: String,
    /// What kind of code element this is
    pub kind: NodeKind,
    /// The source file containing this node
    pub file_path: PathBuf,
    /// Line range in the source file
    pub line_range: LineRange,
    /// Architectural layer
    pub layer: ArchLayer,
    /// The programming language
    pub language: Language,
    /// Optional code snippet
    pub snippet: Option<String>,
    /// Visibility (pub, pub(crate), private, etc.)
    pub visibility: Option<String>,
    /// Signature for functions/methods
    pub signature: Option<String>,
}

impl CodeNode {
    /// Create a new CodeNode.
    pub fn new(
        id: String,
        name: String,
        kind: NodeKind,
        file_path: PathBuf,
        line_range: LineRange,
        language: Language,
    ) -> Self {
        Self {
            id,
            name,
            kind,
            file_path,
            line_range,
            layer: ArchLayer::Unknown,
            language,
            snippet: None,
            visibility: None,
            signature: None,
        }
    }
}

/// An edge in the knowledge graph representing a relationship.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodeEdge {
    /// Source node ID
    pub source: String,
    /// Target node ID
    pub target: String,
    /// What kind of relationship this is
    pub kind: EdgeKind,
}

impl CodeEdge {
    pub fn new(source: String, target: String, kind: EdgeKind) -> Self {
        Self {
            source,
            target,
            kind,
        }
    }
}

/// Metadata about the analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisMetadata {
    pub root_path: PathBuf,
    pub languages: Vec<Language>,
    pub total_files: usize,
    pub total_nodes: usize,
    pub total_edges: usize,
    pub analysis_duration_ms: u64,
    pub version: String,
}

/// The complete knowledge graph export format.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeGraph {
    pub metadata: AnalysisMetadata,
    pub nodes: Vec<CodeNode>,
    pub edges: Vec<CodeEdge>,
}

/// Statistics about the knowledge graph.
#[derive(Debug, Clone, Default)]
pub struct GraphStats {
    pub total_nodes: usize,
    pub total_edges: usize,
    pub files: usize,
    pub functions: usize,
    pub methods: usize,
    pub classes: usize,
    pub structs: usize,
    pub enums: usize,
    pub interfaces: usize,
    pub traits: usize,
    pub imports: usize,
    pub exports: usize,
    pub constants: usize,
    pub variables: usize,
    pub type_aliases: usize,
    pub modules: usize,
    pub layers: std::collections::HashMap<ArchLayer, usize>,
    pub languages: std::collections::HashMap<Language, usize>,
}
