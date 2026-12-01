//! AST inicial: declarações tipadas independentes da representação C do parser.
use crate::syntax::Span;
use serde::{Deserialize, Serialize};
use tree_sitter::{Node, Tree};

/// O enum representa somente categorias reconhecidas pela gramática Genesis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeclarationKind {
    Function,
    Layout,
    State,
    Derive,
    EntryPoint,
}

/// Strings próprias permitem descartar a árvore CST após a conversão.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Declaration {
    pub kind: DeclarationKind,
    pub name: Option<String>,
    pub exported: bool,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Program {
    pub declarations: Vec<Declaration>,
}

impl Program {
    /// Não produz uma AST aparentemente válida a partir de sintaxe inválida.
    /// O chamador deve consultar syntax_diagnostics para explicar a falha.
    pub fn lower(tree: &Tree, source: &str) -> Option<Self> {
        let root = tree.root_node();
        if root.has_error() || root.end_byte() != source.len() {
            return None;
        }
        let mut declarations = Vec::new();
        let mut cursor = root.walk();
        for child in root.named_children(&mut cursor) {
            // A regra declaration é um invólucro da gramática, não um
            // conceito semântico. Removemos esse nível durante o lowering.
            let node = if child.kind() == "declaration" {
                child.named_child(0)?
            } else {
                child
            };
            if node.kind() == "comment" {
                continue;
            }
            declarations.push(lower_declaration(node, source)?);
        }
        Some(Self { declarations })
    }
}

fn lower_declaration(node: Node<'_>, source: &str) -> Option<Declaration> {
    let kind = match node.kind() {
        "function_declaration" => DeclarationKind::Function,
        "layout_declaration" => DeclarationKind::Layout,
        "state_declaration" => DeclarationKind::State,
        "derive_declaration" => DeclarationKind::Derive,
        "entry_point" => DeclarationKind::EntryPoint,
        _ => return None,
    };
    let span = Span { start: node.start_byte(), end: node.end_byte() };
    let name_node = node.child_by_field_name("name").or_else(|| {
        if kind == DeclarationKind::EntryPoint {
            let mut cursor = node.walk();
            let result = node.named_children(&mut cursor).find(|n| n.kind() == "identifier");
            result
        } else {
            None
        }
    });
    let name = match name_node {
        Some(name) => Some(name.utf8_text(source.as_bytes()).ok()?.to_owned()),
        None => None,
    };
    // Tokens anônimos também fazem parte da CST; export é um deles.
    let mut cursor = node.walk();
    let exported = node.children(&mut cursor).any(|child| child.kind() == "export");
    Some(Declaration { kind, name, exported, span })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::RodParser;

    #[test]
    fn lowers_exported_function() {
        let source = "export fn sum(a: int, b: int) -> int { return a + b }";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = Program::lower(&tree, source).unwrap();
        assert_eq!(program.declarations[0].kind, DeclarationKind::Function);
        assert_eq!(program.declarations[0].name.as_deref(), Some("sum"));
        assert!(program.declarations[0].exported);
    }

    #[test]
    fn rejects_invalid_syntax() {
        let source = "#derive count =";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        assert!(Program::lower(&tree, source).is_none());
    }
}
