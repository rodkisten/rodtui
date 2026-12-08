//! Store reativa: valores derivados são recalculados apenas quando necessário.
use crate::{
    ast::Program,
    eval::{evaluate_globals, evaluate_scope, EvalError, Value, ValueScope},
    expression::{Expression, ExpressionKind},
};
use std::collections::{BTreeMap, BTreeSet};

// O overlay contém apenas valores alterados; a base permanece intacta.
struct TransactionScope<'a> {
    base: &'a BTreeMap<String, Value>,
    changes: &'a BTreeMap<String, Value>,
}

impl ValueScope for TransactionScope<'_> {
    fn get(&self, name: &str) -> Option<&Value> {
        self.changes.get(name).or_else(|| self.base.get(name))
    }
}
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
    resources: BTreeSet<String>,
    derived: Vec<Option<Expression>>,
    dependents: Vec<Vec<usize>>,
    parents: Vec<Vec<usize>>,
    order: Vec<String>,
    ranks: BTreeMap<String, usize>,
}

impl Store {
    pub fn new(program: &Program) -> Result<Self, StoreError> {
        // Validamos antes de construir o grafo para não aceitar nomes duplicados.
        if !crate::semantic::analyze(program).is_empty()
            || !crate::dependency::cycles(program).is_empty()
            || !crate::types::analyze(program).is_empty()
        {
            return Err(StoreError::InvalidProgram);
        }
        let values = evaluate_globals(program).map_err(StoreError::Evaluation)?;
        let mut states = BTreeSet::new();
        let mut resources = BTreeSet::new();
        let mut derived = BTreeMap::new();
        for declaration in &program.declarations {
            // Configuração de recursos não é estado global.
            if declaration.kind == crate::ast::DeclarationKind::Resource {
                resources.insert(declaration.name.clone().ok_or(StoreError::InvalidProgram)?);
                continue;
            }
            for binding in &declaration.bindings {
                states.insert(binding.name.clone());
            }
            if let (Some(name), Some(expression)) = (&declaration.name, &declaration.expression) {
                derived.insert(name.clone(), expression.clone());
            }
        }
        let mut graph = DiGraph::<String, ()>::new();
        let nodes: BTreeMap<_, _> = values
            .keys()
            .map(|name| (name.clone(), graph.add_node(name.clone())))
            .collect();
        let mut dependents = BTreeMap::<String, BTreeSet<String>>::new();
        for (name, expression) in &derived {
            let mut pending = vec![expression];
            while let Some(expression) = pending.pop() {
                match &expression.kind {
                    ExpressionKind::Reference(reference)
                    | ExpressionKind::Identifier(reference) => {
                        let from = nodes.get(reference).ok_or(StoreError::InvalidProgram)?;
                        graph.update_edge(*from, nodes[name], ());
                        dependents
                            .entry(reference.clone())
                            .or_default()
                            .insert(name.clone());
                    }
                    ExpressionKind::Array(items) => pending.extend(items.iter()),
                    ExpressionKind::Object(pairs) => {
                        pending.extend(pairs.iter().map(|(_, expr)| expr))
                    }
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
        // As arestas apontam da dependência para o consumidor.
        // Assim, toposort garante que os produtores sejam avaliados primeiro.
        let order: Vec<String> = toposort(&graph, None)
            .map_err(|_| StoreError::InvalidProgram)?
            .into_iter()
            .map(|index| graph[index].clone())
            .collect();
        let ranks: BTreeMap<String, usize> = order
            .iter()
            .enumerate()
            .map(|(rank, name)| (name.clone(), rank))
            .collect();
        // Compila as arestas em índices densos uma única vez.
        let mut edges = vec![Vec::new(); order.len()];
        let mut parents = vec![Vec::new(); order.len()];
        for (parent, children) in dependents {
            let from = ranks[&parent];
            for child in children {
                let to = ranks[&child];
                edges[from].push(to);
                parents[to].push(from);
            }
        }
        // A inspeção pública preserva a ordenação alfabética anterior.
        for incoming in &mut parents {
            incoming.sort_by(|a, b| order[*a].cmp(&order[*b]));
        }
        let derived = order.iter().map(|name| derived.remove(name)).collect();
        Ok(Self {
            program: program.clone(),
            values,
            states,
            resources,
            derived,
            dependents: edges,
            parents,
            order,
            ranks,
        })
    }

    pub fn program(&self) -> &Program {
        &self.program
    }

    pub fn values(&self) -> &BTreeMap<String, Value> {
        &self.values
    }

    /// Inspeciona dependências diretas sem expor o grafo interno.
    pub fn dependencies(&self, name: &str) -> Option<Vec<&str>> {
        let rank = *self.ranks.get(name)?;
        Some(
            self.parents[rank]
                .iter()
                .map(|parent| self.order[*parent].as_str())
                .collect(),
        )
    }

    /// Retorna os nomes cujos valores realmente mudaram.
    /// O overlay temporário permite rollback integral em caso de erro.
    pub fn set(&mut self, name: &str, value: Value) -> Result<Vec<String>, StoreError> {
        self.set_many([(name.to_owned(), value)])
    }

    /// Aplica um lote atômico; nomes repetidos usam o último valor.
    /// IntoIterator aceita arrays, Vec e mapas sem exigir uma coleção específica.
    pub fn set_many<I>(&mut self, updates: I) -> Result<Vec<String>, StoreError>
    where
        I: IntoIterator<Item = (String, Value)>,
    {
        self.apply(updates, false)
    }

    /// Apenas o runtime pode atualizar o snapshot de um recurso.
    pub(crate) fn set_resource(
        &mut self,
        name: &str,
        value: Value,
    ) -> Result<Vec<String>, StoreError> {
        self.apply([(name.to_owned(), value)], true)
    }

    fn apply<I: IntoIterator<Item = (String, Value)>>(
        &mut self,
        updates: I,
        resource: bool,
    ) -> Result<Vec<String>, StoreError> {
        // Valida todas as entradas antes de alterar o snapshot.
        let mut pending = BTreeMap::new();
        for (name, value) in updates {
            if !(if resource {
                self.resources.contains(&name)
            } else {
                self.states.contains(&name)
            }) {
                return Err(StoreError::UnknownState);
            }
            if std::mem::discriminant(&self.values[&name]) != std::mem::discriminant(&value)
                || !value.is_finite()
            {
                return Err(StoreError::TypeMismatch);
            }
            pending.insert(name, value);
        }
        pending.retain(|name, value| self.values.get(name) != Some(value));
        if pending.is_empty() {
            return Ok(Vec::new());
        }
        let mut next = BTreeMap::new();
        let mut changed = Vec::new();
        let mut dirty = BTreeSet::new();
        for (name, value) in pending {
            dirty.extend(self.dependents[self.ranks[&name]].iter().copied());
            changed.push(name.clone());
            next.insert(name, value);
        }
        // A união dos dependentes evita recalcular um consumidor compartilhado
        // antes de todos os produtores receberem os valores do mesmo evento.
        // A fila ordenada visita somente consumidores invalidados, na ordem topológica.
        while let Some(rank) = dirty.pop_first() {
            let symbol = &self.order[rank];
            let expression = self.derived[rank]
                .as_ref()
                .ok_or(StoreError::InvalidProgram)?;
            let scope = TransactionScope {
                base: &self.values,
                changes: &next,
            };
            let value = evaluate_scope(expression, &scope, &self.program, 0)
                .map_err(StoreError::Evaluation)?;
            if scope.get(symbol) != Some(&value) {
                next.insert(symbol.clone(), value);
                changed.push(symbol.clone());
                dirty.extend(self.dependents[rank].iter().copied());
            }
        }
        // Só transferimos ownership após todas as avaliações terem sucesso.
        self.values.extend(next);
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
    fn resource_snapshot_is_read_only_and_reactive() {
        let mut store =
            store("#resource logs { command = [\"echo\"] }\n#derive total = $logs.data |> count()");
        assert_eq!(store.values()["total"], Value::Int(0));
        assert_eq!(
            store.set("logs", crate::resource::initial_value()),
            Err(StoreError::UnknownState)
        );
        let Value::Object(mut snapshot) = crate::resource::initial_value() else {
            unreachable!()
        };
        snapshot.insert("data".into(), Value::Array(vec![Value::Int(1)]));
        store.set_resource("logs", Value::Object(snapshot)).unwrap();
        assert_eq!(store.values()["total"], Value::Int(1));
    }

    #[test]
    fn collection_predicate_tracks_external_state() {
        let mut store = store("#state { minimum = 2 }\n#derive result = [{count: 1}, {count: 3}] |> filter(.count >= $minimum) |> map(.count)");
        assert_eq!(store.values()["result"], Value::Array(vec![Value::Int(3)]));
        store.set("minimum", Value::Int(1)).unwrap();
        assert_eq!(
            store.values()["result"],
            Value::Array(vec![Value::Int(1), Value::Int(3)])
        );
    }

    #[test]
    fn updates_only_changed_dependencies() {
        let mut store = store("#state { count = 2 }\n#derive doubled = $count * 2\n#derive total = $doubled + 1\n#derive other = 42");
        assert_eq!(
            store.set("count", Value::Int(3)).unwrap(),
            vec!["count", "doubled", "total"]
        );
        assert_eq!(store.values()["total"], Value::Int(7));
        assert!(store.set("count", Value::Int(3)).unwrap().is_empty());
    }

    #[test]
    fn indexed_dependencies_preserve_public_order() {
        let store = store("#state { zebra = 1; alpha = 2 }\n#derive total = $zebra + $alpha");
        assert_eq!(store.dependencies("total"), Some(vec!["alpha", "zebra"]));
        assert_eq!(store.dependencies("alpha"), Some(vec![]));
        assert_eq!(store.dependencies("missing"), None);
    }

    #[test]
    fn sparse_queue_preserves_diamond_order() {
        let mut store = store("#state { root = 1 }\n#derive left = $root * 2\n#derive right = $root + 3\n#derive total = $left + $right\n#derive unrelated = 42");
        let changed = store.set("root", Value::Int(5)).unwrap();
        assert_eq!(changed.len(), 4);
        assert_eq!(changed.last().map(String::as_str), Some("total"));
        assert_eq!(store.values()["total"], Value::Int(18));
        assert_eq!(store.values()["unrelated"], Value::Int(42));
    }

    #[test]
    fn batch_avoids_intermediate_invalid_state() {
        let mut store =
            store("#state { a = 1; b = 2 }\n#derive delta = $b - $a\n#derive ratio = 10 / $delta");
        let changed = store
            .set_many([
                ("a".to_owned(), Value::Int(2)),
                ("b".to_owned(), Value::Int(4)),
            ])
            .unwrap();
        assert_eq!(changed, vec!["a", "b", "delta", "ratio"]);
        assert_eq!(store.values()["ratio"], Value::Int(5));
    }

    #[test]
    fn unrelated_payload_keeps_allocation() {
        let mut store = store(
            "#state { counter = 0; payload = \"large payload\" }\n#derive doubled = $counter * 2",
        );
        let Value::String(payload) = &store.values()["payload"] else {
            unreachable!()
        };
        let address = payload.as_ptr();
        store.set("counter", Value::Int(2)).unwrap();
        let Value::String(payload) = &store.values()["payload"] else {
            unreachable!()
        };
        assert_eq!(payload.as_ptr(), address);
        assert_eq!(store.values()["doubled"], Value::Int(4));
    }

    #[test]
    fn batch_rolls_back_all_writes() {
        let mut store =
            store("#state { a = 1; b = 2 }\n#derive delta = $b - $a\n#derive ratio = 10 / $delta");
        let before = store.values().clone();
        assert_eq!(
            store.set_many([
                ("a".to_owned(), Value::Int(3)),
                ("b".to_owned(), Value::Int(3))
            ]),
            Err(StoreError::Evaluation(EvalError::DivisionByZero))
        );
        assert_eq!(store.values(), &before);
    }

    #[test]
    fn rolls_back_failed_update() {
        let mut store = store("#state { divisor = 2 }\n#derive total = 10 / $divisor");
        assert_eq!(
            store.set("divisor", Value::Int(0)),
            Err(StoreError::Evaluation(EvalError::DivisionByZero))
        );
        assert_eq!(store.values()["divisor"], Value::Int(2));
        assert_eq!(store.values()["total"], Value::Int(5));
    }

    #[test]
    fn rejects_derived_writes_and_type_changes() {
        let mut store = store("#state { count = 2 }\n#derive total = $count * 2");
        assert_eq!(
            store.set("total", Value::Int(9)),
            Err(StoreError::UnknownState)
        );
        assert_eq!(
            store.set("count", Value::Bool(true)),
            Err(StoreError::TypeMismatch)
        );
    }
}
