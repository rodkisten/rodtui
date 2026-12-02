//! Laboratório isolado: nenhuma alteração no runtime de produção.
use reactive_graph::{computed::ArcMemo, prelude::{Get, GetUntracked, Set}, signal::ArcRwSignal};

/// Uma única publicação representa uma transação de dois valores.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inputs {
    pub a: i64,
    pub b: i64,
}

pub struct Arena {
    inputs: ArcRwSignal<Inputs>,
    ratio: ArcMemo<Option<i64>>,
}

impl Arena {
    pub fn new(inputs: Inputs) -> Self {
        let inputs = ArcRwSignal::new(inputs);
        let source = inputs.clone();
        let ratio = ArcMemo::new(move |_| {
            let value = source.get();
            10_i64.checked_div(value.b.checked_sub(value.a)?)
        });
        Self { inputs, ratio }
    }

    /// Valida o candidato antes de publicar; nenhuma escrita parcial é visível.
    pub fn commit(&self, candidate: Inputs) -> bool {
        if candidate.b.checked_sub(candidate.a).and_then(|delta| 10_i64.checked_div(delta)).is_none() {
            return false;
        }
        if self.inputs.get_untracked() != candidate {
            self.inputs.set(candidate);
        }
        true
    }

    pub fn ratio(&self) -> Option<i64> {
        self.ratio.get_untracked()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};

    #[test]
    fn transaction_rejects_invalid_candidate() {
        let arena = Arena::new(Inputs { a: 1, b: 2 });
        assert_eq!(arena.ratio(), Some(10));
        assert!(arena.commit(Inputs { a: 2, b: 4 }));
        assert_eq!(arena.ratio(), Some(5));
        assert!(!arena.commit(Inputs { a: 3, b: 3 }));
        assert_eq!(arena.ratio(), Some(5));
    }

    #[test]
    fn memo_is_lazy_and_ignores_unrelated_signal() {
        let input = ArcRwSignal::new(1);
        let unrelated = ArcRwSignal::new(0);
        let calls = Arc::new(AtomicUsize::new(0));
        let memo = ArcMemo::new({
            let source = input.clone();
            let calls = calls.clone();
            move |_| {
                calls.fetch_add(1, Ordering::Relaxed);
                source.get() * 2
            }
        });
        assert_eq!(calls.load(Ordering::Relaxed), 0);
        assert_eq!(memo.get_untracked(), 2);
        unrelated.set(1);
        assert_eq!(memo.get_untracked(), 2);
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        input.set(2);
        assert_eq!(memo.get_untracked(), 4);
        assert_eq!(calls.load(Ordering::Relaxed), 2);
    }
}
