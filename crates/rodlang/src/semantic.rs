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
        if declaration.kind == DeclarationKind::Resource { continue; }
        for binding in &declaration.bindings {
            register(&mut symbols, &mut diagnostics, &binding.name, DeclarationKind::State, binding.span);
        }
    }
    // A segunda passagem resolve referências sem executar expressões.
    for declaration in &program.declarations {
        if declaration.kind == DeclarationKind::Resource {
            // As propriedades são locais e aceitam apenas configuração literal.
            let mut seen = std::collections::BTreeSet::new();
            for binding in &declaration.bindings {
                let valid = seen.insert(binding.name.as_str()) && match (binding.name.as_str(), &binding.expression.kind) {
                    ("command", ExpressionKind::Array(items)) => !items.is_empty() && items.iter().all(|item| matches!(&item.kind, ExpressionKind::StringLiteral(_))),
                    ("format", ExpressionKind::StringLiteral(s)) => matches!(s.as_str(), "\"ndjson\"" | "\"csv\"" | "\"tsv\"" | "\"text\""),
                    ("retain" | "queue", ExpressionKind::Integer(n)) => (1..=10_000).contains(n),
                    _ => false,
                };
                if !valid {
                    diagnostics.push(Diagnostic { code: "E0210".into(), severity: Severity::Error, message: format!("Invalid or duplicate resource property {}", binding.name), span: binding.span, suggestion: None });
                }
            }
            if !seen.contains("command") {
                diagnostics.push(Diagnostic { code: "E0210".into(), severity: Severity::Error, message: "Resource requires command".into(), span: declaration.span, suggestion: None });
            }
            continue;
        }
        if let Some(function) = &declaration.function {
            // Parâmetros pertencem ao escopo local; funções podem chamar outras funções.
            let locals: Vec<&str> = function.parameters.iter().map(|p| p.name.as_str()).collect();
            if let Some(expression) = &function.result {
                resolve(expression, &symbols, Some(&locals), &mut diagnostics);
            }
        }
        if let Some(expression) = &declaration.expression {
            resolve(expression, &symbols, None, &mut diagnostics);
        }
        for binding in &declaration.bindings {
            resolve(&binding.expression, &symbols, None, &mut diagnostics);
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
    if crate::scalar::arity(name).is_some() || crate::collection::keyed(name) || crate::collection::arity(name).is_some() || crate::codec::NAMES.contains(&name) || matches!(name, "jq" | "jq_all" | "filter" | "map") {
        diagnostics.push(Diagnostic { code: "E0201".into(), severity: Severity::Error, message: format!("Reserved builtin {name}"), span, suggestion: None });
        return;
    }
    match symbols.entry(name) {
        std::collections::btree_map::Entry::Vacant(entry) => { entry.insert(kind); }
        std::collections::btree_map::Entry::Occupied(_) => diagnostics.push(Diagnostic {
            code: "E0201".into(), severity: Severity::Error,
            message: format!("Duplicate declaration {name}"), span, suggestion: None,
        }),
    }
}

fn resolve(expression: &Expression, symbols: &BTreeMap<&str, DeclarationKind>, locals: Option<&[&str]>, diagnostics: &mut Vec<Diagnostic>) {
    match &expression.kind {
        ExpressionKind::Identifier(name) | ExpressionKind::Reference(name) if locals.is_some() => {
            let candidates = locals.unwrap_or_default();
            if !candidates.contains(&name.as_str()) {
                diagnostics.push(Diagnostic { code: "E0205".into(), severity: Severity::Error,
                    message: format!("Unknown local {name}"), span: expression.span,
                    suggestion: suggest(name, candidates).map(|candidate| format!("Did you mean {candidate}?")) });
            }
        }
        ExpressionKind::Reference(name) | ExpressionKind::Identifier(name) => {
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
        ExpressionKind::Array(items) => { for item in items { resolve(item, symbols, locals, diagnostics); } }
        ExpressionKind::Object(pairs) => { for (_, item) in pairs { resolve(item, symbols, locals, diagnostics); } }
        ExpressionKind::Index { target, index } => { resolve(target, symbols, locals, diagnostics); resolve(index, symbols, locals, diagnostics); }
        ExpressionKind::Member { target, .. } => resolve(target, symbols, locals, diagnostics),
        ExpressionKind::Call { name, arguments } => {
            if crate::scalar::arity(name).is_none() && !crate::collection::keyed(name) && crate::collection::arity(name).is_none() && !matches!(name.as_str(), "jq" | "jq_all" | "filter" | "map") && !crate::codec::NAMES.contains(&name.as_str()) && symbols.get(name.as_str()) != Some(&DeclarationKind::Function) {
                diagnostics.push(Diagnostic { code: "E0204".into(), severity: Severity::Error, message: format!("Unknown function {name}"), span: expression.span, suggestion: None });
            }
            for arg in arguments { resolve(arg, symbols, locals, diagnostics); }
        }
        ExpressionKind::Binary { left, right, .. } => {
            resolve(left, symbols, locals, diagnostics);
            resolve(right, symbols, locals, diagnostics);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::RodParser;

    #[test]
    fn resource_properties_are_local_and_validated() {
        let source = "#resource a { command = [\"echo\"]; retain = 2 }\n#resource b { command = [\"echo\"]; retain = 3 }\n#state { retain = 1 }";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = Program::lower(&tree, source).unwrap();
        assert!(analyze(&program).is_empty());
        let source = "#resource a { command = []; retain = 0; queue = 2; queue = 3; typo = 1 }";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = Program::lower(&tree, source).unwrap();
        assert_eq!(analyze(&program).iter().filter(|d| d.code == "E0210").count(), 4);
    }

    #[test]
    fn rejects_global_capture_and_unknown_local() {
        let source = "#state { count = 1 }\nfn f(amount: int) -> int { return amuont + $count }";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = Program::lower(&tree, source).unwrap();
        let errors = analyze(&program);
        assert_eq!(errors.iter().filter(|d| d.code == "E0205").count(), 2);
    }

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
