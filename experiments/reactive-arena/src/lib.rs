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

#[cfg(test)]
mod graph_tests {
    use super::*;
    use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};

    #[test]
    fn diamond_recomputes_each_branch_once_per_read() {
        let root = ArcRwSignal::new(2_i64);
        let left_calls = Arc::new(AtomicUsize::new(0));
        let right_calls = Arc::new(AtomicUsize::new(0));
        let left = ArcMemo::new({
            let root = root.clone();
            let calls = left_calls.clone();
            move |_| {
                calls.fetch_add(1, Ordering::Relaxed);
                root.get() * 2
            }
        });
        let right = ArcMemo::new({
            let root = root.clone();
            let calls = right_calls.clone();
            move |_| {
                calls.fetch_add(1, Ordering::Relaxed);
                root.get() + 3
            }
        });
        // O consumidor lê ambos os ramos da mesma origem.
        let result = ArcMemo::new(move |_| left.get() + right.get());
        assert_eq!(result.get_untracked(), 9);
        root.set(4);
        root.set(5);
        assert_eq!(result.get_untracked(), 18);
        assert_eq!(result.get_untracked(), 18);
        assert_eq!(left_calls.load(Ordering::Relaxed), 2);
        assert_eq!(right_calls.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn conditional_dependency_switches_sources() {
        let choose_left = ArcRwSignal::new(true);
        let left = ArcRwSignal::new(10);
        let right = ArcRwSignal::new(20);
        let calls = Arc::new(AtomicUsize::new(0));
        let selected = ArcMemo::new({
            let choose_left = choose_left.clone();
            let left = left.clone();
            let right = right.clone();
            let calls = calls.clone();
            move |_| {
                calls.fetch_add(1, Ordering::Relaxed);
                // Somente o ramo realmente lido deve ser rastreado.
                if choose_left.get() { left.get() } else { right.get() }
            }
        });
        assert_eq!(selected.get_untracked(), 10);
        right.set(21);
        assert_eq!(selected.get_untracked(), 10);
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        choose_left.set(false);
        assert_eq!(selected.get_untracked(), 21);
        left.set(11);
        assert_eq!(selected.get_untracked(), 21);
        assert_eq!(calls.load(Ordering::Relaxed), 2);
        right.set(22);
        assert_eq!(selected.get_untracked(), 22);
        assert_eq!(calls.load(Ordering::Relaxed), 3);
    }
}
