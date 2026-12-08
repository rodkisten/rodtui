//! Export the canonical function catalog for documentation and autocomplete.
fn main() {
    let catalog: Vec<_> = rodlang::builtin::ALL.iter().map(|signature| {
        serde_json::json!({
            "name": signature.name,
            "family": format!("{:?}", signature.family),
            "params": signature.params.iter().map(|p| serde_json::json!({"name": p.name, "kind": p.kind.label()})).collect::<Vec<_>>(),
            "returns": signature.returns.label()
        })
    }).collect();
    println!(
        "{}",
        serde_json::to_string_pretty(&catalog).expect("serializable catalog")
    );
}
