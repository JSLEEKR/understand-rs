use std::path::Path;

use tree_sitter::{Parser, Tree};

use crate::error::{Result, UnderstandError};
use crate::types::*;

use super::{make_file_id, make_node_id, LanguageParser, ParseResult};

pub struct PythonParser {
    _private: (),
}

impl PythonParser {
    pub fn new() -> Result<Self> {
        Ok(Self { _private: () })
    }

    fn create_parser() -> Result<Parser> {
        let mut parser = Parser::new();
        let language = tree_sitter_python::LANGUAGE;
        parser.set_language(&language.into()).map_err(|e| {
            UnderstandError::Parse {
                file: "".to_string(),
                message: format!("Failed to set Python language: {}", e),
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
            if child.kind() == "identifier" {
                return Some(Self::get_node_text(&child, source));
            }
        }
        None
    }

    fn is_private(name: &str) -> bool {
        name.starts_with('_')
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
            Language::Python,
        ));

        let root = tree.root_node();
        Self::visit_top_level(&mut nodes, &mut edges, file_path, &file_id, &root, source_bytes, None);
        Self::extract_calls(&mut edges, file_path, &root, source_bytes);

        (nodes, edges)
    }

    fn visit_top_level(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
        parent_class: Option<&str>,
    ) {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            match child.kind() {
                "function_definition" => {
                    Self::extract_function(nodes, edges, file_path, file_id, &child, source, parent_class);
                }
                "class_definition" => {
                    Self::extract_class(nodes, edges, file_path, file_id, &child, source);
                }
                "import_statement" | "import_from_statement" => {
                    Self::extract_import(nodes, edges, file_path, file_id, &child, source);
                }
                "expression_statement" => {
                    // Handle module-level assignments (constants)
                    let mut inner = child.walk();
                    for inner_child in child.children(&mut inner) {
                        if inner_child.kind() == "assignment" {
                            Self::extract_assignment(nodes, edges, file_path, file_id, &inner_child, source);
                        }
                    }
                }
                "decorated_definition" => {
                    // Handle @decorator\ndef func or @decorator\nclass Foo
                    let mut inner = child.walk();
                    for inner_child in child.children(&mut inner) {
                        match inner_child.kind() {
                            "function_definition" => {
                                Self::extract_function(nodes, edges, file_path, file_id, &inner_child, source, parent_class);
                            }
                            "class_definition" => {
                                Self::extract_class(nodes, edges, file_path, file_id, &inner_child, source);
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn extract_function(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
        parent_class: Option<&str>,
    ) {
        let name = match Self::get_name_from_child(node, source) {
            Some(n) => n,
            None => return,
        };

        let is_method = parent_class.is_some();
        let kind = if is_method { NodeKind::Method } else { NodeKind::Function };

        let full_name = if let Some(cls) = parent_class {
            format!("{}.{}", cls, name)
        } else {
            name.clone()
        };

        let node_id = make_node_id(file_path, &full_name);
        let visibility = if Self::is_private(&name) {
            Some("private".to_string())
        } else {
            Some("public".to_string())
        };

        let full_text = Self::get_node_text(node, source);
        let signature = full_text.lines().next().map(|l| l.trim().to_string());

        let mut code_node = CodeNode::new(
            node_id.clone(),
            name,
            kind,
            file_path.to_path_buf(),
            LineRange {
                start: node.start_position().row + 1,
                end: node.end_position().row + 1,
            },
            Language::Python,
        );
        code_node.visibility = visibility;
        code_node.signature = signature;
        nodes.push(code_node);

        let parent_id = if let Some(cls) = parent_class {
            make_node_id(file_path, cls)
        } else {
            file_id.to_string()
        };
        edges.push(CodeEdge::new(parent_id, node_id, EdgeKind::Contains));
    }

    fn extract_class(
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
        let visibility = if Self::is_private(&name) {
            Some("private".to_string())
        } else {
            Some("public".to_string())
        };

        let mut code_node = CodeNode::new(
            node_id.clone(),
            name.clone(),
            NodeKind::Class,
            file_path.to_path_buf(),
            LineRange {
                start: node.start_position().row + 1,
                end: node.end_position().row + 1,
            },
            Language::Python,
        );
        code_node.visibility = visibility;
        nodes.push(code_node);
        edges.push(CodeEdge::new(file_id.to_string(), node_id.clone(), EdgeKind::Contains));

        // Extract base classes (inheritance)
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "argument_list" {
                let mut inner = child.walk();
                for arg in child.children(&mut inner) {
                    if arg.kind() == "identifier" {
                        let base_name = Self::get_node_text(&arg, source);
                        let base_id = format!("*::{}", base_name);
                        edges.push(CodeEdge::new(node_id.clone(), base_id, EdgeKind::Extends));
                    }
                }
            }
        }

        // Extract methods from class body
        let mut cursor2 = node.walk();
        for child in node.children(&mut cursor2) {
            if child.kind() == "block" {
                Self::visit_top_level(nodes, edges, file_path, file_id, &child, source, Some(&name));
            }
        }
    }

    fn extract_import(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
    ) {
        let text = Self::get_node_text(node, source);

        // Extract module name
        let module_name = if node.kind() == "import_from_statement" {
            // `from X import Y`
            let mut cursor = node.walk();
            let mut found = false;
            let mut mod_name = String::new();
            for child in node.children(&mut cursor) {
                if child.kind() == "dotted_name" || child.kind() == "relative_import" {
                    if !found {
                        mod_name = Self::get_node_text(&child, source);
                        found = true;
                    }
                }
            }
            mod_name
        } else {
            // `import X`
            let mut cursor = node.walk();
            let mut mod_name = String::new();
            for child in node.children(&mut cursor) {
                if child.kind() == "dotted_name" {
                    mod_name = Self::get_node_text(&child, source);
                    break;
                }
            }
            mod_name
        };

        let display_name = module_name.split('.').last().unwrap_or(&module_name).to_string();
        let node_id = make_node_id(file_path, &format!("import::{}", module_name));

        let mut code_node = CodeNode::new(
            node_id.clone(),
            display_name,
            NodeKind::Import,
            file_path.to_path_buf(),
            LineRange {
                start: node.start_position().row + 1,
                end: node.end_position().row + 1,
            },
            Language::Python,
        );
        code_node.snippet = Some(text);
        nodes.push(code_node);
        edges.push(CodeEdge::new(file_id.to_string(), node_id, EdgeKind::Imports));
    }

    fn extract_assignment(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
    ) {
        // Module-level assignments: NAME = value
        if let Some(left) = node.child_by_field_name("left") {
            if left.kind() == "identifier" {
                let name = Self::get_node_text(&left, source);
                // Convention: UPPER_CASE = constant
                let is_const = name.chars().all(|c| c.is_uppercase() || c == '_');
                let kind = if is_const { NodeKind::Constant } else { NodeKind::Variable };

                let node_id = make_node_id(file_path, &name);
                let visibility = if Self::is_private(&name) {
                    Some("private".to_string())
                } else {
                    Some("public".to_string())
                };

                let mut code_node = CodeNode::new(
                    node_id.clone(),
                    name,
                    kind,
                    file_path.to_path_buf(),
                    LineRange {
                        start: node.start_position().row + 1,
                        end: node.end_position().row + 1,
                    },
                    Language::Python,
                );
                code_node.visibility = visibility;
                nodes.push(code_node);
                edges.push(CodeEdge::new(file_id.to_string(), node_id, EdgeKind::Contains));
            }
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
            if current.kind() == "call" {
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
            if parent.kind() == "function_definition" {
                let fn_name = Self::get_name_from_child(&parent, source)?;
                // Check if it's a method (parent is class block)
                if let Some(grandparent) = parent.parent() {
                    if grandparent.kind() == "block" {
                        if let Some(class_node) = grandparent.parent() {
                            if class_node.kind() == "class_definition" {
                                if let Some(class_name) = Self::get_name_from_child(&class_node, source) {
                                    return Some(format!("{}.{}", class_name, fn_name));
                                }
                            }
                        }
                    }
                }
                return Some(fn_name);
            }
            current = parent.parent();
        }
        None
    }
}

impl LanguageParser for PythonParser {
    fn parse(&self, file_path: &Path, source: &str) -> Result<ParseResult> {
        let tree = Self::parse_tree(file_path, source)?;
        let (nodes, edges) = Self::extract_nodes_and_edges(file_path, source, &tree);

        Ok(ParseResult {
            file_path: file_path.to_path_buf(),
            language: Language::Python,
            nodes,
            edges,
        })
    }

    fn language(&self) -> Language {
        Language::Python
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_py(source: &str) -> ParseResult {
        let parser = PythonParser::new().unwrap();
        parser.parse(Path::new("test.py"), source).unwrap()
    }

    #[test]
    fn test_parse_py_function() {
        let result = parse_py("def hello():\n    pass");
        let funcs: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Function).collect();
        assert_eq!(funcs.len(), 1);
        assert_eq!(funcs[0].name, "hello");
    }

    #[test]
    fn test_parse_py_class() {
        let source = "class Animal:\n    def speak(self):\n        pass";
        let result = parse_py(source);
        let classes: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Class).collect();
        assert_eq!(classes.len(), 1);
        assert_eq!(classes[0].name, "Animal");

        let methods: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Method).collect();
        assert_eq!(methods.len(), 1);
    }

    #[test]
    fn test_parse_py_import() {
        let result = parse_py("import os");
        let imports: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Import).collect();
        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].name, "os");
    }

    #[test]
    fn test_parse_py_from_import() {
        let result = parse_py("from pathlib import Path");
        let imports: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Import).collect();
        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].name, "pathlib");
    }

    #[test]
    fn test_parse_py_constant() {
        let result = parse_py("MAX_SIZE = 100");
        let consts: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Constant).collect();
        assert_eq!(consts.len(), 1);
        assert_eq!(consts[0].name, "MAX_SIZE");
    }

    #[test]
    fn test_parse_py_variable() {
        let result = parse_py("counter = 0");
        let vars: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Variable).collect();
        assert_eq!(vars.len(), 1);
        assert_eq!(vars[0].name, "counter");
    }

    #[test]
    fn test_parse_py_private() {
        let result = parse_py("def _helper():\n    pass");
        let funcs: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Function).collect();
        assert_eq!(funcs[0].visibility.as_deref(), Some("private"));
    }

    #[test]
    fn test_parse_py_inheritance() {
        let source = "class Dog(Animal):\n    pass";
        let result = parse_py(source);
        let extends: Vec<_> = result.edges.iter().filter(|e| e.kind == EdgeKind::Extends).collect();
        assert_eq!(extends.len(), 1);
    }

    #[test]
    fn test_parse_py_decorated() {
        let source = "@staticmethod\ndef helper():\n    pass";
        let result = parse_py(source);
        let funcs: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Function).collect();
        assert_eq!(funcs.len(), 1);
    }

    #[test]
    fn test_parse_complex_py() {
        let source = r#"
import os
from typing import Optional, List

MAX_RETRIES = 3
_internal_state = {}

class Config:
    def __init__(self, name: str):
        self.name = name

    def validate(self) -> bool:
        return len(self.name) > 0

class Server(Config):
    def __init__(self, name: str, port: int):
        super().__init__(name)
        self.port = port

    def start(self):
        pass

    def _setup(self):
        pass

def create_server(name: str, port: int = 8080) -> Server:
    return Server(name, port)
"#;
        let result = parse_py(source);

        assert_eq!(result.nodes.iter().filter(|n| n.kind == NodeKind::Import).count(), 2);
        assert_eq!(result.nodes.iter().filter(|n| n.kind == NodeKind::Constant).count(), 1); // MAX_RETRIES
        assert_eq!(result.nodes.iter().filter(|n| n.kind == NodeKind::Class).count(), 2);
        assert!(result.nodes.iter().filter(|n| n.kind == NodeKind::Method).count() >= 4); // __init__, validate, start, _setup, plus Server.__init__
        assert_eq!(result.nodes.iter().filter(|n| n.kind == NodeKind::Function).count(), 1); // create_server

        // Server extends Config
        let extends: Vec<_> = result.edges.iter().filter(|e| e.kind == EdgeKind::Extends).collect();
        assert_eq!(extends.len(), 1);
    }
}
