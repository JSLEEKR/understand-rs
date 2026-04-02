//! # understand-rs
//!
//! Turn any codebase into a searchable knowledge graph.
//!
//! A Rust reimplementation of [Understand-Anything](https://github.com/Lum1104/Understand-Anything)
//! that parses source code using tree-sitter, builds a knowledge graph with petgraph,
//! and supports fuzzy search, dependency analysis, and multiple export formats.
//!
//! ## Supported Languages
//! - Rust
//! - Go
//! - TypeScript / JavaScript
//! - Python
//!
//! ## Features
//! - Multi-language AST parsing via tree-sitter
//! - Knowledge graph with nodes (files, functions, classes, etc.) and edges (calls, imports, extends)
//! - Architectural layer detection (API, Service, Data, UI, Utility, Config, Test)
//! - Fuzzy search across all symbols
//! - Dependency chain analysis and shortest path finding
//! - Export to JSON, DOT (Graphviz), Mermaid, and CSV
//!
//! ## Quick Start
//! ```no_run
//! use understand_rs::graph::CodeGraph;
//! use understand_rs::query::{self, Query};
//! use understand_rs::export::{self, ExportFormat};
//! use std::path::Path;
//!
//! let graph = CodeGraph::analyze(Path::new("./my-project")).unwrap();
//! let results = query::execute(&graph, &Query::Search("Config".to_string()));
//! let json = export::export_to_string(&graph, ExportFormat::Json).unwrap();
//! ```

pub mod error;
pub mod export;
pub mod graph;
pub mod layer;
pub mod parser;
pub mod query;
pub mod types;
