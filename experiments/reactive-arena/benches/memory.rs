use rodlang::{ast::Program, eval::Value, parser::RodParser, reactive::Store};
use std::{hint::black_box, time::Instant};

fn main() {
    println!("payload_bytes,sample,iterations,ns_per_update");
    for size in [0_usize, 1024, 65536, 1048576, 8388608] {
        // O payload não depende do contador e não deveria precisar ser copiado.
        let source = format!("#state {{ counter = 0; payload = \"{}\" }}\n#derive doubled = $counter * 2", "x".repeat(size));
        let tree = RodParser::new().unwrap().parse(&source).unwrap();
        let program = Program::lower(&tree, &source).unwrap();
        let mut store = Store::new(&program).unwrap();
        let iterations = (64 * 1024 * 1024 / size.max(1)).clamp(10, 1000);
        for i in 1..=10 {
            store.set("counter", Value::Int(i)).unwrap();
        }
        for sample in 1..=7 {
            let start = Instant::now();
            for i in 1..=iterations {
                black_box(store.set("counter", Value::Int(i as i64)).unwrap());
                black_box(&store.values()["doubled"]);
            }
            println!("{size},{sample},{iterations},{}", start.elapsed().as_nanos() as f64 / iterations as f64);
        }
        assert_eq!(store.values()["payload"], Value::String("x".repeat(size)));
        assert_eq!(store.values()["doubled"], Value::Int(iterations as i64 * 2));
    }
}
