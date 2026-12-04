# RodLang Performance · Behind the Tent

## Principles

Correctness precedes speed. Preserve atomic rollback, topological ordering, deterministic dependency inspection, bounded streaming, and immediate output by default. Specialized paths must match the generic evaluator and fall back for unsupported expressions.

## Architecture and evolution

| Block | Change | Validation |
|---|---|---|
| Reactive Arena | Isolated reactive_graph experiment; not adopted in production | CI 46783196988 |
| Great Duel | End-to-end reactive fanout comparison | CI 46784143851 |
| Ghost Copy | Borrowed scopes and transactional overlay, avoiding full Store clone | CI 46787547465 |
| Index Express I | Ordered dirty ranks instead of scanning every node | CI 46848847232 |
| Index Express II | Dense forward/reverse adjacency and expression indexes | CI 46850822484 |
| Fast Lane I | Borrowed streaming record scope | CI 46851775450 |
| Buffered Beast | Optional 64 KiB output buffer | CI 46865769398 / 46865777439 |
| Naked String I | Exact AST specialization for text/raw contains + projection | CI 46866516093 / 46866524013 pending at writing |
| Heap Hunter I | Isolated DHAT allocation accounting for streaming workloads | CI 46927888642 |
| Output Needle I | Direct serde_json writer removes per-emission staging Vec | CI 46928869836 / 46928852803 |

## Reproduce

Install Rust, tree-sitter-cli 0.25.10, Python 3, awk, gawk, sed, jq and jaq (CI installs jaq 3.0.0). Run from repository root:

```sh
cargo test --manifest-path crates/rodlang/Cargo.toml
cargo test --manifest-path experiments/reactive-arena/Cargo.toml
cargo bench --manifest-path experiments/reactive-arena/Cargo.toml --bench duel
cargo bench --manifest-path experiments/reactive-arena/Cargo.toml --bench memory
cargo bench --manifest-path experiments/reactive-arena/Cargo.toml --bench sparse
cargo build --release --bin rod
python3 experiments/jurassic-arena/benchmark.py target/release/rod > jurassic.csv
```

CI workflows: reactive-arena.yml and jurassic-arena.yml. Retrieve CSV artifacts and versions.txt from each run. Seven samples per scenario; Jurassic randomizes execution order and validates exact expected output before and during timing. Report medians, not best samples.

## Measured results

### Reactive fanout

Run 46784143851, median ns per update plus reading every derived value:

| Fanout | Store | reactive_graph |
|---:|---:|---:|
| 10 | 2800.194 | 3209.798 |
| 100 | 37720.179 | 43600.24 |
| 1000 | 617151.05 | 1787918.63 |
| 10000 | 7777018.8 | 149812261.6 |

End-to-end comparison, not isolated graph operations.

### Unrelated payload

Memory Palace runs 46785357733 and 46787547465, median ns/update:

| Payload bytes | Before | Overlay |
|---:|---:|---:|
| 0 | 317.985 | 269.396 |
| 1024 | 311.862 | 270.709 |
| 65536 | 1765.49 | 270.718 |
| 1048576 | 35261.6875 | 355.703125 |
| 8388608 | 575085.5 | 236.4 |

Different runners; this measures latency, not RSS or allocation counts.

### Sparse graph

Run 46850822484, median ns/update with one affected derived node:

| Unrelated nodes | ns |
|---:|---:|
| 10 | 558.215 |
| 100 | 641.07 |
| 1000 | 770.081 |
| 10000 | 831.416 |

No paired pre-optimization baseline.

### Jurassic Arena

Median milliseconds, 100000 records:

| Engine | NDJSON filter/project (I) | Text filter (I) |
|---|---:|---:|
| Rod | 80.241842 | 60.374955 |
| jq | 88.024654 | — |
| jaq | 201.217714 | — |
| awk | — | 9.039215 |
| gawk | — | 9.098122 |
| sed | — | 10.054347 |

Run 46851015630. Text predicates are equivalent on generated fixtures, not arbitrary text.

Buffered Beast run 46865777439:

| Mode | NDJSON ms | Text ms |
|---|---:|---:|
| Rod immediate | 61.169973 | 53.183036 |
| Rod buffered | 37.461837 | 27.894396 |
| jq | 80.243425 | — |
| awk | — | 8.190242 |

Same-run immediate/buffered comparison. Historical runs may use different hardware.

## Streaming policy

`rod -s --buffered` opts into a 64 KiB output buffer; default mode flushes each record. Buffering can delay first output. Both preserve ordering and flush valid prefixes on input error. Typed resource streaming is unchanged. Naked String only specializes `filter(contains(.line, literal)) |> map(.line)` for text/raw output; it retains UTF-8 validation and 8 MiB record limit. Generic fallback remains authoritative.

## Outstanding work

- Profile allocations and retained memory in streaming paths; peak RSS is measured, but heap ownership and allocator behavior are not.
- Run a controlled stripped-vs-unstripped binary-size experiment before changing release profile or packaging.
- Generalize compiled operations and stage fusion without changing semantics.
- Add more paired same-run baselines for future optimizations; do not compare historical runners as if they were controlled experiments.
- Keep README working log and this reference synchronized; record commit/run identifiers, commands, limitations and failures. Never infer a speedup from code alone.

### Fusion Reactor I

Naked String CI 46866516093 / 46866524013 passed. Text 100k median ms: Rod buffered 6.187830, immediate 36.802819, sed 12.369167, awk 13.081744, gawk 13.230292. Buffered Rod beats awk 2.11x on this fixture, not general text workloads. New compiled TextOp plan supports ordered literal contains filters, skip/take and exactly one line projection; filters after projection and unsupported operations fall back. Differential tests cover order and take(0). Pending CI. Historical benchmark comparisons use different runners.

### JSON Assassin I

Native Serde visitor builds RodLang Value directly for NDJSON, eliminating the intermediate serde_json tree. Finite floats and i64 range preserved; failed native decoding retries legacy conversion to preserve diagnostics and duplicate-key overwrite behavior. Added differential tests. Fusion Reactor runs were still in progress at start. No speedup claimed yet.

### JSON Assassin II

Fusion Reactor CI 46867700041 / 46867712644 passed. Compile field-versus-numeric-literal comparisons into a borrowed field lookup and canonical compare operation; no numeric coercion changes. Other expressions remain interpreted. Differential tests cover missing fields, scalar records, mixed numeric types and comparison results. Native decoder and compiled comparisons await CI.

### Key Thief I

JSON Assassin I/II tests passed in 46869086969. Compile direct map(.field) to ProjectField and remove the selected value from the consumed BTreeMap rather than cloning it. Text fusion recognizes the new projection stage. Differential tests compare nested values, null, missing fields and scalar errors. Jurassic VI still running at implementation time; no measured projection speedup yet.

### Accountant Turbo / Memory Hunger Games I

Key Thief CI 46869563526 / 46869586375 passed. JSON Assassin VI (46869094988) 100k median ms: NDJSON buffered Rod 35.851374, immediate 80.130089, jq 129.620181, jaq 282.279472; text buffered Rod 6.417253, awk 16.109703. Accumulator now calls checked arithmetic directly instead of allocating two temporary vectors per numeric record. Differential tests cover empty/mixed/overflow reductions. Jurassic CSV now includes peak_rss_kib from GNU time %M for each child process; wall time includes wrapper overhead, so compare only within the same measurement protocol. RSS is not allocation count or heap size. Pending new CI.

### First Blood / Marathon I

Accountant Turbo and RSS CI 46870070219 / 46870079254 passed. Recorded 100k medians [case:engine, samples, ns, KiB]: [["ndjson_filter_project:rod_buffered",7,36659415,4564],["ndjson_filter_project:jq",7,127176434,3464],["ndjson_filter_project:jaq",7,291377821,12792],["ndjson_filter_project:rod",7,81564909,4440],["text_filter:rod",7,38338557,4468],["text_filter:awk",7,14081753,4216],["text_filter:rod_buffered",7,7355181,4588],["ndjson_sum:jaq",7,131028760,12796],["ndjson_sum:jq",7,108512770,3472],["ndjson_sum:rod",7,36480721,4440]]. Marathon extends all workloads to 1M records. First Blood sends one NDJSON record with stdin held open, measures startup-to-complete-line via selector, censors observations after 2s, verifies final output after EOF. Seven samples; jq explicitly unbuffered, jaq default, Rod immediate and buffered. No latency assigned to censored observations. New CI pending.

### Colosseum I

Marathon / First Blood run 46870872815 passed. At 1M records, NDJSON filter/project median ms / KiB: Rod buffered 228.368 / 4728, Rod immediate 412.819 / 4636, jq 803.198 / 3468, jaq 1547.345 / 12768. Text buffered 35.672 ms vs awk 70.704 ms. NDJSON sum Rod 235.040 ms vs jq 686.128 and jaq 749.255. First visible line median ms: Rod 0.948195, jq unbuffered 2.105926, jaq 2.600313; Rod buffered 0/7 visible within 2s. Nushell 0.105.0 was added to filter workloads. Its initial integration exposed two fixture/runtime issues later resolved in The Guillotine I: empty projections must not use `get id`, and `nu -c` requires explicit `--stdin` to expose piped input as `$in`.

### Function Factory I

Prioritize jq-inspired native functions with JS familiarity. Added keys, values, type, abs, starts_with, ends_with, has, get, default. Object order is sorted; default is eager and null-only (not jq false-or-null); missing get returns null; has distinguishes present null. Negative array indices are unsupported. Function benchmarks compare equivalent fixtures with jq/jaq and publish root benchmarks.md after validated CI, refusing stale source commits. Full Jurassic Arena remains available manually. New results pending.

### Object Magic II

Added entries/from_entries (key/value records), pick/omit (array of string keys), merge (shallow, right wins), set/del (literal top-level key). All return new objects; missing keys ignored by pick/omit/del, duplicate entries last wins. Example: `rod 'pick(["name"]) |> set("active", true)'`. Seven new jq/jaq fixtures; previous Function Benchmarks run 46878138699 passed and automatically published root benchmarks.md. Full Jurassic Arena now dispatch-only. New validation pending.

### Array Wonderland I

Object Magic II run 46878819398 passed. Added first/last/at (null on missing), slice (exclusive end, clamped negative indices), flatten (one level), compact (null only), unique (stable, null/bool/int/string keys only), chunk (positive size), zip (shortest input), concat. Ten functions, owned collection operations, type inference and comparative fixtures. Example: `rod 'compact() |> unique() |> chunk(2)'`. Full validation pending.

### String Symphony I

Twelve new string helpers: substring, index_of, last_index_of, repeat, pad_start/end, trim_start/end, replace_first, chars, lines, capitalize. Unicode scalar indexing (not graphemes/UTF-16), missing search -1, substring clamps and swaps endpoints, lines follows Rust str::lines. Repeat/padding growth bounded to 8 MiB (padding conservative worst-case UTF-8). Case conversion helpers deferred. Run `bash examples/rodlang/string-symphony.sh` after release build. Comparative fixtures use equivalent outputs, some jq expressions fixture-specific. CI pending.


### Diagnostics-only validation

Error Couture III changes diagnostics and CLI routing only; no function implementation changed. The Function Benchmarks workflow remains the regression gate and will republish `benchmarks.md` from the validated main SHA.


### Signature Boutique I

Run 46888251961 validated the central builtin registry at source commit `7e5aae32b9e4619c8b74c05b22b75b0d07f86cf9`: 78 unit tests passed, release build passed, equivalent function outputs passed, and the benchmark report was republished automatically. The signature refactor does not add new benchmark cases because function behavior is unchanged; the existing suite remains the regression/performance gate.


### Semantic Highlighting I

The semantic renderer does not change benchmark semantics because subprocess-captured stdout is non-TTY and therefore remains plain JSON. Existing jq/jaq comparison fixtures continue to validate exact JSON equivalence. New unit coverage verifies that color-disabled rendering exactly matches `serde_json` and that runtime integer/float rendering uses distinct ANSI styles.


### The Guillotine I

Run 46920607853 passed at source `993618ce9dc541cbee47d256f54b3ffdbc3c2dee`. The new `guillotine.py` benchmark runs 15 randomized samples per process-baseline case and records wall time, GNU time peak RSS, binary bytes and output hash. The `version` case measures process/argument startup rather than equivalent data processing; `single_ndjson` is the closer query baseline.

| Case | Engine | Median ms | Peak RSS KiB | Binary bytes |
| --- | --- | ---: | ---: | ---: |
| `--version` | Rod | 1.784376 | 3328 | 6,267,384 |
| `--version` | jq | 1.872767 | 2728 | 30,952 |
| `--version` | jaq | 2.055347 | 5660 | 7,273,736 |
| one NDJSON record | Rod | 2.137318 | 4612 | 6,267,384 |
| one NDJSON record | jq | 3.349648 | 3460 | 30,952 |
| one NDJSON record | jaq | 3.272109 | 11352 | 7,273,736 |

Rod is fastest in both same-run baseline cases, while jq retains the lowest peak RSS. Rod exceeds jq by 600 KiB on `--version` and 1152 KiB on the one-record query. This does not justify a package split for startup latency. The next memory work should target allocation/retention evidence rather than dependency-tree appearance.

First Blood in the same run: Rod 1.274222 ms, jq unbuffered 2.345063 ms, jaq 1.996650 ms. Buffered Rod was censored in all seven samples because its 64 KiB policy intentionally delays visibility until flush/EOF.

The CI release `rod` is a 6,267,384-byte dynamically linked PIE and is not stripped. `ldd` reports only libgcc_s, libc and the loader. The root package's `cargo tree -e normal` includes TUI and REPL dependencies, but that graph describes package dependency availability and is not evidence that every dependency is linked into the standalone `rod` executable. A future strip experiment should measure file size separately and must not assume latency or RSS improvements.

The same run also validated Nushell 0.105.0 after adding explicit `--stdin` and an empty-safe projection. At 1M records:

| Workload | Engine | Median ms | Peak RSS KiB |
| --- | --- | ---: | ---: |
| NDJSON filter/project | Rod buffered | 274.892 | 4720 |
| NDJSON filter/project | jq | 903.524 | 3476 |
| NDJSON filter/project | jaq | 2288.328 | 12764 |
| NDJSON filter/project | Nu | 3846.415 | 144452 |
| Text filter | Rod buffered | 41.883 | 4604 |
| Text filter | awk | 85.942 | 4188 |
| Text filter | Nu | 1238.961 | 127020 |

Other same-run 1M medians: NDJSON sum Rod 269.335 ms / 4540 KiB, jq 778.929 / 3464, jaq 1000.637 / 12836; NDJSON count Rod 225.506 / 4688, jq 631.471 / 3464, jaq 597.551 / 12832. Text integer sum remains an intentional weak spot for this fixture: Rod 259.431 ms / 4688 KiB versus awk 102.976 / 4160 and gawk 102.658 / 4092.

All timing/RSS comparisons above are valid only within this measurement protocol and runner. GNU time peak RSS is process RSS, not heap size or allocation count.


### Heap Hunter I / Output Needle I

Heap Hunter is an isolated release-mode profiling crate under `experiments/heap-hunter`. It wraps only the profiling harness with DHAT and reuses the real query adapter; the production `rod` binary keeps its normal allocator. DHAT timing is not used as a performance claim because allocator instrumentation changes runtime behavior. Allocation counts, allocated bytes and live-heap peaks are the relevant measurements.

Baseline run 46927888642, source `56fbc7b6d87ef94d7e1c646f53bf1d7a64e19ac2`:

| Workload | Records | Total allocations | Total bytes | Peak live bytes | End live bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| NDJSON filter/project | 1,000 | 3,537 | 777,534 | 77,841 | 9,237 |
| NDJSON filter/project | 10,000 | 35,037 | 7,068,534 | 77,841 | 9,237 |
| NDJSON sum | 1,000 | 3,032 | 713,080 | 77,643 | 9,226 |
| NDJSON sum | 10,000 | 30,032 | 6,428,080 | 77,643 | 9,226 |
| Fused text filter | 1,000 | 41 | 78,628 | 77,431 | 9,227 |
| Fused text filter | 10,000 | 41 | 78,628 | 77,431 | 9,227 |

The flat peak between 1k and 10k records rules out record-count-proportional retained heap in these fixtures. NDJSON instead showed linear allocation churn: 3.5 allocations / 699 bytes per record for filter/project and 3.0 / 635 for sum. The fused text path showed zero incremental heap allocations over the same interval.

Inspection of `process_input_policy` found that every non-string emission used `serde_json::to_vec` before writing. Commit `b4d87895e28e9f618e2e9ee8c825fc53f31b9fa8` replaced that staging buffer with `serde_json::to_writer`, preserving serde_json formatting while writing directly to the destination.

Post-fix run 46928869836:

| Workload | Records | Total allocations | Total bytes | Peak live bytes |
| --- | ---: | ---: | ---: | ---: |
| NDJSON filter/project | 1,000 | 3,037 | 713,534 | 77,841 |
| NDJSON filter/project | 10,000 | 30,037 | 6,428,534 | 77,841 |
| NDJSON sum | 1,000 | 3,031 | 712,952 | 77,643 |
| NDJSON sum | 10,000 | 30,031 | 6,427,952 | 77,643 |
| Fused text filter | 10,000 | 41 | 78,628 | 77,431 |

The filter fixture therefore removed exactly 5,000 allocations and 640,000 allocated bytes at 10k records: one allocation and 128 bytes for each of the 5,000 emitted records. Sum removed one fixed 128-byte allocation for its final emission. Function Benchmarks run 46928852803 passed after the change, including unit tests, release build and byte-equivalent jq/jaq fixtures.

After removing output staging, both NDJSON fixtures converge to approximately three incremental allocations and 635 bytes per input record. The native `ValueVisitor::visit_map` constructs a `BTreeMap<String, Value>`, so owned object keys and object storage are the next likely source. This relationship is strongly suggested by the measured shape and source structure but still needs call-site profiling or a controlled decoder experiment before attribution is considered proven.

Next target: Selective JSON Decoder I. For compiled field comparisons/projections/reductions, decode only required fields from each NDJSON object, retain last-value-wins behavior for duplicate relevant keys, and fall back to the canonical `Value::parse_json` path whenever the pipeline or input shape is unsupported.


### Regex Cabaret I validation

Function Benchmarks run 46931844815 validated source `49951f11c8cdf21b8e87ae12a2bf69491b9f155f`. Six regex helpers were compared against equivalent jq/jaq expressions with exact JSON output checking and seven randomized samples. This benchmark is validation evidence, not a new optimization target; regex compilation is intentionally per call in the first feature version.

| Function | Rod ms | jq ms | jaq ms |
| --- | ---: | ---: | ---: |
| capture | 1.325 | 1.657 | 1.871 |
| match | 1.105 | 1.626 | 1.963 |
| match_all | 1.054 | 1.582 | 2.148 |
| regex_replace | 1.095 | 1.807 | 2.124 |
| regex_split | 1.107 | 1.643 | 2.090 |
| test | 1.190 | 1.748 | 2.424 |

Wall time includes process startup and I/O. Case conversions are excluded because jq lacks directly equivalent builtins and fixture-specific rewrites would not be a useful comparison.


### Math Wonderland I validation

Function Benchmarks run 47403928694 validated source `b1ea98d9b5ac1fbab56136f0b143abf3419941e5`. Unit tests, release build, jq/jaq output equivalence, report generation and automatic `benchmarks.md` publication all passed.

Math Wonderland adds scalar `round`, `floor`, `ceil`, `trunc`, `sqrt`, `pow`, `log`, `clamp`, `range` and collection `min`, `max`, `median`, `variance`, `stddev`, `percentile`. Eight functions with directly equivalent jq/jaq expressions were included in the validation suite:

| Function | Rod ms | jq ms | jaq ms |
| --- | ---: | ---: | ---: |
| ceil | 0.881 | 1.549 | 2.672 |
| floor | 0.888 | 1.524 | 1.708 |
| max | 0.941 | 1.551 | 1.909 |
| min | 0.903 | 1.536 | 1.806 |
| pow | 0.966 | 1.534 | 1.800 |
| range | 0.977 | 1.597 | 2.027 |
| round | 0.869 | 1.541 | 2.019 |
| sqrt | 0.920 | 1.526 | 1.527 |

These medians include process startup and I/O and are retained only as same-run validation context. The Math Wonderland block is feature-driven; no optimization decision is based on these timings.

Semantics are documented in `docs/rodlang/math.md`: population variance, 0–100 linearly interpolated percentiles, exclusive-end ranges with signed nonzero steps, a one-million-item range cap, typed min/max/clamp behavior, and explicit domain errors for square root/logarithm.
