//! AST inicial: declarações tipadas independentes da representação C do parser.
use crate::{expression::Expression, syntax::Span};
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
    Resource,
    EntryPoint,
}

/// Strings próprias permitem descartar a árvore CST após a conversão.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Declaration {
    pub kind: DeclarationKind,
    pub name: Option<String>,
    pub exported: bool,
    pub expression: Option<Expression>,
    pub bindings: Vec<StateBinding>,
    pub function: Option<FunctionBody>,
    pub span: Span,
}

/// A assinatura possui strings próprias; nenhum empréstimo da CST sobrevive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Parameter {
    pub name: String,
    pub type_name: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FunctionBody {
    pub parameters: Vec<Parameter>,
    pub return_type: Option<String>,
    pub result: Option<Expression>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StateBinding {
    pub name: String,
    pub span: Span,
    pub expression: Expression,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
        "resource_declaration" => DeclarationKind::Resource,
        "entry_point" => DeclarationKind::EntryPoint,
        _ => return None,
    };
    let span = Span {
        start: node.start_byte(),
        end: node.end_byte(),
    };
    let name_node = node.child_by_field_name("name").or_else(|| {
        if kind == DeclarationKind::EntryPoint {
            let mut cursor = node.walk();
            let result = node
                .named_children(&mut cursor)
                .find(|n| n.kind() == "identifier");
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
    let exported = node
        .children(&mut cursor)
        .any(|child| child.kind() == "export");
    // O último filho sem comentário contém a expressão da derivação.
    let expression = if kind == DeclarationKind::Derive {
        let mut cursor = node.walk();
        let value = node
            .named_children(&mut cursor)
            .filter(|n| n.kind() != "comment")
            .last()?;
        Some(Expression::lower(value, source)?)
    } else {
        None
    };
    let mut bindings = Vec::new();
    if matches!(kind, DeclarationKind::State | DeclarationKind::Resource) {
        let mut cursor = node.walk();
        for binding in node
            .named_children(&mut cursor)
            .filter(|n| n.kind() == "state_binding")
        {
            let name = binding
                .child_by_field_name("name")?
                .utf8_text(source.as_bytes())
                .ok()?
                .to_owned();
            let mut children = binding.walk();
            let value = binding
                .named_children(&mut children)
                .filter(|n| n.kind() != "comment")
                .last()?;
            bindings.push(StateBinding {
                name,
                span: Span {
                    start: binding.start_byte(),
                    end: binding.end_byte(),
                },
                expression: Expression::lower(value, source)?,
            });
        }
    }
    let function = if kind == DeclarationKind::Function {
        let mut parameters = Vec::new();
        let mut return_type = None;
        let mut result = None;
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            match child.kind() {
                "parameters" => {
                    let mut cursor = child.walk();
                    for param in child
                        .named_children(&mut cursor)
                        .filter(|n| n.kind() == "parameter")
                    {
                        parameters.push(Parameter {
                            name: param
                                .child_by_field_name("name")?
                                .utf8_text(source.as_bytes())
                                .ok()?
                                .to_owned(),
                            type_name: param
                                .child_by_field_name("type")?
                                .utf8_text(source.as_bytes())
                                .ok()?
                                .to_owned(),
                            span: Span {
                                start: param.start_byte(),
                                end: param.end_byte(),
                            },
                        });
                    }
                }
                "identifier" if Some(child) != name_node => {
                    return_type = Some(child.utf8_text(source.as_bytes()).ok()?.to_owned());
                }
                "function_body" => {
                    let mut cursor = child.walk();
                    if let Some(value) = child
                        .named_children(&mut cursor)
                        .find(|n| n.kind() != "comment")
                    {
                        result = Some(Expression::lower(value, source)?);
                    };
                }
                _ => {}
            }
        }
        Some(FunctionBody {
            parameters,
            return_type,
            result,
        })
    } else {
        None
    };
    Some(Declaration {
        kind,
        name,
        exported,
        span,
        expression,
        bindings,
        function,
    })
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
        let function = program.declarations[0].function.as_ref().unwrap();
        assert_eq!(function.parameters.len(), 2);
        assert_eq!(function.return_type.as_deref(), Some("int"));
        assert!(function.result.is_some());
    }

    #[test]
    fn lowers_resource_without_executing_command() {
        let source = "#resource logs { command = [\"journalctl\", \"-f\"]; format = \"ndjson\"; retain = 100; queue = 32 }";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = Program::lower(&tree, source).unwrap();
        let resource = &program.declarations[0];
        assert_eq!(resource.kind, DeclarationKind::Resource);
        assert_eq!(resource.name.as_deref(), Some("logs"));
        assert_eq!(resource.bindings.len(), 4);
    }

    #[test]
    fn rejects_invalid_syntax() {
        let source = "#derive count =";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        assert!(Program::lower(&tree, source).is_none());
    }
}
