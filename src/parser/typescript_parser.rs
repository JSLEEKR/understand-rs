use std::path::Path;

use tree_sitter::{Parser, Tree};

use crate::error::{Result, UnderstandError};
use crate::types::*;

use super::{make_file_id, make_node_id, LanguageParser, ParseResult};

pub struct TypeScriptParser {
    _private: (),
}

impl TypeScriptParser {
    pub fn new() -> Result<Self> {
        Ok(Self { _private: () })
    }

    fn create_parser(file_path: &Path) -> Result<Parser> {
        let mut parser = Parser::new();
        let ext = file_path.extension().and_then(|e| e.to_str()).unwrap_or("ts");

        let language = match ext {
            "tsx" | "jsx" => tree_sitter_typescript::LANGUAGE_TSX,
            _ => tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
        };

        parser.set_language(&language.into()).map_err(|e| {
            UnderstandError::Parse {
                file: file_path.display().to_string(),
                message: format!("Failed to set TypeScript language: {}", e),
            }
        })?;
        Ok(parser)
    }

    fn parse_tree(file_path: &Path, source: &str) -> Result<Tree> {
        let mut parser = Self::create_parser(file_path)?;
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
                "identifier" | "type_identifier" | "property_identifier" => {
                    return Some(Self::get_node_text(&child, source));
                }
                _ => {}
            }
        }
        None
    }

    fn detect_language(file_path: &Path) -> Language {
        match file_path.extension().and_then(|e| e.to_str()) {
            Some("js") | Some("jsx") => Language::JavaScript,
            _ => Language::TypeScript,
        }
    }

    fn has_export_keyword(node: &tree_sitter::Node<'_>, source: &[u8]) -> bool {
        // Check if parent is an export_statement
        if let Some(parent) = node.parent() {
            if parent.kind() == "export_statement" {
                return true;
            }
        }
        // Check for `export` keyword within the node text
        let text = Self::get_node_text(node, source);
        text.starts_with("export ")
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
        let lang = Self::detect_language(file_path);

        let line_count = source.lines().count();
        nodes.push(CodeNode::new(
            file_id.clone(),
            file_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            NodeKind::File,
            file_path.to_path_buf(),
            LineRange { start: 1, end: line_count },
            lang,
        ));

        let root = tree.root_node();
        Self::visit_node(&mut nodes, &mut edges, file_path, &file_id, &root, source_bytes, lang);
        Self::extract_calls(&mut edges, file_path, &root, source_bytes);

        (nodes, edges)
    }

    fn visit_node(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
        lang: Language,
    ) {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            match child.kind() {
                "function_declaration" => {
                    Self::extract_function(nodes, edges, file_path, file_id, &child, source, lang);
                }
                "class_declaration" => {
                    Self::extract_class(nodes, edges, file_path, file_id, &child, source, lang);
                }
                "interface_declaration" => {
                    Self::extract_interface(nodes, edges, file_path, file_id, &child, source, lang);
                }
                "type_alias_declaration" => {
                    Self::extract_type_alias(nodes, edges, file_path, file_id, &child, source, lang);
                }
                "enum_declaration" => {
                    Self::extract_enum(nodes, edges, file_path, file_id, &child, source, lang);
                }
                "import_statement" => {
                    Self::extract_import(nodes, edges, file_path, file_id, &child, source, lang);
                }
                "export_statement" => {
                    Self::extract_export(nodes, edges, file_path, file_id, &child, source, lang);
                }
                "lexical_declaration" => {
                    Self::extract_lexical(nodes, edges, file_path, file_id, &child, source, lang);
                }
                _ => {
                    // Recurse into children for nested declarations
                    Self::visit_node(nodes, edges, file_path, file_id, &child, source, lang);
                }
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
        lang: Language,
    ) {
        let name = match Self::get_name_from_child(node, source) {
            Some(n) => n,
            None => return,
        };

        let node_id = make_node_id(file_path, &name);
        let exported = Self::has_export_keyword(node, source);
        let visibility = if exported { Some("export".to_string()) } else { None };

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
            lang,
        );
        code_node.visibility = visibility;
        code_node.signature = signature;
        nodes.push(code_node);
        edges.push(CodeEdge::new(file_id.to_string(), node_id, EdgeKind::Contains));
    }

    fn extract_class(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
        lang: Language,
    ) {
        let name = match Self::get_name_from_child(node, source) {
            Some(n) => n,
            None => return,
        };

        let node_id = make_node_id(file_path, &name);
        let exported = Self::has_export_keyword(node, source);
        let visibility = if exported { Some("export".to_string()) } else { None };

        let mut code_node = CodeNode::new(
            node_id.clone(),
            name.clone(),
            NodeKind::Class,
            file_path.to_path_buf(),
            LineRange {
                start: node.start_position().row + 1,
                end: node.end_position().row + 1,
            },
            lang,
        );
        code_node.visibility = visibility;
        nodes.push(code_node);
        edges.push(CodeEdge::new(file_id.to_string(), node_id.clone(), EdgeKind::Contains));

        // Extract extends/implements
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "class_heritage" {
                let heritage_text = Self::get_node_text(&child, source);
                if heritage_text.contains("extends") {
                    // Find the extended class name
                    let mut inner = child.walk();
                    for hchild in child.children(&mut inner) {
                        if hchild.kind() == "extends_clause" {
                            if let Some(parent_name) = Self::get_name_from_child(&hchild, source) {
                                let parent_id = format!("*::{}", parent_name);
                                edges.push(CodeEdge::new(node_id.clone(), parent_id, EdgeKind::Extends));
                            }
                        }
                        if hchild.kind() == "implements_clause" {
                            let mut impl_cursor = hchild.walk();
                            for impl_child in hchild.children(&mut impl_cursor) {
                                if impl_child.kind() == "type_identifier" {
                                    let iface_name = Self::get_node_text(&impl_child, source);
                                    let iface_id = format!("*::{}", iface_name);
                                    edges.push(CodeEdge::new(node_id.clone(), iface_id, EdgeKind::Implements));
                                }
                            }
                        }
                    }
                }
            }
        }

        // Extract methods from class body
        let mut cursor2 = node.walk();
        for child in node.children(&mut cursor2) {
            if child.kind() == "class_body" {
                let mut body_cursor = child.walk();
                for member in child.children(&mut body_cursor) {
                    if member.kind() == "method_definition" || member.kind() == "public_field_definition" {
                        if let Some(method_name) = Self::get_name_from_child(&member, source) {
                            let method_id = make_node_id(file_path, &format!("{}.{}", name, method_name));
                            let full_text = Self::get_node_text(&member, source);
                            let signature = full_text.lines().next().map(|l| l.trim().to_string());

                            let mut method_node = CodeNode::new(
                                method_id.clone(),
                                method_name,
                                NodeKind::Method,
                                file_path.to_path_buf(),
                                LineRange {
                                    start: member.start_position().row + 1,
                                    end: member.end_position().row + 1,
                                },
                                lang,
                            );
                            method_node.signature = signature;
                            nodes.push(method_node);
                            edges.push(CodeEdge::new(node_id.clone(), method_id, EdgeKind::Contains));
                        }
                    }
                }
            }
        }
    }

    fn extract_interface(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
        lang: Language,
    ) {
        let name = match Self::get_name_from_child(node, source) {
            Some(n) => n,
            None => return,
        };

        let node_id = make_node_id(file_path, &name);
        let exported = Self::has_export_keyword(node, source);
        let visibility = if exported { Some("export".to_string()) } else { None };

        let mut code_node = CodeNode::new(
            node_id.clone(),
            name,
            NodeKind::Interface,
            file_path.to_path_buf(),
            LineRange {
                start: node.start_position().row + 1,
                end: node.end_position().row + 1,
            },
            lang,
        );
        code_node.visibility = visibility;
        nodes.push(code_node);
        edges.push(CodeEdge::new(file_id.to_string(), node_id, EdgeKind::Contains));
    }

    fn extract_type_alias(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
        lang: Language,
    ) {
        let name = match Self::get_name_from_child(node, source) {
            Some(n) => n,
            None => return,
        };

        let node_id = make_node_id(file_path, &name);
        let exported = Self::has_export_keyword(node, source);
        let visibility = if exported { Some("export".to_string()) } else { None };

        let mut code_node = CodeNode::new(
            node_id.clone(),
            name,
            NodeKind::TypeAlias,
            file_path.to_path_buf(),
            LineRange {
                start: node.start_position().row + 1,
                end: node.end_position().row + 1,
            },
            lang,
        );
        code_node.visibility = visibility;
        nodes.push(code_node);
        edges.push(CodeEdge::new(file_id.to_string(), node_id, EdgeKind::Contains));
    }

    fn extract_enum(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
        lang: Language,
    ) {
        let name = match Self::get_name_from_child(node, source) {
            Some(n) => n,
            None => return,
        };

        let node_id = make_node_id(file_path, &name);
        let exported = Self::has_export_keyword(node, source);
        let visibility = if exported { Some("export".to_string()) } else { None };

        let mut code_node = CodeNode::new(
            node_id.clone(),
            name,
            NodeKind::Enum,
            file_path.to_path_buf(),
            LineRange {
                start: node.start_position().row + 1,
                end: node.end_position().row + 1,
            },
            lang,
        );
        code_node.visibility = visibility;
        nodes.push(code_node);
        edges.push(CodeEdge::new(file_id.to_string(), node_id, EdgeKind::Contains));
    }

    fn extract_import(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
        lang: Language,
    ) {
        let text = Self::get_node_text(node, source);

        // Extract module path from the string literal
        let mut cursor = node.walk();
        let mut module_path = String::new();
        for child in node.children(&mut cursor) {
            if child.kind() == "string" {
                module_path = Self::get_node_text(&child, source)
                    .trim_matches(|c: char| c == '\'' || c == '"')
                    .to_string();
            }
        }

        if module_path.is_empty() {
            module_path = "unknown".to_string();
        }

        let name = module_path.split('/').last().unwrap_or(&module_path).to_string();
        let node_id = make_node_id(file_path, &format!("import::{}", module_path));

        let mut code_node = CodeNode::new(
            node_id.clone(),
            name,
            NodeKind::Import,
            file_path.to_path_buf(),
            LineRange {
                start: node.start_position().row + 1,
                end: node.end_position().row + 1,
            },
            lang,
        );
        code_node.snippet = Some(text);
        nodes.push(code_node);
        edges.push(CodeEdge::new(file_id.to_string(), node_id, EdgeKind::Imports));
    }

    fn extract_export(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
        lang: Language,
    ) {
        // Handle `export { foo, bar }` and `export default ...`
        // For `export function ...` or `export class ...`, the inner declaration is visited
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            match child.kind() {
                "function_declaration" => {
                    Self::extract_function(nodes, edges, file_path, file_id, &child, source, lang);
                }
                "class_declaration" => {
                    Self::extract_class(nodes, edges, file_path, file_id, &child, source, lang);
                }
                "interface_declaration" => {
                    Self::extract_interface(nodes, edges, file_path, file_id, &child, source, lang);
                }
                "type_alias_declaration" => {
                    Self::extract_type_alias(nodes, edges, file_path, file_id, &child, source, lang);
                }
                "enum_declaration" => {
                    Self::extract_enum(nodes, edges, file_path, file_id, &child, source, lang);
                }
                "lexical_declaration" => {
                    Self::extract_lexical(nodes, edges, file_path, file_id, &child, source, lang);
                }
                "export_clause" => {
                    // `export { foo, bar }`
                    let text = Self::get_node_text(node, source);
                    let node_id = make_node_id(file_path, &format!("export::{}", node.start_position().row));
                    let mut code_node = CodeNode::new(
                        node_id.clone(),
                        "export".to_string(),
                        NodeKind::Export,
                        file_path.to_path_buf(),
                        LineRange {
                            start: node.start_position().row + 1,
                            end: node.end_position().row + 1,
                        },
                        lang,
                    );
                    code_node.snippet = Some(text);
                    nodes.push(code_node);
                    edges.push(CodeEdge::new(file_id.to_string(), node_id, EdgeKind::Exports));
                }
                _ => {}
            }
        }
    }

    fn extract_lexical(
        nodes: &mut Vec<CodeNode>,
        edges: &mut Vec<CodeEdge>,
        file_path: &Path,
        file_id: &str,
        node: &tree_sitter::Node<'_>,
        source: &[u8],
        lang: Language,
    ) {
        let text = Self::get_node_text(node, source);
        let is_const = text.starts_with("const");
        let kind = if is_const { NodeKind::Constant } else { NodeKind::Variable };

        // Find variable declarators
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "variable_declarator" {
                if let Some(name) = Self::get_name_from_child(&child, source) {
                    let node_id = make_node_id(file_path, &name);

                    // Check if it's an arrow function
                    let mut inner_cursor = child.walk();
                    let mut actual_kind = kind;
                    for inner in child.children(&mut inner_cursor) {
                        if inner.kind() == "arrow_function" || inner.kind() == "function" {
                            actual_kind = NodeKind::Function;
                        }
                    }

                    let exported = Self::has_export_keyword(node, source);
                    let visibility = if exported { Some("export".to_string()) } else { None };

                    let mut code_node = CodeNode::new(
                        node_id.clone(),
                        name,
                        actual_kind,
                        file_path.to_path_buf(),
                        LineRange {
                            start: child.start_position().row + 1,
                            end: child.end_position().row + 1,
                        },
                        lang,
                    );
                    code_node.visibility = visibility;
                    nodes.push(code_node);
                    edges.push(CodeEdge::new(file_id.to_string(), node_id, EdgeKind::Contains));
                }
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
                "function_declaration" => {
                    return Self::get_name_from_child(&parent, source);
                }
                "method_definition" => {
                    return Self::get_name_from_child(&parent, source);
                }
                "variable_declarator" => {
                    // Arrow function assigned to variable: const foo = () => {}
                    return Self::get_name_from_child(&parent, source);
                }
                _ => {}
            }
            current = parent.parent();
        }
        None
    }
}

impl LanguageParser for TypeScriptParser {
    fn parse(&self, file_path: &Path, source: &str) -> Result<ParseResult> {
        let tree = Self::parse_tree(file_path, source)?;
        let (nodes, edges) = Self::extract_nodes_and_edges(file_path, source, &tree);
        let lang = Self::detect_language(file_path);

        Ok(ParseResult {
            file_path: file_path.to_path_buf(),
            language: lang,
            nodes,
            edges,
        })
    }

    fn language(&self) -> Language {
        Language::TypeScript
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_ts(source: &str) -> ParseResult {
        let parser = TypeScriptParser::new().unwrap();
        parser.parse(Path::new("test.ts"), source).unwrap()
    }

    fn parse_js(source: &str) -> ParseResult {
        let parser = TypeScriptParser::new().unwrap();
        parser.parse(Path::new("test.js"), source).unwrap()
    }

    #[test]
    fn test_parse_ts_function() {
        let result = parse_ts("function greet(name: string): void {}");
        let funcs: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Function).collect();
        assert_eq!(funcs.len(), 1);
        assert_eq!(funcs[0].name, "greet");
    }

    #[test]
    fn test_parse_ts_class() {
        let source = "class Animal { speak() {} }";
        let result = parse_ts(source);
        let classes: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Class).collect();
        assert_eq!(classes.len(), 1);
        assert_eq!(classes[0].name, "Animal");

        let methods: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Method).collect();
        assert_eq!(methods.len(), 1);
    }

    #[test]
    fn test_parse_ts_interface() {
        let source = "interface Shape { area(): number; }";
        let result = parse_ts(source);
        let ifaces: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Interface).collect();
        assert_eq!(ifaces.len(), 1);
        assert_eq!(ifaces[0].name, "Shape");
    }

    #[test]
    fn test_parse_ts_enum() {
        let source = "enum Direction { Up, Down, Left, Right }";
        let result = parse_ts(source);
        let enums: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Enum).collect();
        assert_eq!(enums.len(), 1);
        assert_eq!(enums[0].name, "Direction");
    }

    #[test]
    fn test_parse_ts_type_alias() {
        let source = "type ID = string | number;";
        let result = parse_ts(source);
        let aliases: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::TypeAlias).collect();
        assert_eq!(aliases.len(), 1);
        assert_eq!(aliases[0].name, "ID");
    }

    #[test]
    fn test_parse_ts_import() {
        let source = "import { foo } from './bar';";
        let result = parse_ts(source);
        let imports: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Import).collect();
        assert_eq!(imports.len(), 1);
    }

    #[test]
    fn test_parse_ts_const() {
        let source = "const MAX = 100;";
        let result = parse_ts(source);
        let consts: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Constant).collect();
        assert_eq!(consts.len(), 1);
        assert_eq!(consts[0].name, "MAX");
    }

    #[test]
    fn test_parse_ts_arrow_function() {
        let source = "const add = (a: number, b: number) => a + b;";
        let result = parse_ts(source);
        let funcs: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Function).collect();
        assert_eq!(funcs.len(), 1);
        assert_eq!(funcs[0].name, "add");
    }

    #[test]
    fn test_parse_ts_export_function() {
        let source = "export function hello() {}";
        let result = parse_ts(source);
        let funcs: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Function).collect();
        assert_eq!(funcs.len(), 1);
        assert_eq!(funcs[0].name, "hello");
    }

    #[test]
    fn test_parse_ts_class_extends() {
        let source = "class Dog extends Animal { bark() {} }";
        let result = parse_ts(source);
        let extends: Vec<_> = result.edges.iter().filter(|e| e.kind == EdgeKind::Extends).collect();
        assert_eq!(extends.len(), 1);
    }

    #[test]
    fn test_parse_js_file() {
        let source = "function hello() { console.log('hi'); }";
        let result = parse_js(source);
        assert_eq!(result.language, Language::JavaScript);
        let funcs: Vec<_> = result.nodes.iter().filter(|n| n.kind == NodeKind::Function).collect();
        assert_eq!(funcs.len(), 1);
    }

    #[test]
    fn test_parse_complex_ts() {
        let source = r#"
import { EventEmitter } from 'events';
import * as fs from 'fs';

export interface Config {
    name: string;
    debug: boolean;
}

export type Result<T> = { ok: true; value: T } | { ok: false; error: Error };

export class Server extends EventEmitter {
    private port: number;

    constructor(port: number) {
        super();
        this.port = port;
    }

    start(): void {}
    stop(): void {}
}

export const DEFAULT_PORT = 8080;

export function createServer(config: Config): Server {
    return new Server(config.name === 'dev' ? 3000 : DEFAULT_PORT);
}
"#;
        let result = parse_ts(source);

        assert_eq!(result.nodes.iter().filter(|n| n.kind == NodeKind::Import).count(), 2);
        assert_eq!(result.nodes.iter().filter(|n| n.kind == NodeKind::Interface).count(), 1);
        assert_eq!(result.nodes.iter().filter(|n| n.kind == NodeKind::TypeAlias).count(), 1);
        assert_eq!(result.nodes.iter().filter(|n| n.kind == NodeKind::Class).count(), 1);
        assert!(result.nodes.iter().filter(|n| n.kind == NodeKind::Method).count() >= 2);
        assert!(result.nodes.iter().filter(|n| n.kind == NodeKind::Function).count() >= 1);
    }
}
