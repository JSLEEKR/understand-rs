use std::path::Path;

use tree_sitter::{Parser, Tree};

use crate::error::{Result, UnderstandError};
use crate::types::*;

use super::{make_file_id, make_node_id, LanguageParser, ParseResult};

pub struct GoParser {
    _private: (),
}

impl GoParser {
    pub fn new() -> Result<Self> {
        Ok(Self { _private: () })
    }

    fn create_parser() -> Result<Parser> {
        let mut parser = Parser::new();
        let language = tree_sitter_go::LANGUAGE;
        parser.set_language(&language.into()).map_err(|e| {
            UnderstandError::Parse {
                file: "".to_string(),
                message: format!("Failed to set Go language: {}", e),
            }
        })?;
        Ok(parser)
    }

    fn parse_tree(file_path: &Path, source: &str) -> Result<Tree> {
        let mut parser = Self::create_parser()?;
        parser.parse(source, None).ok_or_else(|| UnderstandError::Parse {
            file: file_path.display().to_string(),
            message: "Failed to parse file".to_string(),
        })
    }

    fn get_node_text<'a>(node: &tree_sitter::Node<'a>, source: &'a [u8]) -> String {
        node.utf8_text(source).unwrap_or("").to_string()
    }

    fn get_name_from_child(node: &tree_sitter::Node<'_>, source: &[u8]) -> Option<String> {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            match child.kind() {
                "identifier" | "type_identifier" | "package_identifier" | "field_identifier" => {
                    return Some(Self::get_node_text(&child, source));
                }
                _ => {}
            }
        }
        None
    }

    fn is_exported(name: &str) -> bool {
        name.chars().next().map(|c| c.is_uppercase()).unwrap_or(false)
    }

    fn extract_nodes_and_edges(
        file_path: &Path,
        source: &str,
        tree: &Tree,
    ) -> (Vec<CodeNode>, Vec<CodeEdge>) {
        let mut nodes = Vec::new();
        let mut edges = Vec::new();
        let file_id = make_file_id(file_path);
        let source_bytes = source.as_bytes();

        let line_count = source.lines().count();
        nodes.push(CodeNode::new(
            file_id.clone(),
            file_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            NodeKind::File,
            file_path.to_path_buf(),
            LineRange { start: 1, end: line_count },
            Language::Go,
        ));

        let root = tree.root_node();
        let mut cursor = root.walk();

        for child in root.children(&mut cursor) {
            match child.kind() {
                "function_declaration" => {
                    Self::extract_function(&mut nodes, &mut edges, file_path, &file_id, &child, source_bytes);
                }
                "method_declaration" => {
                    Self::extract_method(&mut nodes, &mut edges, file_path, &file_id, &child, source_bytes);
                }
                "type_declaration" => {
                    Self::extract_type_decl(&mut nodes, &mut edges, file_path, &file_id, &child, source_bytes);
                }
                "import_declaration" => {
                    Self::extract_imports(&mut nodes, &mut edges, file_path, &file_id, &child, source_bytes);
                }
                "const_declaration" | "var_declaration" => {
                    Self::extract_var_const(&mut nodes, &mut edges, file_path, &file_id, &child, source_bytes);
                }
                "package_clause" => {
                    Self::extract_package(&mut nodes, &mut edges, file_path, &file_id, &child, source_bytes);
                }
                _ => {}
            }
        }

        Self::extract_calls(&mut edges, file_path, &root, source_bytes);

        (nodes, edges)
    }

    fn extract_function(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
    ) {
        let name = match Self::get_name_from_child(node, source) {
            Some(n) => n,
            None => return,
        };

        let node_id = make_node_id(file_path, &name);
        let visibility = if Self::is_exported(&name) {
            Some("exported".to_string())
        } else {
            Some("unexported".to_string())
        };

        let full_text = Self::get_node_text(node, source);
        let signature = full_text.lines().next().map(|l| l.trim().to_string());

        let mut code_node = CodeNode::new(
            node_id.clone(),
            name,
            NodeKind::Function,
            file_path.to_path_buf(),
            LineRange {
                start: node.start_position().row + 1,
                end: node.end_position().row + 1,
            },
            Language::Go,
        );
        code_node.visibility = visibility;
        code_node.signature = signature;
        nodes.push(code_node);
        edges.push(CodeEdge::new(file_id.to_string(), node_id, EdgeKind::Contains));
    }

    fn extract_method(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
    ) {
        let name = match Self::get_name_from_child(node, source) {
            Some(n) => n,
            None => return,
        };

        let node_id = make_node_id(file_path, &name);
        let visibility = if Self::is_exported(&name) {
            Some("exported".to_string())
        } else {
            Some("unexported".to_string())
        };

        let full_text = Self::get_node_text(node, source);
        let signature = full_text.lines().next().map(|l| l.trim().to_string());

        let mut code_node = CodeNode::new(
            node_id.clone(),
            name,
            NodeKind::Method,
            file_path.to_path_buf(),
            LineRange {
                start: node.start_position().row + 1,
                end: node.end_position().row + 1,
            },
            Language::Go,
        );
        code_node.visibility = visibility;
        code_node.signature = signature;
        nodes.push(code_node);
        edges.push(CodeEdge::new(file_id.to_string(), node_id, EdgeKind::Contains));
    }

    fn extract_type_decl(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
    ) {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "type_spec" {
                let name = match Self::get_name_from_child(&child, source) {
                    Some(n) => n,
                    None => continue,
                };

                // Determine if struct or interface
                let mut kind = NodeKind::TypeAlias;
                let mut inner_cursor = child.walk();
                for inner in child.children(&mut inner_cursor) {
                    match inner.kind() {
                        "struct_type" => kind = NodeKind::Struct,
                        "interface_type" => kind = NodeKind::Interface,
                        _ => {}
                    }
                }

                let node_id = make_node_id(file_path, &name);
                let visibility = if Self::is_exported(&name) {
                    Some("exported".to_string())
                } else {
                    Some("unexported".to_string())
                };

                let mut code_node = CodeNode::new(
                    node_id.clone(),
                    name,
                    kind,
                    file_path.to_path_buf(),
                    LineRange {
                        start: child.start_position().row + 1,
                        end: child.end_position().row + 1,
                    },
                    Language::Go,
                );
                code_node.visibility = visibility;
                nodes.push(code_node);
                edges.push(CodeEdge::new(file_id.to_string(), node_id, EdgeKind::Contains));
            }
        }
    }

    fn extract_imports(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
    ) {
        let mut stack = vec![*node];
        while let Some(current) = stack.pop() {
            if current.kind() == "import_spec" {
                let text = Self::get_node_text(&current, source);
                let import_path = text.trim().trim_matches('"').to_string();
                let name = import_path.split('/').last().unwrap_or(&import_path).to_string();

                let node_id = make_node_id(file_path, &format!("import::{}", import_path));
                let mut code_node = CodeNode::new(
                    node_id.clone(),
                    name,
                    NodeKind::Import,
                    file_path.to_path_buf(),
                    LineRange {
                        start: current.start_position().row + 1,
                        end: current.end_position().row + 1,
                    },
                    Language::Go,
                );
                code_node.snippet = Some(text);
                nodes.push(code_node);
                edges.push(CodeEdge::new(file_id.to_string(), node_id, EdgeKind::Imports));
            }

            let mut cursor = current.walk();
            for child in current.children(&mut cursor) {
                stack.push(child);
            }
        }
    }

    fn extract_var_const(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
    ) {
        let is_const = node.kind() == "const_declaration";
        let kind = if is_const { NodeKind::Constant } else { NodeKind::Variable };

        let mut stack = vec![*node];
        while let Some(current) = stack.pop() {
            if current.kind() == "const_spec" || current.kind() == "var_spec" {
                if let Some(name) = Self::get_name_from_child(&current, source) {
                    let node_id = make_node_id(file_path, &name);
                    let visibility = if Self::is_exported(&name) {
                        Some("exported".to_string())
                    } else {
                        Some("unexported".to_string())
                    };

                    let mut code_node = CodeNode::new(
                        node_id.clone(),
                        name,
                        kind,
                        file_path.to_path_buf(),
                        LineRange {
                            start: current.start_position().row + 1,
                            end: current.end_position().row + 1,
                        },
                        Language::Go,
                    );
                    code_node.visibility = visibility;
                    nodes.push(code_node);
                    edges.push(CodeEdge::new(file_id.to_string(), node_id, EdgeKind::Contains));
                }
            }

            let mut cursor = current.walk();
            for child in current.children(&mut cursor) {
                stack.push(child);
            }
        }
    }

    fn extract_package(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
    ) {
        if let Some(name) = Self::get_name_from_child(node, source) {
            let node_id = make_node_id(file_path, &format!("package::{}", name));
            let code_node = CodeNode::new(
                node_id.clone(),
                name,
                NodeKind::Module,
                file_path.to_path_buf(),
                LineRange {
                    start: node.start_position().row + 1,
                    end: node.end_position().row + 1,
                },
                Language::Go,
            );
            nodes.push(code_node);
            edges.push(CodeEdge::new(file_id.to_string(), node_id, EdgeKind::Contains));
        }
    }

    fn extract_calls(
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
    ) {
        let mut stack = vec![*node];

        while let Some(current) = stack.pop() {
            if current.kind() == "call_expression" {
                if let Some(func_node) = current.child_by_field_name("function") {
                    let func_name = Self::get_node_text(&func_node, source);
                    if let Some(enclosing) = Self::find_enclosing_function(&current, source) {
                        let caller_id = make_node_id(file_path, &enclosing);
                        let callee_name = func_name.split('.').last().unwrap_or(&func_name);
                        let callee_id = format!("*::{}", callee_name);
                        edges.push(CodeEdge::new(caller_id, callee_id, EdgeKind::Calls));
                    }
                }
            }

            let mut cursor = current.walk();
            for child in current.children(&mut cursor) {
                stack.push(child);
            }
        }
    }

    fn find_enclosing_function(
        node: &tree_sitter::Node<'_>,
        source: &[u8],
    ) -> Option<String> {
        let mut current = node.parent();
        while let Some(parent) = current {
            match parent.kind() {
                "function_declaration" | "method_declaration" => {
                    return Self::get_name_from_child(&parent, source);
                }
                _ => {}
            }
            current = parent.parent();
        }
        None
    }
}

impl LanguageParser for GoParser {
    fn parse(&self, file_path: &Path, source: &str) -> Result<ParseResult> {
        let tree = Self::parse_tree(file_path, source)?;
        let (nodes, edges) = Self::extract_nodes_and_edges(file_path, source, &tree);

        Ok(ParseResult {
            file_path: file_path.to_path_buf(),
            language: Language::Go,
            nodes,
            edges,
        })
    }

    fn language(&self) -> Language {
        Language::Go
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_go(source: &str) -> ParseResult {
        let parser = GoParser::new().unwrap();
        parser.parse(Path::new("test.go"), source).unwrap()
    }

    #[test]
    fn test_parse_empty_go() {
        let result = parse_go("package main");
        assert!(result.nodes.iter().any(|n| n.kind == NodeKind::File));
        assert!(result.nodes.iter().any(|n| n.kind == NodeKind::Module));
    }

    #[test]
    fn test_parse_go_function() {
        let source = "package main\n\nfunc Hello() {}";
        let result = parse_go(source);
        let funcs: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Function).collect();
        assert_eq!(funcs.len(), 1);
        assert_eq!(funcs[0].name, "Hello");
        assert_eq!(funcs[0].visibility.as_deref(), Some("exported"));
    }

    #[test]
    fn test_parse_go_unexported() {
        let source = "package main\n\nfunc helper() {}";
        let result = parse_go(source);
        let funcs: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Function).collect();
        assert_eq!(funcs[0].visibility.as_deref(), Some("unexported"));
    }

    #[test]
    fn test_parse_go_struct() {
        let source = "package main\n\ntype Config struct {\n\tName string\n}";
        let result = parse_go(source);
        let structs: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Struct).collect();
        assert_eq!(structs.len(), 1);
        assert_eq!(structs[0].name, "Config");
    }

    #[test]
    fn test_parse_go_interface() {
        let source = "package main\n\ntype Reader interface {\n\tRead(p []byte) (n int, err error)\n}";
        let result = parse_go(source);
        let ifaces: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Interface).collect();
        assert_eq!(ifaces.len(), 1);
        assert_eq!(ifaces[0].name, "Reader");
    }

    #[test]
    fn test_parse_go_method() {
        let source = "package main\n\ntype Foo struct{}\n\nfunc (f *Foo) Bar() {}";
        let result = parse_go(source);
        let methods: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Method).collect();
        assert_eq!(methods.len(), 1);
        assert_eq!(methods[0].name, "Bar");
    }

    #[test]
    fn test_parse_go_imports() {
        let source = "package main\n\nimport (\n\t\"fmt\"\n\t\"os\"\n)";
        let result = parse_go(source);
        let imports: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Import).collect();
        assert_eq!(imports.len(), 2);
    }

    #[test]
    fn test_parse_go_const() {
        let source = "package main\n\nconst MaxSize = 100";
        let result = parse_go(source);
        let consts: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Constant).collect();
        assert_eq!(consts.len(), 1);
        assert_eq!(consts[0].name, "MaxSize");
    }

    #[test]
    fn test_parse_go_var() {
        let source = "package main\n\nvar count int";
        let result = parse_go(source);
        let vars: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Variable).collect();
        assert_eq!(vars.len(), 1);
        assert_eq!(vars[0].name, "count");
    }

    #[test]
    fn test_parse_complex_go() {
        let source = r#"
package server

import (
    "fmt"
    "net/http"
)

const DefaultPort = 8080

type Server struct {
    Port int
    Host string
}

type Handler interface {
    Handle(w http.ResponseWriter, r *http.Request)
}

func NewServer(port int) *Server {
    return &Server{Port: port}
}

func (s *Server) Start() error {
    return nil
}

func (s *Server) Stop() {}
"#;
        let result = parse_go(source);

        assert!(result.nodes.iter().any(|n| n.kind == NodeKind::File));
        assert!(result.nodes.iter().any(|n| n.kind == NodeKind::Module && n.name == "server"));
        assert_eq!(result.nodes.iter().filter(|n| n.kind == NodeKind::Import).count(), 2);
        assert_eq!(result.nodes.iter().filter(|n| n.kind == NodeKind::Constant).count(), 1);
        assert_eq!(result.nodes.iter().filter(|n| n.kind == NodeKind::Struct).count(), 1);
        assert_eq!(result.nodes.iter().filter(|n| n.kind == NodeKind::Interface).count(), 1);
        assert_eq!(result.nodes.iter().filter(|n| n.kind == NodeKind::Function).count(), 1);
        assert_eq!(result.nodes.iter().filter(|n| n.kind == NodeKind::Method).count(), 2);
    }
}
