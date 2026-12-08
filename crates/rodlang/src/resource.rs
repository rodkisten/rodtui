//! Ponte síncrona entre produtores externos e o store reativo.
use crate::{
    eval::Value,
    reactive::{Store, StoreError},
};
use std::collections::BTreeMap;

/// Snapshot inicial observável, sem iniciar qualquer processo.
pub fn initial_value() -> Value {
    Value::Object(BTreeMap::from([
        ("data".into(), Value::Array(Vec::new())),
        ("loading".into(), Value::Bool(false)),
        ("status".into(), Value::String("idle".into())),
        ("error".into(), Value::Null),
        ("generation".into(), Value::Int(0)),
    ]))
}

/// Estados observáveis do ciclo de vida, independentes do transporte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lifecycle {
    Starting,
    Running,
    Completed,
    Cancelled,
    Failed(String),
}

/// Um evento possui os valores até transferi-los ao store.
pub struct ResourceEvent {
    pub generation: u64,
    pub value: Value,
}

#[derive(Debug, PartialEq)]
pub enum ResourceError {
    InvalidCapacity,
    GenerationOverflow,
    InvalidTransition,
    Store(StoreError),
}

/// Retém um histórico limitado por quantidade de registros.
/// O produtor é externo: esta estrutura não inicia processos.
pub struct Resource {
    target: String,
    capacity: usize,
    generation: u64,
}

impl Resource {
    pub fn new(target: String, capacity: usize) -> Result<Self, ResourceError> {
        if !(1..=10_000).contains(&capacity) {
            return Err(ResourceError::InvalidCapacity);
        }
        Ok(Self {
            target,
            capacity,
            generation: 0,
        })
    }

    /// Publica no objeto declarativo, preservando os metadados do ciclo de vida.
    pub fn publish_snapshot(
        &self,
        store: &mut Store,
        event: ResourceEvent,
    ) -> Result<Vec<String>, ResourceError> {
        if event.generation != self.generation {
            return Ok(Vec::new());
        }
        let Some(Value::Object(mut snapshot)) = store.values().get(&self.target).cloned() else {
            return Err(ResourceError::Store(StoreError::TypeMismatch));
        };
        let Some(Value::Array(previous)) = snapshot.get_mut("data") else {
            return Err(ResourceError::Store(StoreError::TypeMismatch));
        };
        let start = previous.len().saturating_sub(self.capacity - 1);
        previous.drain(..start);
        previous.push(event.value);
        store
            .set_resource(&self.target, Value::Object(snapshot))
            .map_err(ResourceError::Store)
    }

    /// Atualiza metadados atomicamente; eventos atrasados não alteram o snapshot.
    pub fn transition(
        &self,
        store: &mut Store,
        generation: u64,
        lifecycle: Lifecycle,
    ) -> Result<Vec<String>, ResourceError> {
        if generation != self.generation {
            return Ok(Vec::new());
        }
        let Some(Value::Object(mut snapshot)) = store.values().get(&self.target).cloned() else {
            return Err(ResourceError::Store(StoreError::TypeMismatch));
        };
        let current = match snapshot.get("status") {
            Some(Value::String(status)) => status.as_str(),
            _ => return Err(ResourceError::Store(StoreError::TypeMismatch)),
        };
        let (status, loading, error) = match lifecycle {
            Lifecycle::Starting
                if matches!(current, "idle" | "completed" | "cancelled" | "failed") =>
            {
                ("starting", true, Value::Null)
            }
            Lifecycle::Running if current == "starting" => ("running", false, Value::Null),
            Lifecycle::Completed if current == "running" => ("completed", false, Value::Null),
            Lifecycle::Cancelled if matches!(current, "starting" | "running") => {
                ("cancelled", false, Value::Null)
            }
            Lifecycle::Failed(message) if matches!(current, "starting" | "running") => {
                ("failed", false, Value::String(message))
            }
            _ => return Err(ResourceError::InvalidTransition),
        };
        let generation =
            i64::try_from(generation).map_err(|_| ResourceError::GenerationOverflow)?;
        snapshot.insert("status".into(), Value::String(status.into()));
        snapshot.insert("loading".into(), Value::Bool(loading));
        snapshot.insert("error".into(), error);
        snapshot.insert("generation".into(), Value::Int(generation));
        store
            .set_resource(&self.target, Value::Object(snapshot))
            .map_err(ResourceError::Store)
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Invalida eventos atrasados de uma execução anterior.
    pub fn restart(&mut self) -> Result<u64, ResourceError> {
        self.generation = self
            .generation
            .checked_add(1)
            .ok_or(ResourceError::GenerationOverflow)?;
        Ok(self.generation)
    }

    /// Atualiza o histórico e outros estados do mesmo evento atomicamente.
    /// O histórico permanece no store: não há uma segunda fonte de verdade.
    pub fn publish(
        &self,
        store: &mut Store,
        event: ResourceEvent,
        mut updates: BTreeMap<String, Value>,
    ) -> Result<Vec<String>, ResourceError> {
        if event.generation != self.generation {
            return Ok(Vec::new());
        }
        let Some(Value::Array(previous)) = store.values().get(&self.target) else {
            return Err(ResourceError::Store(StoreError::TypeMismatch));
        };
        // Retém somente os elementos necessários antes de clonar.
        let start = previous.len().saturating_sub(self.capacity - 1);
        let mut next = previous[start..].to_vec();
        next.push(event.value);
        updates.insert(self.target.clone(), Value::Array(next));
        store.set_many(updates).map_err(ResourceError::Store)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ast::Program, parser::RodParser};

    #[test]
    fn lifecycle_transitions_are_atomic_and_reactive() {
        let source = "#resource logs { command = [\"echo\"] }\n#derive status = $logs.status";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let mut store = Store::new(&Program::lower(&tree, source).unwrap()).unwrap();
        let resource = Resource::new("logs".into(), 2).unwrap();
        assert_eq!(
            resource.transition(&mut store, 0, Lifecycle::Completed),
            Err(ResourceError::InvalidTransition)
        );
        resource
            .transition(&mut store, 0, Lifecycle::Starting)
            .unwrap();
        resource
            .transition(&mut store, 0, Lifecycle::Running)
            .unwrap();
        resource
            .transition(&mut store, 0, Lifecycle::Failed("test".into()))
            .unwrap();
        assert_eq!(store.values()["status"], Value::String("failed".into()));
        assert!(resource
            .transition(&mut store, 99, Lifecycle::Starting)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn publishes_bounded_history_and_ignores_stale_events() {
        let source = "#state { samples = []; threshold = 2 }\n#derive total = $samples |> sum()";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let mut store = Store::new(&Program::lower(&tree, source).unwrap()).unwrap();
        let mut resource = Resource::new("samples".to_owned(), 2).unwrap();
        for n in 1..=3 {
            resource
                .publish(
                    &mut store,
                    ResourceEvent {
                        generation: 0,
                        value: Value::Int(n),
                    },
                    BTreeMap::new(),
                )
                .unwrap();
        }
        assert_eq!(store.values()["total"], Value::Int(5));
        resource.restart().unwrap();
        assert!(resource
            .publish(
                &mut store,
                ResourceEvent {
                    generation: 0,
                    value: Value::Int(99)
                },
                BTreeMap::new()
            )
            .unwrap()
            .is_empty());
        assert_eq!(store.values()["total"], Value::Int(5));
    }
}
