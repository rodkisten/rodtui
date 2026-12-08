//! Expressões tipadas da gramática Genesis.
use crate::syntax::Span;
use serde::{Deserialize, Serialize};
use tree_sitter::Node;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Expression {
    pub span: Span,
    pub kind: ExpressionKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ExpressionKind {
    Integer(i64),
    Float(f64),
    // Preservamos o literal original até definir a semântica de escapes.
    StringLiteral(String),
    Boolean(bool),
    Null,
    Identifier(String),
    Reference(String),
    RecordField(String),
    Array(Vec<Expression>),
    Object(Vec<(String, Expression)>),
    Index {
        target: Box<Expression>,
        index: Box<Expression>,
    },
    Member {
        target: Box<Expression>,
        member: String,
    },
    Call {
        name: String,
        arguments: Vec<Expression>,
    },
    Binary {
        operator: BinaryOperator,
        // Box armazena os filhos no heap: sem essa indireção, o enum
        // recursivo teria tamanho infinito em tempo de compilação.
        left: Box<Expression>,
        right: Box<Expression>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BinaryOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    And,
    Or,
}

impl Expression {
    /// Converte um nó de expressão, sem executar ou resolver referências.
    /// O limite de profundidade protege esta primeira implementação recursiva.
    pub fn lower(node: Node<'_>, source: &str) -> Option<Self> {
        lower(node, source, 0)
    }
}

fn lower(node: Node<'_>, source: &str, depth: usize) -> Option<Expression> {
    if depth >= 128 || node.has_error() {
        return None;
    }
    let span = Span {
        start: node.start_byte(),
        end: node.end_byte(),
    };
    let text = span.slice(source)?;
    let kind = match node.kind() {
        "number" if text.contains('.') => {
            let value: f64 = text.parse().ok()?;
            if !value.is_finite() {
                return None;
            }
            ExpressionKind::Float(value)
        }
        "number" => ExpressionKind::Integer(text.parse().ok()?),
        "string" => ExpressionKind::StringLiteral(text.to_owned()),
        "boolean" => ExpressionKind::Boolean(text == "true"),
        "null_value" => ExpressionKind::Null,
        "identifier" => ExpressionKind::Identifier(text.to_owned()),
        "reference" => {
            let mut cursor = node.walk();
            let name = node
                .named_children(&mut cursor)
                .find(|n| n.kind() == "identifier")?;
            ExpressionKind::Reference(name.utf8_text(source.as_bytes()).ok()?.to_owned())
        }
        "array_expression" => {
            let mut cursor = node.walk();
            ExpressionKind::Array(
                node.named_children(&mut cursor)
                    .filter(|n| n.kind() != "comment")
                    .map(|n| lower(n, source, depth + 1))
                    .collect::<Option<Vec<_>>>()?,
            )
        }
        "object_expression" => {
            let mut cursor = node.walk();
            let mut pairs = Vec::new();
            for pair in node
                .named_children(&mut cursor)
                .filter(|n| n.kind() == "object_pair")
            {
                let key = pair.child_by_field_name("key")?;
                let raw = key.utf8_text(source.as_bytes()).ok()?;
                let key = if key.kind() == "string" {
                    serde_json::from_str(raw).ok()?
                } else {
                    raw.to_owned()
                };
                pairs.push((
                    key,
                    lower(pair.child_by_field_name("value")?, source, depth + 1)?,
                ));
            }
            ExpressionKind::Object(pairs)
        }
        "index_expression" => ExpressionKind::Index {
            target: Box::new(lower(
                node.child_by_field_name("target")?,
                source,
                depth + 1,
            )?),
            index: Box::new(lower(
                node.child_by_field_name("index")?,
                source,
                depth + 1,
            )?),
        },
        "record_expression" => ExpressionKind::RecordField(
            node.child_by_field_name("member")
                .and_then(|n| n.utf8_text(source.as_bytes()).ok())
                .unwrap_or("")
                .to_owned(),
        ),
        "member_expression" => ExpressionKind::Member {
            target: Box::new(lower(
                node.child_by_field_name("target")?,
                source,
                depth + 1,
            )?),
            member: node
                .child_by_field_name("member")?
                .utf8_text(source.as_bytes())
                .ok()?
                .to_owned(),
        },
        "pipeline_expression" => {
            // Desugaring: x |> f(y) equivale a f(x, y).
            // Reutilizamos a resolução de nomes, tipos e dependências
            // de Call, sem duplicar a lógica no avaliador.
            let input = lower(node.child_by_field_name("input")?, source, depth + 1)?;
            let stage = lower(node.child_by_field_name("stage")?, source, depth + 1)?;
            let ExpressionKind::Call {
                name,
                mut arguments,
            } = stage.kind
            else {
                return None;
            };
            arguments.insert(0, input);
            ExpressionKind::Call { name, arguments }
        }
        "call_expression" => {
            let name = node.child_by_field_name("name")?;
            let mut cursor = node.walk();
            let arguments = node
                .named_children(&mut cursor)
                .filter(|n| *n != name && n.kind() != "comment")
                .map(|n| lower(n, source, depth + 1))
                .collect::<Option<Vec<_>>>()?;
            ExpressionKind::Call {
                name: name.utf8_text(source.as_bytes()).ok()?.to_owned(),
                arguments,
            }
        }
        "binary_expression" => {
            // A gramática já resolveu a precedência. Basta preservar
            // a ordem dos filhos e mapear o token para um enum Rust.
            let mut cursor = node.walk();
            let children: Vec<_> = node
                .children(&mut cursor)
                .filter(|n| n.kind() != "comment")
                .collect();
            let [left, operator, right] = children.as_slice() else {
                return None;
            };
            let operator = match operator.kind() {
                "+" => BinaryOperator::Add,
                "-" => BinaryOperator::Subtract,
                "*" => BinaryOperator::Multiply,
                "/" => BinaryOperator::Divide,
                "==" => BinaryOperator::Equal,
                "!=" => BinaryOperator::NotEqual,
                "<" => BinaryOperator::Less,
                "<=" => BinaryOperator::LessEqual,
                ">" => BinaryOperator::Greater,
                ">=" => BinaryOperator::GreaterEqual,
                "&&" => BinaryOperator::And,
                "||" => BinaryOperator::Or,
                _ => return None,
            };
            ExpressionKind::Binary {
                operator,
                left: Box::new(lower(*left, source, depth + 1)?),
                right: Box::new(lower(*right, source, depth + 1)?),
            }
        }
        _ => return None,
    };
    Some(Expression { span, kind })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::RodParser;

    #[test]
    fn lowers_pipeline_to_nested_calls() {
        let source = "#derive result = [1, 2]\n  |> jq(\"map(. * 2)\")\n  |> json_stringify()";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = crate::ast::Program::lower(&tree, source).unwrap();
        let values = crate::eval::evaluate_globals(&program).unwrap();
        assert_eq!(values["result"], crate::eval::Value::String("[2,4]".into()));
    }

    #[test]
    fn negative_literals_and_subtraction() {
        use crate::eval::Value;
        let source = "#derive descending = range(5, -1, -2)\n#derive subtraction = 5-2\n#derive negative = 5--2\n#derive decimal = -2.5";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = crate::ast::Program::lower(&tree, source).unwrap();
        let values = crate::eval::evaluate_globals(&program).unwrap();
        assert_eq!(
            values["descending"],
            Value::Array(vec![Value::Int(5), Value::Int(3), Value::Int(1)])
        );
        assert_eq!(values["subtraction"], Value::Int(3));
        assert_eq!(values["negative"], Value::Int(7));
        assert_eq!(values["decimal"], Value::Float(-2.5));
    }

    #[test]
    fn preserves_operator_precedence() {
        let source = "#derive total = 1 + 2 * 3";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let node = tree
            .root_node()
            .named_child(0)
            .unwrap()
            .named_child(0)
            .unwrap()
            .named_child(1)
            .unwrap();
        let expression = Expression::lower(node, source).unwrap();
        let ExpressionKind::Binary {
            operator, right, ..
        } = expression.kind
        else {
            panic!("expected binary expression");
        };
        assert_eq!(operator, BinaryOperator::Add);
        assert!(matches!(
            right.kind,
            ExpressionKind::Binary {
                operator: BinaryOperator::Multiply,
                ..
            }
        ));
    }
}
