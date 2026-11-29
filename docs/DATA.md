# Native data engine

Initial buffered JSON/JSONL pipeline with JSON Pointer filtering, projection and limits. Input capped at 16 MiB. jq/jaq, CSV and incremental streaming are not implemented yet.

```sh
printf '%s\n' '[{"name":"build","active":true}]' | cargo run -- data --filter /active --equals true --select /name
cargo test --workspace
```
