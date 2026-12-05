# 🎪 The Pocket Circus

## Implemented interface (validation pending)

```sh
rodtui lang query 'filter(.active) |> map(.name)' users.json
gh repo list --json name | rodtui lang query 'map(.name)' -c
rodtui lang query -i csv 'count_by(.category)' sales.csv
rodtui lang query -i yaml -o json '.' config.yaml
```

Input defaults to JSON and stdin. Supported input codecs: json, yaml, csv, tsv, ndjson. Output: json, yaml, ndjson, raw. The isolated dot is identity; other expressions are function pipelines with implicit input. CSV fields remain strings. NDJSON is materialized, not streaming. Data is never interpolated into source. Runtime errors go through CLI diagnostics; static semantic preflight and precise query spans remain pending.

## Target interface (planned)

```sh
rod 'filter(.active) |> map(.name)' users.json
rod -i csv 'map(int(.amount)) |> sum()' sales.csv
rod -i ndjson 'count_by(.status)' events.ndjson
rod --watch 'count_by(.status)' events.ndjson -o table
journalctl -f -o json | rod -i ndjson -s 'filter(.PRIORITY == "3") |> map(.MESSAGE)' -o raw
```

Standalone rod executable and rodtui lang -e shorthand, root dot in record expressions, automatic codec detection, CSV output, numeric conversion, multiple files, streaming, null input, named arguments, explain/profile, watch and TUI table output are planned. No claim of jq/AWK performance superiority without benchmarks. Keep stdout for data and stderr for diagnostics.

## Little Giant (implementation, validation pending)

`rod` is now a Cargo auto-discovered binary sharing the query adapter with `rodtui lang query`. Examples: `rod -i csv 'map(int(.amount)) |> sum()' sales.csv`, `rod 'map(upper(.name))' users.json`. Scalar builtins: int, float, trim, upper, lower, length, split, join, contains, replace. Integer conversion accepts integers and decimal integer strings, not floats. Length counts Unicode scalar values, not grapheme clusters. Runtime checks argument types; static arity and return inference are implemented. Existing planned list above is historical.

## The River (validation pending)

`rod -s -i ndjson 'filter(.active) |> map(.name)' -o raw` and the equivalent `rodtui lang query` accept incremental NDJSON. Top-level stages must be filter/map or identity. JSON and NDJSON output emit compact JSON per record; raw emits strings directly. Blank lines are skipped; errors include physical line number; records are limited to 8 MiB including newline. Output flushes per record; earlier output remains on later errors. Nested expressions may allocate, so this is not a global memory budget. Global aggregation and sorting are not streaming stages yet.

## Watermill (validation pending)

Streaming now supports `take(n)` and `skip(n)` with independent per-stage counters. Limits are evaluated before reading; take(0) consumes nothing and exhausted take terminates the pipeline even if downstream filters discard its final record. The plan evaluates filter/map directly against the current record instead of wrapping singleton arrays. Top-level aggregation remains unsupported.

## Accumulator (validation pending)

Streaming `count()`, `sum()`, `avg()` emit once at EOF or upstream take exhaustion and must be terminal. `scan_count()`, `scan_sum()`, `scan_avg()` emit after each accepted record and can be followed by other streaming stages. Empty count/sum = 0, avg = null. Scans emit nothing for empty input. Numeric reductions reject nonnumeric values and overflow. Accumulators retain constant-size numeric state; the current sum implementation reuses the batch sum helper with a two-element temporary vector. Scan operators are streaming-only.

## Sliding Carousel (validation pending)

`window(n)` emits `{items: [...]}` only once the window is full, then slides by one record. Size must be 1–10000; each window retains at most n records. VecDeque updates are amortized O(1), snapshot cloning is O(n). Record count limits do not constitute a global byte budget. Example: `rod -s -i ndjson 'map(.latency) |> window(10) |> map(avg(.items))'`. Streaming-only stage.

## Chameleon (validation pending)

Streaming input supports NDJSON, CSV, TSV and UTF-8 text. CSV/TSV use the first row as unique headers, strict row width and string fields, with quoted multiline records supported by csv. Text emits `{line: string}` including empty lines, strips LF/CRLF only, and requires --stream. The 8 MiB line cap applies to NDJSON/text; CSV/TSV do not yet enforce a logical record byte cap. Decoder errors stop processing; stage errors use logical record indices. Output remains JSON/NDJSON/raw. Shared FnMut decoder driver preserves early termination.
