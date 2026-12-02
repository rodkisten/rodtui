use reactive_graph::{computed::ArcMemo, prelude::{Get, GetUntracked, Set}, signal::ArcRwSignal};
use std::{hint::black_box, time::Instant};

fn measure(name: &str, mut operation: impl FnMut(i64)) {
    const N: i64 = 100_000;
    // Aquecimento separado da medição.
    for i in 0..10_000 { operation(i); }
    for sample in 1..=7 {
        let start = Instant::now();
        for i in 0..N { operation(black_box(i)); }
        println!("{name},{sample},{}", start.elapsed().as_nanos() as f64 / N as f64);
    }
}

fn main() {
    println!("case,sample,ns_per_op");
    let source = ArcRwSignal::new(0_i64);
    let memo = ArcMemo::new({
        let source = source.clone();
        move |_| source.get() * 2
    });
    black_box(memo.get_untracked());
    measure("signal_write", |i| source.set(i));
    measure("memo_cached_read", |_| { black_box(memo.get_untracked()); });
    measure("write_and_read", |i| { source.set(i); black_box(memo.get_untracked()); });
    let unrelated = ArcRwSignal::new(0_i64);
    measure("unrelated_write_and_read", |i| { unrelated.set(i); black_box(memo.get_untracked()); });
    // Referência aritmética: não equivale ao Store completo.
    measure("arithmetic_baseline", |i| { black_box(i * 2); });
}
