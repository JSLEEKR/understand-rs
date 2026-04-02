use std::path::Path;

use tree_sitter::{Parser, Tree};

use crate::error::{Result, UnderstandError};
use crate::types::*;

use super::{make_file_id, make_node_id, LanguageParser, ParseResult};

pub struct RustParser {
    _private: (),
}

impl RustParser {
    pub fn new() -> Result<Self> {
        Ok(Self { _private: () })
    }

    fn create_parser() -> Result<Parser> {
        let mut parser = Parser::new();
        let language = tree_sitter_rust::LANGUAGE;
        parser.set_language(&language.into()).map_err(|e| {
            UnderstandError::Parse {
                file: "".to_string(),
                message: format!("Failed to set Rust language: {}", e),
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

    fn extract_nodes_and_edges(
        file_path: &Path,
        source: &str,
        tree: &Tree,
    ) -> (Vec<CodeNode>, Vec<CodeEdge>) {
        let mut nodes = Vec::new();
        let mut edges = Vec::new();
        let file_id = make_file_id(file_path);
        let source_bytes = source.as_bytes();

        // Add file node
        let line_count = source.lines().count();
        nodes.push(CodeNode::new(
            file_id.clone(),
            file_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "unknown".to_string()),
            NodeKind::File,
            file_path.to_path_buf(),
            LineRange {
                start: 1,
                end: line_count,
            },
            Language::Rust,
        ));

        let root = tree.root_node();
        let mut cursor = root.walk();

        for child in root.children(&mut cursor) {
            match child.kind() {
                "function_item" => {
                    Self::extract_function(&mut nodes, &mut edges, file_path, &file_id, &child, source_bytes, false);
                }
                "struct_item" => {
                    Self::extract_struct(&mut nodes, &mut edges, file_path, &file_id, &child, source_bytes);
                }
                "enum_item" => {
                    Self::extract_enum(&mut nodes, &mut edges, file_path, &file_id, &child, source_bytes);
                }
                "trait_item" => {
                    Self::extract_trait(&mut nodes, &mut edges, file_path, &file_id, &child, source_bytes);
                }
                "impl_item" => {
                    Self::extract_impl(&mut nodes, &mut edges, file_path, &file_id, &child, source_bytes);
                }
                "use_declaration" => {
                    Self::extract_use(&mut nodes, &mut edges, file_path, &file_id, &child, source_bytes);
                }
                "const_item" => {
                    Self::extract_const(&mut nodes, &mut edges, file_path, &file_id, &child, source_bytes);
                }
                "static_item" => {
                    Self::extract_const(&mut nodes, &mut edges, file_path, &file_id, &child, source_bytes);
                }
                "type_item" => {
                    Self::extract_type_alias(&mut nodes, &mut edges, file_path, &file_id, &child, source_bytes);
                }
                "mod_item" => {
                    Self::extract_module(&mut nodes, &mut edges, file_path, &file_id, &child, source_bytes);
                }
                _ => {}
            }
        }

        // Extract function calls from the entire tree
        Self::extract_calls(&mut edges, file_path, &root, source_bytes);

        (nodes, edges)
    }

    fn get_node_text<'a>(node: &tree_sitter::Node<'a>, source: &'a [u8]) -> String {
        node.utf8_text(source).unwrap_or("").to_string()
    }

    fn get_visibility(node: &tree_sitter::Node<'_>, source: &[u8]) -> Option<String> {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "visibility_modifier" {
                return Some(Self::get_node_text(&child, source));
            }
        }
        None
    }

    fn get_name_from_child(node: &tree_sitter::Node<'_>, source: &[u8]) -> Option<String> {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "identifier" || child.kind() == "type_identifier" {
                return Some(Self::get_node_text(&child, source));
            }
        }
        None
    }

    fn extract_function(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
        is_method: bool,
    ) {
        let name = match Self::get_name_from_child(node, source) {
            Some(n) => n,
            None => return,
        };

        let kind = if is_method {
            NodeKind::Method
        } else {
            NodeKind::Function
        };

        let node_id = make_node_id(file_path, &name);
        let visibility = Self::get_visibility(node, source);

        // Extract signature (first line)
        let start_line = node.start_position().row;
        let full_text = Self::get_node_text(node, source);
        let signature = full_text.lines().next().map(|l| l.trim().to_string());

        let mut code_node = CodeNode::new(
            node_id.clone(),
            name,
            kind,
            file_path.to_path_buf(),
            LineRange {
                start: start_line + 1,
                end: node.end_position().row + 1,
            },
            Language::Rust,
        );
        code_node.visibility = visibility;
        code_node.signature = signature;

        nodes.push(code_node);
        edges.push(CodeEdge::new(
            file_id.to_string(),
            node_id,
            EdgeKind::Contains,
        ));
    }

    fn extract_struct(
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
        let visibility = Self::get_visibility(node, source);

        let mut code_node = CodeNode::new(
            node_id.clone(),
            name,
            NodeKind::Struct,
            file_path.to_path_buf(),
            LineRange {
                start: node.start_position().row + 1,
                end: node.end_position().row + 1,
            },
            Language::Rust,
        );
        code_node.visibility = visibility;
        nodes.push(code_node);
        edges.push(CodeEdge::new(
            file_id.to_string(),
            node_id,
            EdgeKind::Contains,
        ));
    }

    fn extract_enum(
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
        let visibility = Self::get_visibility(node, source);

        let mut code_node = CodeNode::new(
            node_id.clone(),
            name,
            NodeKind::Enum,
            file_path.to_path_buf(),
            LineRange {
                start: node.start_position().row + 1,
                end: node.end_position().row + 1,
            },
            Language::Rust,
        );
        code_node.visibility = visibility;
        nodes.push(code_node);
        edges.push(CodeEdge::new(
            file_id.to_string(),
            node_id,
            EdgeKind::Contains,
        ));
    }

    fn extract_trait(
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
        let visibility = Self::get_visibility(node, source);

        let mut code_node = CodeNode::new(
            node_id.clone(),
            name,
            NodeKind::Trait,
            file_path.to_path_buf(),
            LineRange {
                start: node.start_position().row + 1,
                end: node.end_position().row + 1,
            },
            Language::Rust,
        );
        code_node.visibility = visibility;
        nodes.push(code_node);
        edges.push(CodeEdge::new(
            file_id.to_string(),
            node_id,
            EdgeKind::Contains,
        ));
    }

    fn extract_impl(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
    ) {
        // Find the type being implemented
        let mut type_name = None;
        let mut trait_name = None;
        let mut cursor = node.walk();

        for child in node.children(&mut cursor) {
            match child.kind() {
                "type_identifier" => {
                    if type_name.is_none() {
                        type_name = Some(Self::get_node_text(&child, source));
                    } else if trait_name.is_none() {
                        // In `impl Trait for Type`, second type_identifier is the target
                        trait_name = type_name.take();
                        type_name = Some(Self::get_node_text(&child, source));
                    }
                }
                "generic_type" => {
                    // Handle `impl<T> Type<T>`
                    let mut inner_cursor = child.walk();
                    for inner in child.children(&mut inner_cursor) {
                        if inner.kind() == "type_identifier" {
                            if type_name.is_none() {
                                type_name = Some(Self::get_node_text(&inner, source));
                            } else if trait_name.is_none() {
                                trait_name = type_name.take();
                                type_name = Some(Self::get_node_text(&inner, source));
                            }
                            break;
                        }
                    }
                }
                _ => {}
            }
        }

        // Add implements edge if trait impl
        if let (Some(ref tname), Some(ref type_n)) = (&trait_name, &type_name) {
            let type_id = make_node_id(file_path, type_n);
            let trait_id = make_node_id(file_path, tname);
            edges.push(CodeEdge::new(type_id, trait_id, EdgeKind::Implements));
        }

        // Extract methods from the impl block
        let mut cursor2 = node.walk();
        for child in node.children(&mut cursor2) {
            if child.kind() == "declaration_list" {
                let mut inner_cursor = child.walk();
                for item in child.children(&mut inner_cursor) {
                    if item.kind() == "function_item" {
                        Self::extract_function(nodes, edges, file_path, file_id, &item, source, true);
                    }
                }
            }
        }
    }

    fn extract_use(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
    ) {
        let text = Self::get_node_text(node, source);
        // Extract the path from `use foo::bar::baz;`
        let import_path = text
            .strip_prefix("use ")
            .or_else(|| text.strip_prefix("pub use "))
            .unwrap_or(&text)
            .trim_end_matches(';')
            .trim()
            .to_string();

        let name = import_path
            .split("::")
            .last()
            .unwrap_or(&import_path)
            .trim_matches(|c: char| c == '{' || c == '}' || c == ' ')
            .to_string();

        let node_id = make_node_id(file_path, &format!("import::{}", import_path));

        let mut code_node = CodeNode::new(
            node_id.clone(),
            name,
            NodeKind::Import,
            file_path.to_path_buf(),
            LineRange {
                start: node.start_position().row + 1,
                end: node.end_position().row + 1,
            },
            Language::Rust,
        );
        code_node.snippet = Some(text);
        nodes.push(code_node);
        edges.push(CodeEdge::new(
            file_id.to_string(),
            node_id,
            EdgeKind::Imports,
        ));
    }

    fn extract_const(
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
        let visibility = Self::get_visibility(node, source);

        let mut code_node = CodeNode::new(
            node_id.clone(),
            name,
            NodeKind::Constant,
            file_path.to_path_buf(),
            LineRange {
                start: node.start_position().row + 1,
                end: node.end_position().row + 1,
            },
            Language::Rust,
        );
        code_node.visibility = visibility;
        nodes.push(code_node);
        edges.push(CodeEdge::new(
            file_id.to_string(),
            node_id,
            EdgeKind::Contains,
        ));
    }

    fn extract_type_alias(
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
        let visibility = Self::get_visibility(node, source);

        let mut code_node = CodeNode::new(
            node_id.clone(),
            name,
            NodeKind::TypeAlias,
            file_path.to_path_buf(),
            LineRange {
                start: node.start_position().row + 1,
                end: node.end_position().row + 1,
            },
            Language::Rust,
        );
        code_node.visibility = visibility;
        nodes.push(code_node);
        edges.push(CodeEdge::new(
            file_id.to_string(),
            node_id,
            EdgeKind::Contains,
        ));
    }

    fn extract_module(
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

        let node_id = make_node_id(file_path, &format!("mod::{}", name));
        let visibility = Self::get_visibility(node, source);

        let mut code_node = CodeNode::new(
            node_id.clone(),
            name,
            NodeKind::Module,
            file_path.to_path_buf(),
            LineRange {
                start: node.start_position().row + 1,
                end: node.end_position().row + 1,
            },
            Language::Rust,
        );
        code_node.visibility = visibility;
        nodes.push(code_node);
        edges.push(CodeEdge::new(
            file_id.to_string(),
            node_id,
            EdgeKind::Contains,
        ));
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
                // Get the function being called
                if let Some(func_node) = current.child_by_field_name("function") {
                    let func_name = Self::get_node_text(&func_node, source);
                    // Find the enclosing function
                    if let Some(enclosing) = Self::find_enclosing_function(&current, source) {
                        let caller_id = make_node_id(file_path, &enclosing);
                        let callee_name = func_name.split("::").last().unwrap_or(&func_name);
                        // We create a "soft" reference — the target may be in another file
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
            if parent.kind() == "function_item" {
                return Self::get_name_from_child(&parent, source);
            }
            current = parent.parent();
        }
        None
    }
}

impl LanguageParser for RustParser {
    fn parse(&self, file_path: &Path, source: &str) -> Result<ParseResult> {
        let tree = Self::parse_tree(file_path, source)?;
        let (nodes, edges) = Self::extract_nodes_and_edges(file_path, source, &tree);

        Ok(ParseResult {
            file_path: file_path.to_path_buf(),
            language: Language::Rust,
            nodes,
            edges,
        })
    }

    fn language(&self) -> Language {
        Language::Rust
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_rust(source: &str) -> ParseResult {
        let parser = RustParser::new().unwrap();
        parser
            .parse(Path::new("test.rs"), source)
            .unwrap()
    }

    #[test]
    fn test_parse_empty_file() {
        let result = parse_rust("");
        assert_eq!(result.nodes.len(), 1); // Just the file node
        assert_eq!(result.nodes[0].kind, NodeKind::File);
    }

    #[test]
    fn test_parse_function() {
        let result = parse_rust("fn hello() { println!(\"hello\"); }");
        let funcs: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Function).collect();
        assert_eq!(funcs.len(), 1);
        assert_eq!(funcs[0].name, "hello");
    }

    #[test]
    fn test_parse_pub_function() {
        let result = parse_rust("pub fn greet(name: &str) -> String { format!(\"Hi {}\", name) }");
        let funcs: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Function).collect();
        assert_eq!(funcs.len(), 1);
        assert_eq!(funcs[0].name, "greet");
        assert_eq!(funcs[0].visibility.as_deref(), Some("pub"));
    }

    #[test]
    fn test_parse_struct() {
        let result = parse_rust("pub struct Point { pub x: f64, pub y: f64 }");
        let structs: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Struct).collect();
        assert_eq!(structs.len(), 1);
        assert_eq!(structs[0].name, "Point");
    }

    #[test]
    fn test_parse_enum() {
        let result = parse_rust("pub enum Color { Red, Green, Blue }");
        let enums: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Enum).collect();
        assert_eq!(enums.len(), 1);
        assert_eq!(enums[0].name, "Color");
    }

    #[test]
    fn test_parse_trait() {
        let result = parse_rust("pub trait Drawable { fn draw(&self); }");
        let traits: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Trait).collect();
        assert_eq!(traits.len(), 1);
        assert_eq!(traits[0].name, "Drawable");
    }

    #[test]
    fn test_parse_impl_methods() {
        let source = r#"
struct Foo;
impl Foo {
    fn bar(&self) {}
    fn baz(&mut self) {}
}
"#;
        let result = parse_rust(source);
        let methods: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Method).collect();
        assert_eq!(methods.len(), 2);
    }

    #[test]
    fn test_parse_use_declaration() {
        let result = parse_rust("use std::collections::HashMap;");
        let imports: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Import).collect();
        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].name, "HashMap");
    }

    #[test]
    fn test_parse_const() {
        let result = parse_rust("const MAX_SIZE: usize = 100;");
        let consts: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Constant).collect();
        assert_eq!(consts.len(), 1);
        assert_eq!(consts[0].name, "MAX_SIZE");
    }

    #[test]
    fn test_parse_type_alias() {
        let result = parse_rust("type Result<T> = std::result::Result<T, Error>;");
        let aliases: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::TypeAlias).collect();
        assert_eq!(aliases.len(), 1);
        assert_eq!(aliases[0].name, "Result");
    }

    #[test]
    fn test_parse_module() {
        let result = parse_rust("mod tests {}");
        let mods: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Module).collect();
        assert_eq!(mods.len(), 1);
        assert_eq!(mods[0].name, "tests");
    }

    #[test]
    fn test_contains_edges() {
        let result = parse_rust("fn foo() {} struct Bar {}");
        let contains: Vec<_> = result.edges.iter().filter(|e| e.kind == EdgeKind::Contains).collect();
        assert_eq!(contains.len(), 2);
    }

    #[test]
    fn test_trait_impl_edges() {
        let source = r#"
trait Display {}
struct Foo;
impl Display for Foo {}
"#;
        let result = parse_rust(source);
        let implements: Vec<_> = result.edges.iter().filter(|e| e.kind == EdgeKind::Implements).collect();
        assert_eq!(implements.len(), 1);
    }

    #[test]
    fn test_function_calls() {
        let source = r#"
fn helper() {}
fn main() {
    helper();
}
"#;
        let result = parse_rust(source);
        let calls: Vec<_> = result.edges.iter().filter(|e| e.kind == EdgeKind::Calls).collect();
        assert!(calls.len() >= 1);
    }

    #[test]
    fn test_complex_rust_file() {
        let source = r#"
use std::io;
use std::fmt;

const VERSION: &str = "1.0";

pub struct Config {
    pub name: String,
    pub debug: bool,
}

pub enum Status {
    Active,
    Inactive,
}

pub trait Configurable {
    fn configure(&mut self, config: &Config);
}

impl Config {
    pub fn new(name: String) -> Self {
        Self { name, debug: false }
    }

    pub fn with_debug(mut self) -> Self {
        self.debug = true;
        self
    }
}

impl Configurable for Config {
    fn configure(&mut self, config: &Config) {
        self.name = config.name.clone();
    }
}

pub fn run(config: Config) -> Result<(), io::Error> {
    Ok(())
}
"#;
        let result = parse_rust(source);

        let files: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::File).collect();
        assert_eq!(files.len(), 1);

        let imports: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Import).collect();
        assert_eq!(imports.len(), 2);

        let structs: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Struct).collect();
        assert_eq!(structs.len(), 1);
        assert_eq!(structs[0].name, "Config");

        let enums: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Enum).collect();
        assert_eq!(enums.len(), 1);

        let traits: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Trait).collect();
        assert_eq!(traits.len(), 1);

        let methods: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Method).collect();
        assert!(methods.len() >= 2); // new, with_debug, configure

        let funcs: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Function).collect();
        assert_eq!(funcs.len(), 1); // run
    }

    #[test]
    fn test_line_ranges() {
        let source = "fn foo() {\n    // body\n}\n\nfn bar() {\n    // body\n}";
        let result = parse_rust(source);
        let funcs: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Function).collect();
        assert_eq!(funcs.len(), 2);
        assert_eq!(funcs[0].line_range.start, 1);
        assert_eq!(funcs[1].line_range.start, 5);
    }
}
