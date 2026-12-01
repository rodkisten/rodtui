//! Store reativa: valores derivados são recalculados apenas quando necessário.
use crate::{ast::Program, eval::{evaluate_in, evaluate_globals, EvalError, Value}, expression::{Expression, ExpressionKind}};
use std::collections::{BTreeMap, BTreeSet};
use petgraph::{algo::toposort, graph::DiGraph};

#[derive(Debug, PartialEq)]
pub enum StoreError {
    InvalidProgram,
    UnknownState,
    TypeMismatch,
    Evaluation(EvalError),
}

pub struct Store {
    program: Program,
    values: BTreeMap<String, Value>,
    states: BTreeSet<String>,
    derived: BTreeMap<String, Expression>,
    dependents: BTreeMap<String, BTreeSet<String>>,
    order: Vec<String>,
}

impl Store {
    pub fn new(program: &Program) -> Result<Self, StoreError> {
        // Validamos antes de construir o grafo para não aceitar nomes duplicados.
        if !crate::semantic::analyze(program).is_empty()
            || !crate::dependency::cycles(program).is_empty()
            || !crate::types::analyze(program).is_empty() {
            return Err(StoreError::InvalidProgram);
        }
        let values = evaluate_globals(program).map_err(StoreError::Evaluation)?;
        let mut states = BTreeSet::new();
        let mut derived = BTreeMap::new();
        for declaration in &program.declarations {
            for binding in &declaration.bindings {
                states.insert(binding.name.clone());
            }
            if let (Some(name), Some(expression)) = (&declaration.name, &declaration.expression) {
                derived.insert(name.clone(), expression.clone());
            }
        }
        let mut graph = DiGraph::<String, ()>::new();
        let nodes: BTreeMap<_, _> = values.keys().map(|name| (name.clone(), graph.add_node(name.clone()))).collect();
        let mut dependents = BTreeMap::<String, BTreeSet<String>>::new();
        for (name, expression) in &derived {
            let mut pending = vec![expression];
            while let Some(expression) = pending.pop() {
                match &expression.kind {
                    ExpressionKind::Reference(reference) | ExpressionKind::Identifier(reference) => {
                        let from = nodes.get(reference).ok_or(StoreError::InvalidProgram)?;
                        graph.update_edge(*from, nodes[name], ());
                        dependents.entry(reference.clone()).or_default().insert(name.clone());
                    }
                    ExpressionKind::Array(items) => pending.extend(items.iter()),
                    ExpressionKind::Object(pairs) => pending.extend(pairs.iter().map(|(_, expr)| expr)),
                    ExpressionKind::Index { target, index } => { pending.push(target); pending.push(index); }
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
        // As arestas apontam da dependência para o consumidor.
        // Assim, toposort garante que os produtores sejam avaliados primeiro.
        let order = toposort(&graph, None).map_err(|_| StoreError::InvalidProgram)?
            .into_iter().map(|index| graph[index].clone()).collect();
        Ok(Self { program: program.clone(), values, states, derived, dependents, order })
    }

    pub fn program(&self) -> &Program { &self.program }

    pub fn values(&self) -> &BTreeMap<String, Value> {
        &self.values
    }

    /// Inspeciona dependências diretas sem expor o grafo interno.
    pub fn dependencies(&self, name: &str) -> Option<Vec<&str>> {
        self.values.get(name)?;
        Some(self.dependents.iter()
            .filter(|(_, children)| children.contains(name))
            .map(|(parent, _)| parent.as_str()).collect())
    }

    /// Retorna os nomes cujos valores realmente mudaram.
    /// A cópia temporária permite rollback integral em caso de erro.
    pub fn set(&mut self, name: &str, value: Value) -> Result<Vec<String>, StoreError> {
        if !self.states.contains(name) { return Err(StoreError::UnknownState); }
        let previous = &self.values[name];
        if std::mem::discriminant(previous) != std::mem::discriminant(&value)
            || !value.is_finite() {
            return Err(StoreError::TypeMismatch);
        }
        if previous == &value { return Ok(Vec::new()); }
        let mut next = self.values.clone();
        next.insert(name.to_owned(), value);
        let mut changed = vec![name.to_owned()];
        let mut dirty = self.dependents.get(name).cloned().unwrap_or_default();
        for symbol in &self.order {
            if !dirty.remove(symbol) { continue; }
            let expression = &self.derived[symbol];
            let value = evaluate_in(expression, &next, &self.program, 0).map_err(StoreError::Evaluation)?;
            if next.get(symbol) != Some(&value) {
                next.insert(symbol.clone(), value);
                changed.push(symbol.clone());
                if let Some(children) = self.dependents.get(symbol) {
                    dirty.extend(children.iter().cloned());
                }
            }
        }
        // Só transferimos ownership após todas as avaliações terem sucesso.
        self.values = next;
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::RodParser;

    fn store(source: &str) -> Store {
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        Store::new(&Program::lower(&tree, source).unwrap()).unwrap()
    }

    #[test]
    fn collection_predicate_tracks_external_state() {
        let mut store = store("#state { minimum = 2 }\n#derive result = [{count: 1}, {count: 3}] |> filter(.count >= $minimum) |> map(.count)");
        assert_eq!(store.values()["result"], Value::Array(vec![Value::Int(3)]));
        store.set("minimum", Value::Int(1)).unwrap();
        assert_eq!(store.values()["result"], Value::Array(vec![Value::Int(1), Value::Int(3)]));
    }

    #[test]
    fn updates_only_changed_dependencies() {
        let mut store = store("#state { count = 2 }\n#derive doubled = $count * 2\n#derive total = $doubled + 1\n#derive other = 42");
        assert_eq!(store.set("count", Value::Int(3)).unwrap(), vec!["count", "doubled", "total"]);
        assert_eq!(store.values()["total"], Value::Int(7));
        assert!(store.set("count", Value::Int(3)).unwrap().is_empty());
    }

    #[test]
    fn rolls_back_failed_update() {
        let mut store = store("#state { divisor = 2 }\n#derive total = 10 / $divisor");
        assert_eq!(store.set("divisor", Value::Int(0)), Err(StoreError::Evaluation(EvalError::DivisionByZero)));
        assert_eq!(store.values()["divisor"], Value::Int(2));
        assert_eq!(store.values()["total"], Value::Int(5));
    }

    #[test]
    fn rejects_derived_writes_and_type_changes() {
        let mut store = store("#state { count = 2 }\n#derive total = $count * 2");
        assert_eq!(store.set("total", Value::Int(9)), Err(StoreError::UnknownState));
        assert_eq!(store.set("count", Value::Bool(true)), Err(StoreError::TypeMismatch));
    }
}
