//! Grafo de dependências reativas, sem avaliação de valores.
use crate::{
    ast::Program,
    diagnostic::{Diagnostic, Severity},
    expression::ExpressionKind,
    syntax::Span,
};
use petgraph::{algo::kosaraju_scc, graph::DiGraph};
use std::collections::BTreeMap;

/// Cada componente fortemente conectado com mais de um nó é um ciclo.
/// Um nó isolado também é circular quando possui uma aresta para si mesmo.
pub fn cycles(program: &Program) -> Vec<Diagnostic> {
    let mut graph = DiGraph::<(&str, Span), ()>::new();
    let mut nodes = BTreeMap::new();
    let mut expressions = Vec::new();
    for declaration in &program.declarations {
        // Configuração de recursos não é estado global.
        if declaration.kind == crate::ast::DeclarationKind::Resource {
            continue;
        }
        if let (Some(name), Some(expression)) = (&declaration.name, &declaration.expression) {
            expressions.push((name.as_str(), declaration.span, expression));
        }
        for binding in &declaration.bindings {
            expressions.push((binding.name.as_str(), binding.span, &binding.expression));
        }
    }
    // Registramos os índices antes de criar arestas para permitir referências futuras.
    for &(name, span, _) in &expressions {
        nodes
            .entry(name)
            .or_insert_with(|| graph.add_node((name, span)));
    }
    for &(name, _, expression) in &expressions {
        let mut pending = vec![expression];
        while let Some(item) = pending.pop() {
            match &item.kind {
                ExpressionKind::Reference(target) | ExpressionKind::Identifier(target) => {
                    if let Some(&index) = nodes.get(target.as_str()) {
                        graph.update_edge(nodes[name], index, ());
                    }
                }
                ExpressionKind::Array(items) => pending.extend(items.iter()),
                ExpressionKind::Object(pairs) => pending.extend(pairs.iter().map(|(_, expr)| expr)),
                ExpressionKind::Index { target, index } => {
                    pending.push(target);
                    pending.push(index);
                }
                ExpressionKind::Member { target, .. } => pending.push(target),
                ExpressionKind::Call { arguments, .. } => pending.extend(arguments.iter()),
                ExpressionKind::Binary { left, right, .. } => {
                    pending.push(left.as_ref());
                    pending.push(right.as_ref());
                }
                _ => {}
            }
        }
    }
    let mut diagnostics = Vec::new();
    for component in kosaraju_scc(&graph) {
        if component.len() == 1 && !graph.contains_edge(component[0], component[0]) {
            continue;
        }
        let mut members: Vec<_> = component.iter().map(|&index| graph[index]).collect();
        members.sort_by_key(|(name, _)| *name);
        let names = members
            .iter()
            .map(|(name, _)| *name)
            .collect::<Vec<_>>()
            .join(", ");
        diagnostics.push(Diagnostic {
            code: "E0203".into(),
            severity: Severity::Error,
            message: format!("Circular reactive dependencies: {names}"),
            span: members[0].1,
            suggestion: Some("Break the cycle by removing a reactive dependency".into()),
        });
    }
    diagnostics.sort_by_key(|d| d.span.start);
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::RodParser;

    fn check(source: &str) -> Vec<Diagnostic> {
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        cycles(&Program::lower(&tree, source).unwrap())
    }

    #[test]
    fn detects_mutual_and_self_cycles() {
        assert_eq!(check("#derive a = $b\n#derive b = $a").len(), 1);
        assert_eq!(check("#derive a = $a").len(), 1);
    }

    #[test]
    fn accepts_acyclic_dependencies() {
        assert!(check("#state { a = 1 }\n#derive b = $a").is_empty());
    }
}
