use thiserror::Error;

/// All errors that can occur in understand-rs.
#[derive(Error, Debug)]
pub enum UnderstandError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Parse error in {file}: {message}")]
    Parse { file: String, message: String },

    #[error("Unsupported language: {0}")]
    UnsupportedLanguage(String),

    #[error("Node not found: {0}")]
    NodeNotFound(String),

    #[error("Graph error: {0}")]
    Graph(String),

    #[error("Query error: {0}")]
    Query(String),

    #[error("Export error: {0}")]
    Export(String),

    #[error("Walk error: {0}")]
    Walk(#[from] walkdir::Error),
}

pub type Result<T> = std::result::Result<T, UnderstandError>;
