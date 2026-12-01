//! Primeira análise semântica: nomes globais e referências reativas.
use crate::{
    ast::{DeclarationKind, Program},
    diagnostic::{suggest, Diagnostic, Severity},
    expression::{Expression, ExpressionKind},
    syntax::Span,
};
use std::collections::BTreeMap;

/// BTreeMap mantém a ordem determinística dos nomes em diagnósticos.
pub fn analyze(program: &Program) -> Vec<Diagnostic> {
    let mut symbols = BTreeMap::new();
    let mut diagnostics = Vec::new();
    // Primeiro registramos todos os símbolos, permitindo referências futuras.
    for declaration in &program.declarations {
        if declaration.kind != DeclarationKind::EntryPoint {
            if let Some(name) = &declaration.name {
                register(&mut symbols, &mut diagnostics, name, declaration.kind, declaration.span);
            }
        }
        for binding in &declaration.bindings {
            register(&mut symbols, &mut diagnostics, &binding.name, DeclarationKind::State, binding.span);
        }
    }
    // A segunda passagem resolve referências sem executar expressões.
    for declaration in &program.declarations {
        if let Some(expression) = &declaration.expression {
            resolve(expression, &symbols, &mut diagnostics);
        }
        for binding in &declaration.bindings {
            resolve(&binding.expression, &symbols, &mut diagnostics);
        }
    }
    diagnostics.sort_by_key(|d| (d.span.start, d.span.end));
    diagnostics
}

fn register<'a>(
    symbols: &mut BTreeMap<&'a str, DeclarationKind>,
    diagnostics: &mut Vec<Diagnostic>,
    name: &'a str,
    kind: DeclarationKind,
    span: Span,
) {
    // Entry evita sobrescrever a primeira declaração quando há duplicata.
    match symbols.entry(name) {
        std::collections::btree_map::Entry::Vacant(entry) => { entry.insert(kind); }
        std::collections::btree_map::Entry::Occupied(_) => diagnostics.push(Diagnostic {
            code: "E0201".into(), severity: Severity::Error,
            message: format!("Duplicate declaration {name}"), span, suggestion: None,
        }),
    }
}

fn resolve(expression: &Expression, symbols: &BTreeMap<&str, DeclarationKind>, diagnostics: &mut Vec<Diagnostic>) {
    match &expression.kind {
        ExpressionKind::Reference(name) => {
            if !matches!(symbols.get(name.as_str()), Some(DeclarationKind::State | DeclarationKind::Derive)) {
                let candidates: Vec<_> = symbols.iter().filter_map(|(&name, kind)| {
                    matches!(kind, DeclarationKind::State | DeclarationKind::Derive).then_some(name)
                }).collect();
                diagnostics.push(Diagnostic {
                    code: "E0202".into(), severity: Severity::Error,
                    message: format!("Unknown reactive reference ${name}"),
                    span: expression.span,
                    suggestion: suggest(name, &candidates).map(|candidate| format!("Did you mean ${candidate}?")),
                });
            }
        }
        ExpressionKind::Call { name, arguments } => {
            if symbols.get(name.as_str()) != Some(&DeclarationKind::Function) {
                diagnostics.push(Diagnostic { code: "E0204".into(), severity: Severity::Error, message: format!("Unknown function {name}"), span: expression.span, suggestion: None });
            }
            for arg in arguments { resolve(arg, symbols, diagnostics); }
        }
        ExpressionKind::Binary { left, right, .. } => {
            resolve(left, symbols, diagnostics);
            resolve(right, symbols, diagnostics);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::RodParser;

    #[test]
    fn resolves_state_and_reports_typo() {
        let source = "#state { count = 1 }\n#derive good = $count\n#derive bad = $coutn";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = Program::lower(&tree, source).unwrap();
        let diagnostics = analyze(&program);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code, "E0202");
        assert_eq!(diagnostics[0].suggestion.as_deref(), Some("Did you mean $count?"));
    }
}
