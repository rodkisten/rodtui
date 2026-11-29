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

## Aggregation and output

`--count` returns one record with the number of transformed records. `--group-by /state` returns typed key/count records, after filtering and limiting. Missing group keys are errors. `--output jsonl` emits one JSON value per line; output remains buffered.

## CSV and TSV

Use `--input csv` or `--input tsv` for header-based input. All cells remain strings, including numbers and empty cells. Output requires object records and uses sorted union headers; missing and null cells become empty. Nested values serialize as JSON. Empty input produces no headers.

## Embedded queries

`--query 'map(select(.active))'` runs jaq over the decoded record array before native operators. Array outputs are flattened one level; scalar outputs become records. Output is buffered and capped at 100000 records after each emitted value. This is not a CPU or memory sandbox. Use trusted queries only.
