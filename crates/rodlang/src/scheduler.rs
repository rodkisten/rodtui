//! Scheduler síncrono com múltiplos produtores e um único consumidor do store.
use crate::{
    eval::Value,
    reactive::Store,
    resource::{Lifecycle, Resource, ResourceError, ResourceEvent},
};
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TrySendError},
        Arc,
    },
};

struct Message {
    resource: String,
    event: ResourceEvent,
    cancelled: Arc<AtomicBool>,
}

#[derive(Debug, PartialEq)]
pub enum SchedulerError {
    InvalidCapacity,
    InvalidConfiguration,
    DuplicateResource,
    UnknownResource,
    Resource(ResourceError),
}

#[derive(Debug, PartialEq)]
pub enum SendError {
    Full,
    Cancelled,
    Disconnected,
}

/// Cada produtor captura a geração no momento em que é criado.
#[derive(Clone)]
pub struct Producer {
    name: String,
    generation: u64,
    sender: SyncSender<Message>,
    cancelled: Arc<AtomicBool>,
}

impl Producer {
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    /// Não bloqueia a thread: devolve ownership do valor se a fila estiver cheia.
    pub fn try_publish(&self, value: Value) -> Result<(), (SendError, Value)> {
        if self.cancelled.load(Ordering::Acquire) {
            return Err((SendError::Cancelled, value));
        }
        let message = Message {
            resource: self.name.clone(),
            event: ResourceEvent {
                generation: self.generation,
                value,
            },
            cancelled: Arc::clone(&self.cancelled),
        };
        self.sender.try_send(message).map_err(|error| match error {
            TrySendError::Full(message) => (SendError::Full, message.event.value),
            TrySendError::Disconnected(message) => (SendError::Disconnected, message.event.value),
        })
    }
}

/// O consumidor possui os recursos; somente ele publica no store.
pub struct Scheduler {
    sender: SyncSender<Message>,
    receiver: Receiver<Message>,
    resources: BTreeMap<String, Resource>,
    snapshots: std::collections::BTreeSet<String>,
}

impl Scheduler {
    pub fn new(capacity: usize) -> Result<Self, SchedulerError> {
        if !(1..=10_000).contains(&capacity) {
            return Err(SchedulerError::InvalidCapacity);
        }
        let (sender, receiver) = mpsc::sync_channel(capacity);
        Ok(Self {
            sender,
            receiver,
            resources: BTreeMap::new(),
            snapshots: std::collections::BTreeSet::new(),
        })
    }

    pub fn register(&mut self, name: String, resource: Resource) -> Result<(), SchedulerError> {
        if self.resources.contains_key(&name) {
            return Err(SchedulerError::DuplicateResource);
        }
        self.resources.insert(name, resource);
        Ok(())
    }

    /// Registra recursos declarativos sem iniciar processos.
    pub fn from_program(program: &crate::ast::Program) -> Result<Self, SchedulerError> {
        let configs: Vec<_> = program
            .declarations
            .iter()
            .filter(|d| d.kind == crate::ast::DeclarationKind::Resource)
            .map(crate::resource_config::ResourceConfig::lower)
            .collect::<Result<_, _>>()
            .map_err(|_| SchedulerError::InvalidConfiguration)?;
        // A fila compartilhada usa a soma das capacidades declaradas.
        let capacity = configs
            .iter()
            .try_fold(0usize, |sum, config| sum.checked_add(config.queue))
            .ok_or(SchedulerError::InvalidCapacity)?
            .max(1);
        let mut scheduler = Self::new(capacity)?;
        for config in configs {
            let resource = Resource::new(config.name.clone(), config.retain)
                .map_err(SchedulerError::Resource)?;
            scheduler.register(config.name.clone(), resource)?;
            scheduler.snapshots.insert(config.name);
        }
        Ok(scheduler)
    }

    /// O supervisor chama esta API na thread consumidora para publicar metadados.
    pub fn transition(
        &self,
        store: &mut Store,
        name: &str,
        generation: u64,
        lifecycle: Lifecycle,
    ) -> Result<Vec<String>, SchedulerError> {
        if !self.snapshots.contains(name) {
            return Err(SchedulerError::UnknownResource);
        }
        self.resources
            .get(name)
            .ok_or(SchedulerError::UnknownResource)?
            .transition(store, generation, lifecycle)
            .map_err(SchedulerError::Resource)
    }

    pub fn producer(&self, name: &str) -> Result<Producer, SchedulerError> {
        let resource = self
            .resources
            .get(name)
            .ok_or(SchedulerError::UnknownResource)?;
        Ok(Producer {
            name: name.to_owned(),
            generation: resource.generation(),
            sender: self.sender.clone(),
            cancelled: Arc::new(AtomicBool::new(false)),
        })
    }

    pub fn restart(&mut self, name: &str) -> Result<Producer, SchedulerError> {
        self.resources
            .get_mut(name)
            .ok_or(SchedulerError::UnknownResource)?
            .restart()
            .map_err(SchedulerError::Resource)?;
        self.producer(name)
    }

    /// Processa no máximo budget mensagens por tick, evitando monopolizar a UI.
    /// Notifica imediatamente após cada transação bem-sucedida.
    pub fn tick<F: FnMut(&Store, &[String])>(
        &mut self,
        store: &mut Store,
        budget: usize,
        mut notify: F,
    ) -> Result<usize, SchedulerError> {
        let mut processed = 0;
        while processed < budget {
            let Ok(message) = self.receiver.try_recv() else {
                break;
            };
            processed += 1;
            if message.cancelled.load(Ordering::Acquire) {
                continue;
            }
            let resource = self
                .resources
                .get(&message.resource)
                .ok_or(SchedulerError::UnknownResource)?;
            let changed = if self.snapshots.contains(&message.resource) {
                resource.publish_snapshot(store, message.event)
            } else {
                resource.publish(store, message.event, BTreeMap::new())
            }
            .map_err(SchedulerError::Resource)?;
            if !changed.is_empty() {
                notify(store, &changed);
            }
        }
        Ok(processed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ast::Program, parser::RodParser};

    #[test]
    fn declarative_resource_dispatches_to_snapshot() {
        let source = "#resource logs { command = [\"echo\"]; retain = 2; queue = 3 }\n#derive total = $logs.data |> sum()";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = Program::lower(&tree, source).unwrap();
        let mut store = Store::new(&program).unwrap();
        let mut scheduler = Scheduler::from_program(&program).unwrap();
        let producer = scheduler.producer("logs").unwrap();
        for n in 1..=3 {
            producer.try_publish(Value::Int(n)).unwrap();
        }
        scheduler.tick(&mut store, 3, |_, _| {}).unwrap();
        assert_eq!(store.values()["total"], Value::Int(5));
    }

    #[test]
    fn bounded_queue_cancellation_and_restart() {
        let source = "#state { samples = [] }\n#derive total = $samples |> sum()";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let mut store = Store::new(&Program::lower(&tree, source).unwrap()).unwrap();
        let mut scheduler = Scheduler::new(1).unwrap();
        scheduler
            .register(
                "metrics".into(),
                Resource::new("samples".into(), 2).unwrap(),
            )
            .unwrap();
        let producer = scheduler.producer("metrics").unwrap();
        producer.try_publish(Value::Int(1)).unwrap();
        assert_eq!(
            producer.try_publish(Value::Int(2)),
            Err((SendError::Full, Value::Int(2)))
        );
        let mut notifications = 0;
        scheduler
            .tick(&mut store, 1, |_, _| notifications += 1)
            .unwrap();
        assert_eq!(notifications, 1);
        producer.try_publish(Value::Int(9)).unwrap();
        let next = scheduler.restart("metrics").unwrap();
        scheduler
            .tick(&mut store, 1, |_, _| panic!("stale event"))
            .unwrap();
        next.try_publish(Value::Int(3)).unwrap();
        next.cancel();
        scheduler
            .tick(&mut store, 1, |_, _| panic!("cancelled event"))
            .unwrap();
        assert_eq!(store.values()["total"], Value::Int(1));
    }
}
