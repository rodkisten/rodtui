//! Configuração declarativa: valida literais sem executar processos.
use crate::{
    ast::{Declaration, DeclarationKind},
    diagnostic::{Diagnostic, Severity},
    expression::ExpressionKind,
    syntax::Span,
};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceFormat {
    Ndjson,
    Csv,
    Tsv,
    Text,
}

impl ResourceFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ndjson => "ndjson",
            Self::Csv => "csv",
            Self::Tsv => "tsv",
            Self::Text => "text",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceConfig {
    pub name: String,
    pub command: Vec<String>,
    pub format: ResourceFormat,
    pub retain: usize,
    pub queue: usize,
}

fn error(span: Span, message: String) -> Diagnostic {
    Diagnostic {
        code: "E0210".into(),
        severity: Severity::Error,
        message,
        span,
        suggestion: None,
    }
}

impl ResourceConfig {
    /// Única fonte das regras e dos defaults, compartilhada com a análise semântica.
    pub fn lower(declaration: &Declaration) -> Result<Self, Vec<Diagnostic>> {
        if declaration.kind != DeclarationKind::Resource {
            return Err(vec![error(
                declaration.span,
                "Expected resource declaration".into(),
            )]);
        }
        let mut config = Self {
            name: declaration.name.clone().unwrap_or_default(),
            command: Vec::new(),
            format: ResourceFormat::Ndjson,
            retain: 100,
            queue: 32,
        };
        let mut seen = BTreeSet::new();
        let mut diagnostics = Vec::new();
        for binding in &declaration.bindings {
            let valid = seen.insert(binding.name.as_str())
                && match (binding.name.as_str(), &binding.expression.kind) {
                    ("command", ExpressionKind::Array(items)) => {
                        // Decodifica escapes com as mesmas regras JSON dos literais da linguagem.
                        let args: Option<Vec<String>> = items
                            .iter()
                            .map(|item| match &item.kind {
                                ExpressionKind::StringLiteral(s) => serde_json::from_str(s).ok(),
                                _ => None,
                            })
                            .collect();
                        if let Some(args) = args.filter(|args| {
                            args.first().is_some_and(|s| !s.trim().is_empty())
                                && args.iter().all(|s| !s.contains('\0'))
                        }) {
                            config.command = args;
                            true
                        } else {
                            false
                        }
                    }
                    ("format", ExpressionKind::StringLiteral(s)) => {
                        match serde_json::from_str::<String>(s).ok().as_deref() {
                            Some("ndjson") => {
                                config.format = ResourceFormat::Ndjson;
                                true
                            }
                            Some("csv") => {
                                config.format = ResourceFormat::Csv;
                                true
                            }
                            Some("tsv") => {
                                config.format = ResourceFormat::Tsv;
                                true
                            }
                            Some("text") => {
                                config.format = ResourceFormat::Text;
                                true
                            }
                            _ => false,
                        }
                    }
                    ("retain" | "queue", ExpressionKind::Integer(n))
                        if (1..=10_000).contains(n) =>
                    {
                        if binding.name == "retain" {
                            config.retain = *n as usize;
                        } else {
                            config.queue = *n as usize;
                        }
                        true
                    }
                    _ => false,
                };
            if !valid {
                diagnostics.push(error(
                    binding.span,
                    format!("Invalid or duplicate resource property {}", binding.name),
                ));
            }
        }
        if !seen.contains("command") {
            diagnostics.push(error(declaration.span, "Resource requires command".into()));
        }
        if diagnostics.is_empty() {
            Ok(config)
        } else {
            Err(diagnostics)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ast::Program, parser::RodParser};

    #[test]
    fn defaults_and_literal_arguments() {
        let source = r#"#resource logs { command = ["echo", "hello world"] }"#;
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = Program::lower(&tree, source).unwrap();
        let config = ResourceConfig::lower(&program.declarations[0]).unwrap();
        assert_eq!(
            config.command,
            vec!["echo".to_owned(), "hello world".to_owned()]
        );
        assert_eq!(config.format, ResourceFormat::Ndjson);
        assert_eq!((config.retain, config.queue), (100, 32));
    }
}
