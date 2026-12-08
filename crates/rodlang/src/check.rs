//! Converte erros recuperáveis do Tree-sitter em diagnósticos da RodLang.

use crate::{
    diagnostic::{suggest, Diagnostic, Severity},
    syntax::Span,
};
use tree_sitter::{Node, Tree};

const DIRECTIVES: &[&str] = &["#layout", "#main", "#state", "#derive", "#resource"];

/// A árvore e o texto são emprestados. Os diagnósticos retornados possuem
/// suas mensagens e offsets, portanto podem sobreviver à árvore original.
pub fn syntax_diagnostics(tree: &Tree, source: &str) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    // A pilha explícita evita recursão Rust em árvores muito profundas.
    let mut pending = vec![tree.root_node()];
    while let Some(node) = pending.pop() {
        if node.is_error() || node.is_missing() {
            diagnostics.push(from_node(node, source));
        }

        // Nós ERROR podem conter outros erros recuperáveis. Visitamos
        // somente subárvores marcadas pelo parser como problemáticas.
        let mut cursor = node.walk();
        pending.extend(
            node.children(&mut cursor)
                .filter(|child| child.has_error() || child.is_missing()),
        );
    }

    diagnostics.sort_by_key(|diagnostic| (diagnostic.span.start, diagnostic.span.end));
    diagnostics.dedup();
    diagnostics
}

fn from_node(node: Node<'_>, source: &str) -> Diagnostic {
    let span = Span {
        start: node.start_byte(),
        end: node.end_byte(),
    };
    if node.is_missing() {
        return Diagnostic {
            code: "E0102".into(),
            severity: Severity::Error,
            message: format!("Expected {}", node.kind()),
            span,
            suggestion: None,
        };
    }

    // Só sugerimos diretivas quando o trecho começa com #. Não tentamos
    // adivinhar nomes de variáveis ou executar código durante a análise.
    let token = span.slice(source).unwrap_or_default().trim_start();
    let directive: String = token
        .chars()
        .take_while(|ch| *ch == '#' || ch.is_ascii_alphabetic() || *ch == '_')
        .collect();
    if directive.starts_with('#') && !DIRECTIVES.contains(&directive.as_str()) {
        if let Some(candidate) = suggest(&directive, DIRECTIVES) {
            let start = span.start + span.slice(source).unwrap_or_default().len() - token.len();
            return Diagnostic {
                code: "E0104".into(),
                severity: Severity::Error,
                message: format!("Unknown directive {directive}"),
                span: Span {
                    start,
                    end: start + directive.len(),
                },
                suggestion: Some(format!("Did you mean {candidate}?")),
            };
        }
    }
    Diagnostic {
        code: "E0101".into(),
        severity: Severity::Error,
        message: "Unexpected syntax".into(),
        span,
        suggestion: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::RodParser;

    #[test]
    fn valid_source_has_no_diagnostics() {
        let source = "#derive count = 42";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        assert!(syntax_diagnostics(&tree, source).is_empty());
    }

    #[test]
    fn invalid_source_has_diagnostics() {
        let source = "#derive count =";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let diagnostics = syntax_diagnostics(&tree, source);
        assert!(!diagnostics.is_empty());
        assert!(diagnostics.iter().all(|d| d.span.slice(source).is_some()));
    }

    #[test]
    fn renders_unicode_diagnostic() {
        let source = "🎪 bad";
        let diagnostic = Diagnostic {
            code: "E0101".into(),
            severity: Severity::Error,
            message: "Unexpected syntax".into(),
            span: Span { start: 5, end: 8 },
            suggestion: Some("Try another expression".into()),
        };
        let mut output = Vec::new();
        crate::diagnostic::render(&diagnostic, "demo.rod", source, &mut output, false).unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(output.contains("E0101"));
        assert!(output.contains("Try another expression"));
    }
}
