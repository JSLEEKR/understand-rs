mod rust_parser;
mod go_parser;
mod typescript_parser;
mod python_parser;

use std::path::{Path, PathBuf};

use crate::error::{Result, UnderstandError};
use crate::types::{CodeEdge, CodeNode, Language};

pub use rust_parser::RustParser;
pub use go_parser::GoParser;
pub use typescript_parser::TypeScriptParser;
pub use python_parser::PythonParser;

/// Result of parsing a single file.
#[derive(Debug, Clone)]
pub struct ParseResult {
    pub file_path: PathBuf,
    pub language: Language,
    pub nodes: Vec<CodeNode>,
    pub edges: Vec<CodeEdge>,
}

/// Trait for language-specific parsers.
pub trait LanguageParser: Send + Sync {
    /// Parse a source file and extract nodes and edges.
    fn parse(&self, file_path: &Path, source: &str) -> Result<ParseResult>;

    /// The language this parser handles.
    fn language(&self) -> Language;
}

/// Multi-language parser dispatcher.
pub struct MultiParser {
    rust_parser: RustParser,
    go_parser: GoParser,
    ts_parser: TypeScriptParser,
    python_parser: PythonParser,
}

impl MultiParser {
    pub fn new() -> Result<Self> {
        Ok(Self {
            rust_parser: RustParser::new()?,
            go_parser: GoParser::new()?,
            ts_parser: TypeScriptParser::new()?,
            python_parser: PythonParser::new()?,
        })
    }

    /// Parse a file, auto-detecting the language from the extension.
    pub fn parse_file(&self, file_path: &Path, source: &str) -> Result<ParseResult> {
        let ext = file_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("");

        let lang = Language::from_extension(ext).ok_or_else(|| {
            UnderstandError::UnsupportedLanguage(ext.to_string())
        })?;

        self.parse_with_language(file_path, source, lang)
    }

    /// Parse a file with a specific language.
    pub fn parse_with_language(
        &self,
        file_path: &Path,
        source: &str,
        lang: Language,
    ) -> Result<ParseResult> {
        match lang {
            Language::Rust => self.rust_parser.parse(file_path, source),
            Language::Go => self.go_parser.parse(file_path, source),
            Language::TypeScript | Language::JavaScript => self.ts_parser.parse(file_path, source),
            Language::Python => self.python_parser.parse(file_path, source),
        }
    }

    /// Check if a file extension is supported.
    pub fn is_supported(ext: &str) -> bool {
        Language::from_extension(ext).is_some()
    }
}

impl Default for MultiParser {
    fn default() -> Self {
        Self::new().expect("Failed to initialize multi-parser")
    }
}

/// Generate a unique node ID from file path and symbol name.
pub fn make_node_id(file_path: &Path, name: &str) -> String {
    let path_str = file_path.to_string_lossy().replace('\\', "/");
    format!("{}::{}", path_str, name)
}

/// Generate a file node ID.
pub fn make_file_id(file_path: &Path) -> String {
    file_path.to_string_lossy().replace('\\', "/")
}
