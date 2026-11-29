# Native data engine

Initial buffered JSON/JSONL pipeline with JSON Pointer filtering, projection and limits. Input capped at 16 MiB. jq/jaq, CSV and incremental streaming are not implemented yet.

```sh
printf '%s\n' '[{"name":"build","active":true}]' | cargo run -- data --filter /active --equals true --select /name
cargo test --workspace
```

## Sorting

Use `--sort /cpu --descending` to order records before projection and limiting. Missing keys sort first in ascending order. Mixed numeric representations may lose precision when compared as floating point.

```sh
printf '%s\n' '[{"cpu":20},{"cpu":80}]' | rodtui data --sort /cpu --descending --select /cpu
```
