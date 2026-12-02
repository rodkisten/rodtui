use rodlang::{ast::Program, eval::Value, parser::RodParser, reactive::Store};
use std::{hint::black_box, time::Instant};

fn main() {
    println!("unrelated_nodes,sample,iterations,ns_per_update");
    for size in [10, 100, 1000, 10000] {
        let mut source = String::from("#state { root = 0 }\n#derive active = $root * 2\n");
        // Os demais nós são independentes do estado atualizado.
        for i in 0..size {
            source.push_str(&format!("#derive idle{i} = {i}\n"));
        }
        let tree = RodParser::new().unwrap().parse(&source).unwrap();
        let mut store = Store::new(&Program::lower(&tree, &source).unwrap()).unwrap();
        for sample in 1..=7 {
            let start = Instant::now();
            for i in 1..=1000 {
                black_box(store.set("root", Value::Int(i)).unwrap());
                black_box(&store.values()["active"]);
            }
            println!("{size},{sample},1000,{}", start.elapsed().as_nanos() as f64 / 1000.0);
        }
        assert_eq!(store.values()["active"], Value::Int(2000));
        assert_eq!(store.values()["idle0"], Value::Int(0));
    }
}
