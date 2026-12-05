use reactive_graph::{computed::ArcMemo, prelude::{Get, GetUntracked, Set}, signal::ArcRwSignal};
use rodlang::{ast::Program, eval::Value, parser::RodParser, reactive::Store};
use std::{hint::black_box, time::Instant};

fn measure(engine: &str, fanout: usize, iterations: i64, mut run: impl FnMut(i64)) {
    // A construção do grafo fica fora da região medida.
    for i in 1..=20 { run(i); }
    for sample in 1..=7 {
        let start = Instant::now();
        for i in 1..=iterations { run(black_box(i)); }
        println!("{engine},{fanout},{sample},{iterations},{}", start.elapsed().as_nanos() as f64 / iterations as f64);
    }
}

fn main() {
    println!("engine,fanout,sample,iterations,ns_per_update_and_read");
    for fanout in [10_usize, 100, 1000, 10000] {
        let iterations = (100_000 / fanout).clamp(10, 1000) as i64;
        let mut code = String::from("#state { root = 0 }\n");
        let names: Vec<_> = (0..fanout).map(|i| format!("node{i}")).collect();
        for (i, name) in names.iter().enumerate() {
            code.push_str(&format!("#derive {name} = $root + {i}\n"));
        }
        let tree = RodParser::new().unwrap().parse(&code).unwrap();
        let program = Program::lower(&tree, &code).unwrap();
        let mut store = Store::new(&program).unwrap();
        let signal = ArcRwSignal::new(0_i64);
        let memos: Vec<_> = (0..fanout).map(|i| {
            let source = signal.clone();
            ArcMemo::new(move |_| source.get() + i as i64)
        }).collect();
        // Confere todos os resultados, inclusive os valores iniciais.
        for value in [0, 1, 7] {
            store.set("root", Value::Int(value)).unwrap();
            signal.set(value);
            for (i, (name, memo)) in names.iter().zip(&memos).enumerate() {
                assert_eq!(store.values()[name], Value::Int(value + i as i64));
                assert_eq!(memo.get_untracked(), value + i as i64);
            }
        }
        measure("rodlang_store", fanout, iterations, |value| {
            black_box(store.set("root", Value::Int(value)).unwrap());
            for name in &names { black_box(&store.values()[name]); }
        });
        measure("reactive_graph", fanout, iterations, |value| {
            signal.set(value);
            for memo in &memos { black_box(memo.get_untracked()); }
        });
    }
}
