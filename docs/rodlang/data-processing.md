# 🎠 The Data Circus

Status: design proposal, not implemented.

## Goals

Combine AWK record processing, jq structured filters, yq document transformations and typed reactive pipelines. Keep the language crate independent of Ratatui. Reuse existing jaq-core 3.1.2, jaq-std 3.0.4, jaq-json 2.0.3, serde_json, serde_yaml_ng and csv where appropriate; extract shared adapters from RodTUI rather than duplicate them.

## Proposed semantics

- Values: scalar, array, ordered object, bytes; explicit stream abstraction separate from materialized values. Missing is distinct from null at query boundaries.
- Native typed pipeline `|>`; shell pipes remain inside explicit external execution. Proposed lambda and field shorthand syntax require grammar review.
- jq(filter) delegates to jaq; zero/multiple outputs retain stream semantics rather than silently selecting one result. No promise of complete jq compatibility.
- JSON, NDJSON, YAML, CSV, TSV, text and regex records; TOML later. YAML round-trip comments/anchors are not guaranteed by serde_yaml_ng.
- AWK-inspired #stream, #begin, #record when, #end, emit; zero-based fields, explicit separators, per-stream state, bounded buffering, cancellation and source positions.
- Operators: map, filter, flat_map, reduce, scan, select, group_by, count_by, sort_by, unique_by, take, skip, window, join. Materializing operators require explicit bounds or finite inputs.
- I/O explicit, no side effects on import or static analysis. Writes require permission and should use atomic replacement when supported; stdout remains data, stderr diagnostics.
- Reactive integration: pure transforms can feed #derive; streaming sources feed #resource with bounded windows, backpressure and cancellation. Never silently rerun writes.
- Structured diagnostics include record index, field path, source span and underlying codec/filter error.

## Proposed examples

```rod
read("users.json")
  |> json.parse()
  |> jq(".[] | select(.active) | {name, email}")
  |> collect()
```

```rod
#stream Logs {
  source = file("access.log")
  separator = whitespace
  #record when $fields[8] >= 500 {
    emit $record
  }
}
```

Syntax is illustrative; numeric field coercion must be explicit or configured by a schema.

## Implementation sequence

- [ ] Validate existing Magic Hat builds and regenerate parser.
- [ ] Structured Value types, serialization and collection literals.
- [ ] Shared codec adapters, JSON/NDJSON first; YAML/CSV next.
- [ ] Shared jaq adapter, explicit zero/multiple output contract.
- [ ] Native pipeline AST, type analysis and execution.
- [ ] Field access, indexing, lambdas and collection operators.
- [ ] Streaming records, lifecycle and bounded aggregations.
- [ ] Reactive resources, cancellation and TUI table adapter.
- [ ] Explicit I/O permissions, atomic writes and error reporting.
- [ ] Golden tests, jq compatibility subset, large-file memory benchmarks and docs.

No new dependencies selected without checking MSRV, license and suitability.
