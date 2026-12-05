# 🎪 RodLang · The Code Circus

## Current baseline · 2026-12-05

PR [#4](https://github.com/rodkisten/rodtui/pull/4) is merged into main at [d834760](https://github.com/rodkisten/rodtui/commit/d83476057eb57accbdaab093b1e4242219af1923). The public Rust SDK, declarative IR, composition engine, native widget CLI, shared styles and responsive layout engine coexist with RodLang and legacy commands. The PR passed formatting, Clippy, Rust tests, PTY and release build. Orb verified 103 tests on the merged revision (job `73897409-0fce-4a2d-8a56-cf286a1357b3`, 17.239 s). The [main CI](https://github.com/rodkisten/rodtui/actions/runs/47554264223) was still running at the last recorded check. Full widget parity, stable releases and exhaustive interactive validation are not claimed.

## RodLang CLI baseline

The `rod` executable supports native pipelines, nested collection expressions, regex and math, `map`, `filter`, `flat_map`, `reduce`, `scan`, `group_by`, `sort_by` and `index_by`. Reducers use `$acc` and `.` rather than JavaScript arrow callbacks. Example: `echo '[1,2,3]' | rod 'reduce($acc + ., 0)'` returns `6`. Run `bash examples/rodlang/kitchen-sink.sh` after installing the current binary. Arrow callbacks and general lexical variables remain roadmap items; the shell kitchen sink is not included in the recorded 103-test count.

> 🤹 Less syntax. More expression.

Welcome to the tent! RodLang is a native, declarative, reactive and polyglot language for terminal interfaces and automation.

## 🎟️ Your ticket

| Attraction | What you'll learn |
| --- | --- |
| 🎩 The Magic Hat | Functions, modules and exported symbols |
| 🤹 The Juggling Act | State, bindings and reactivity |
| 🎡 The Big Wheel | Runtime, events and resources |
| 🎯 The Safety Net | Types, diagnostics and safe fixes |
| 🎪 Behind the Tent | Grammar, compiler and architecture |

📖 [Genesis specification](specification.md) · 🧰 [Toolbox and contribution guide](toolbox.md)

## 🎨 Visual direction

Use colorful headings, meaningful emoji, compact examples, diagrams, terminal output and progressive tutorials. The future documentation portal should use Astro Starlight, accessible light/dark themes and Shiki highlighting, with a CodeMirror 6 playground. Proposed palette: raspberry #FB7185, amber #FBBF24, violet #A78BFA, mint #34D399, sky #38BDF8 and deep plum #191323. Verify contrast in both themes; never rely on color alone for diagnostics.

## 🎠 A glimpse of the show

```text
export fn sum(a: int, b: int) -> int {
  return a + b
}
```

Planned invocation: `rodtui lang call math.rod::sum 2 3`.

> 🚧 Genesis is under construction. Examples describe the intended language, not released functionality.


## Development work log — 2026-12-01

Legend: [x] implemented; validation is recorded separately.

### Genesis checklist

- [x] Language specification and directive syntax (`#state`, `#derive`, `#layout`, `#main`).
- [x] Tree-sitter grammar, corpus, highlighting and incremental Rust parser.
- [x] UTF-8 spans, Ariadne diagnostics and typo suggestions.
- [x] CLI `lang check`, `lang ast` (CST), `lang highlight`.
- [x] Declaration and expression AST; state/derive lowering.
- [x] Global symbols and reactive reference resolution (E0201/E0202).
- [x] Petgraph cycle detection (E0203), including self references.
- [x] Numeric type inference and operator checking (E0301).
- [x] Remove unused Expression import (43ab8f9).
- [x] Expression evaluator: checked integer arithmetic, finite floats, division by zero, string decoding.
- [x] Reactive evaluation order, selective invalidation and runtime state.
- [ ] Complete AST: parameters, function bodies, widgets and properties; expose typed AST in CLI.
- [ ] Local scopes, function signatures, return checking and entry-point validation.
- [ ] Compact width-aware diagnostics for mobile terminals.
- [ ] Commit generated parser and lockfiles; verify formatting, Clippy and CI.

### Execution evidence

| Milestone | Commit | Validation |
| --- | --- | --- |
| Parser and diagnostic foundations | 0f6cdc1 | Initial four tests passed on VPS |
| Declaration AST | 6a16fb5 | Included in 15 passing tests |
| Expression AST | 8a6754e | Included in 15 passing tests |
| Global symbols | 4484af3 | Included in 15 passing tests; typo suggestion observed |
| Cycles and CLI integration | 9472978 | 15/15 tests passed; release installed in 19.16s; cycle, self-cycle and JSON diagnostics observed |
| Warning cleanup | 43ab8f9 | Published; independent clean Clippy result not yet supplied |
| Type inference | 0b5db55 | VPS screenshot confirms valid numeric check and E0301 for string/int and bool/int; full 18-test summary not visible |

### Planned after Genesis

- [ ] 0.2 Magic Hat: functions, modules, exports and selective calls.
- [ ] 0.3 Juggling: reactive state, resources and effects.
- [ ] 0.4 Ring of Fire: events, external runtimes and permissions.
- [ ] 0.5 Safety Net: richer type checking, linting, fixes and tests.
- [ ] 0.6 Carousel: layout IR integration and widgets.
- [ ] 0.7 Wonderland: LSP, editor integrations and documentation portal.
- [ ] 1.0 Showtime: stabilization, compatibility and release gates.

Next implementation block: expose evaluator in CLI, add runtime diagnostics and reactive invalidation. Update this log with each implementation block and distinguish published code from executed validation.

### The Engine Room — 2026-12-01

- Implemented pure global evaluation, checked integer arithmetic, finite float results, JSON string escapes and dependency passes.
- Added two tests for forward dependencies, division by zero and overflow. Published; execution not yet verified.
- Pending: CLI eval, structured runtime diagnostics, topological evaluation and selective invalidation. Integer division truncates toward zero; mixed arithmetic promotes to f64.

### The First Breath — 2026-12-01

- [x] CLI `rodtui lang eval FILE [--symbol NAME]`, including stdin, JSON stdout and static validation before evaluation.
- [x] Runtime error codes E0401–E0406 on stderr; exit 1 on evaluation failure.
- [ ] Runtime source spans and structured runtime diagnostic output.
- [ ] Selective evaluation and reactive invalidation; current CLI evaluates all globals even with --symbol.
- Validation: published, CLI compilation and smoke tests pending.

### The Juggling Engine — 2026-12-01

- [x] Reactive Store API with topological ordering, changed-value propagation and atomic rollback.
- [x] Reject writes to derived symbols, type changes and non-finite float updates.
- [x] Three unit tests authored for selective updates, rollback and write validation.
- [ ] Execute tests and Clippy; expose interactive runtime and subscriptions.
- [ ] Optimize transactional snapshots; currently clones the value map and scans the topological order.
- Decision: state initializers run once; only derive declarations recompute after writes. The runtime is a library API, not yet connected to widgets or CLI.

### The Talking Tent — 2026-12-01

- [x] Reedline REPL adapter with optional initial file, :load, :get, :set, :state, :help and :quit.
- [x] JSON scalar input and changed-symbol output; failed loads preserve previous store.
- [ ] Compile and run tests; verify Reedline dependency compatibility and terminal behavior.
- [ ] Custom prompt, persistent history, completion, highlighting, :deps and :watch.

### The Ringmaster — 2026-12-01

- User reported the initial REPL working on VPS; exact test count not supplied.
- [x] Direct dependency inspection, session watches and unwatch; notifications after successful state updates.
- [x] Free scalar expressions using the canonical parser; reject multiple declarations.
- [ ] Compile and test this block; persistent history, custom prompt, completion and highlighting remain planned.
- Watches are session-local and synchronous, cleared on successful load. :deps reports direct dependencies only.

### The Dressing Room — 2026-12-01

- [x] Circus prompt and opt-in persistent history via RODLANG_HISTORY (1000 entries).
- [x] Reedline completion candidates refreshed from loaded symbols and commands.
- [ ] Verify compilation and actual completion keybindings/menu behavior; syntax highlighting remains pending.
- History is opt-in because input can contain sensitive values; history file permissions depend on the host.

### Dressing Room feedback

- VPS screenshot confirms release compilation in 15.76s, installation and Circus prompt.
- Improved missing-argument messages, file path errors, :get state guidance and compact startup banner.
- New fixes and autocomplete interaction still require validation.

### Mobile feedback follow-up

- VPS screenshot confirms compilation in 15.12s and successful absolute-path load.
- Fixed missing :get guidance (previous patch only changed :watch); shared symbol diagnostics and command typo suggestions.
- Added explicit Reedline Tab completion menu and Emacs binding; terminal interaction and compilation pending.

### Completion regression

- VPS screenshot confirms release build in 16.04s, loaded state and Tab menu opening, but no completion records after :get.
- Replaced generic completer with explicit full-prefix suggestions and byte spans; regression test authored. Compilation and terminal validation pending.

### Completion validation — 2026-12-01

- [x] VPS screenshots confirm release compilation in 14.09s, installation, state inspection and symbol queries.
- [x] Tab completion displays all four loaded symbols after `:get `; full-prefix completion regression resolved in interactive use.
- [ ] Improve expression diagnostics, token-level completion and syntax highlighting. Full test and Clippy summaries not supplied.
- Next major milestone: Magic Hat, typed function AST and invocation.

### Magic Hat foundation — 2026-12-01

- [x] Typed function AST: parameters, optional return annotation and return expression.
- [x] Pure exported function invocation API with isolated locals, argument and return validation, no unrelated global evaluation.
- [ ] Compile/test; static function diagnostics, CLI call, call expressions, string concatenation and module resolution remain pending.
- Function calls currently require exact scalar types and named arguments; no implicit numeric coercion.

### Magic Wand — 2026-12-01

- [x] CLI call FILE::FUNCTION with dynamic Clap flags, required named scalar arguments and function-specific help.
- [x] JSON result on stdout; no unrelated global evaluation.
- [ ] Compile and integration-test dynamic flags/help; structured errors, stdin/JSON arguments and call expressions pending.

### Magic Words — 2026-12-01

- [x] Call expression grammar and AST; positional calls, private internal helpers, bounded recursion, string concatenation.
- [x] Runtime integration for globals, reactive updates and loaded REPL; dependency traversal includes call arguments.
- [ ] Regenerate parser, compile and test; static signature inference and function body diagnostics remain pending.
- Functions use isolated local scopes; global capture is not supported. Existing generated parser must be regenerated explicitly.

### Safety Net — 2026-12-01

- [x] Static signature lookup and annotated return type propagation; arity, argument types, duplicate parameters, unknown types and return mismatches (E0302–E0306).
- [x] Local name resolution and typo suggestions (E0205); reject global capture in function bodies.
- [x] Regression tests authored for contracts and local scopes.
- [ ] Regenerate grammar and execute tests/Clippy; unannotated return inference and CLI call static preflight remain pending.

### Data Circus design — 2026-12-01

- [x] Documented AWK-inspired streaming and jq/yq-style structured processing proposal in [data-processing.md](data-processing.md).
- [ ] Implement structured values, shared codecs/jaq adapter, typed pipelines, record streaming and reactive integration. Existing Magic Hat validation and module work remain pending.

### Treasure Chest foundation — 2026-12-01

- [x] Recursive array/object runtime values, shared JSON conversion, nested finite-number validation and regression tests authored.
- [x] REPL JSON input accepts collections; store validates nested floats.
- [ ] Collection literal grammar, static collection types, typed function arguments, ordered insertion semantics and codec CLI remain pending. Objects currently use BTreeMap (sorted keys). Build/tests not yet executed.

### Treasure Map — 2026-12-01

- [x] Array/object literal grammar and AST, zero-based indexing and member access.
- [x] Evaluation and dependency traversal for collections, coarse static Array/Object inference, regression test authored.
- [ ] Regenerate parser and validate compilation/tests/Clippy; precise access diagnostics, collection function signatures and static duplicate-key checks pending.
- Missing keys, invalid indexes and duplicate keys currently return InvalidOperands; no implicit null. Objects retain sorted keys.

### Translator — 2026-12-01

- [x] Pure JSON/YAML parse and stringify, CSV/TSV parse, NDJSON parse and stringify builtins; static arity/type checks and reserved names.
- [x] Codec regression tests authored; reused serde_yaml_ng and csv versions from root crate.
- [ ] Compile/test/Clippy, streaming I/O, CSV/TSV serialization, jaq integration. CSV fields remain strings; YAML tags/non-string keys rejected; formatting/comments not preserved.

### Juggler — 2026-12-01

- [x] Shared jaq adapter extracted from data CLI; legacy flattening retained in CLI wrapper.
- [x] jq(input, filter) requires exactly one emission; jq_all collects zero or more emissions without flattening arrays. Static arity/filter type checks, reserved names and regression tests authored.
- [ ] Build/test/Clippy, compile cache, cancellation, memory/time budgets and streaming. Current 100000-emission cap is not a complete resource limit; JSON bridge remains. Orb installation token failed (404); GitHub connector fallback.

### Roller Coaster — 2026-12-01

- [x] Native left-associative pipeline grammar, including newline before |>; lowers to existing Call AST with input as first argument.
- [x] End-to-end regression test authored for jq and JSON serialization pipeline.
- [ ] Regenerate parser, compile, test and Clippy; verify newline token precedence and diagnostics. Native lambda/field shorthand and streaming stages remain pending.
- Design ambition: simpler than AWK for routine record processing, more ergonomic than jq for typed, reactive multi-format workflows. No performance superiority claim without benchmarks.

### Acrobat foundation — 2026-12-01

- [x] Native equality, ordering and boolean operators, precedence and short-circuit evaluation; static operand checks and regression test authored.
- [ ] Parser generation, compilation, tests and Clippy; field shorthand, lambda scopes, native collection operators and grouping parentheses remain pending.
- Equality is structural and type-sensitive; ordering accepts same-type integers, floats or strings. No implicit mixed numeric comparison. Dependency analysis remains conservative even for short-circuited branches.

### Magician — 2026-12-01

- [x] Record field shorthand `.field`, native lazy-body `filter` and `map`, static arity/input/predicate checks, reactive external dependency regression test authored.
- [ ] Validate parser/build/tests/Clippy; explicit lambdas, static record-context validation, borrowed evaluation scope and scalar record shorthand remain pending.
- Record context uses an internal unspellable map key; environment cloned once per operator. Missing fields fail, filter requires bool, order preserved. No jaq execution for these operators.

### Grand Aggregator — 2026-12-01

- [x] Native sum, avg, count, take, skip, reverse; shared arity registry and static checks; unit tests authored.
- [ ] Validate accumulated parser and Rust changes; group_by, summarize, sorting, lambdas and streaming remain pending.
- Empty sum is 0, empty avg is null; negative pagination rejected, integer overflow reported, mixed numeric sums use existing arithmetic promotion.

### Organizer — 2026-12-01

- [x] Native sort_by, unique_by, group_by, count_by; keys evaluated once per record, stable ascending sort, first-occurrence deduplication, sorted groups with key/items or key/count records. Static arity and input checks; regression tests authored.
- [ ] Build/test/Clippy, float and compound keys, descending option, min/max, summarize and streaming. Current count_by materializes groups; optimize to counters later.
- Key ordering: null, bool, int, string; unsupported keys fail explicitly. Previous Orb runner validation failed HTTP 400.

### Pocket Circus — 2026-12-01

- [x] [CLI design and examples](cli.md), query subcommand with implicit input, stdin/file, five input codecs and four output modes.
- [ ] Compile/test/Clippy, CLI integration tests, static preflight, standalone rod binary, -e shorthand, root record dot, streaming and table output.

### Little Giant — 2026-12-01

- [x] Standalone rod binary, shared query adapter, default cargo run preserved, ten scalar builtins and unit tests authored.
- [ ] Build/test/Clippy, integration tests, static scalar argument checks, root record dot, streaming, watch and table output.

### River — 2026-12-01

- [x] Incremental NDJSON input, per-record output flush, 8 MiB record limit, filter/map pipeline validation, shared stream flag and regression test authored.
- [ ] Compile/test/Clippy, live pipe verification, streaming take/skip/reduce, nested expression budgets, cancellation and benchmarks.

### Watermill — 2026-12-01

- [x] Borrowed streaming stage plan, independent take/skip counters, early termination, direct record evaluation and regression test authored.
- [ ] Compile/test/Clippy, live pipe checks, streaming reductions/windows and resource budgets.

### Accumulator — 2026-12-01

- [x] Streaming terminal count/sum/avg, running scan_count/scan_sum/scan_avg, terminal plan validation, EOF/early termination finalization, regression tests authored.
- [ ] Compile/test/Clippy, allocation optimization, windows, benchmarks and streaming CSV/text.

### Sliding Carousel — 2026-12-01

- [x] Bounded sliding window stage, full-window emission, VecDeque storage and moving-average regression test authored.
- [ ] Compile/test/Clippy, byte budgets, partial/tumbling/time windows, optimized rolling aggregates and benchmarks.

### Chameleon — 2026-12-01

- [x] Shared decoder-independent streaming driver, CSV/TSV/text input, lazy header initialization, CLI flags and regression tests authored.
- [ ] Compile/test/Clippy, CSV logical record byte cap, multiline/duplicate-header tests, streaming output codecs and benchmarks.

### Living Circus I — 2026-12-01

- [x] Atomic set_many with selective topological propagation, rollback and tests authored.
- [x] Synchronous resource event bridge, bounded history, generation invalidation and test authored.
- [ ] Compile/test/Clippy; connect CLI streaming producer, async scheduler, byte budgets, resource grammar and Ratatui bindings.

### Pulse — 2026-12-01

- [x] Typed synchronous event sink, stdout adapter, preserved I/O errors, reactive Resource integration test authored.
- [ ] Compile/test/Clippy; move driver into library for production resource runtime; scheduler, cancellation and UI bindings.

### Conductor I — 2026-12-01

- [x] Streaming engine extracted into public `rodlang::stream::{run, write}`; CLI delegates to library; tests relocated.
- [ ] Validate grammar generation, library and CLI compilation/tests; scheduler remains pending.

### Conductor II — 2026-12-01

- [x] Bounded std sync_channel, cloneable producers, nonblocking backpressure with returned value, cooperative cancellation, generation restart, per-tick budget and change callbacks; regression test authored.
- [ ] Validation blocked by dirty VPS checkout; async process cancellation, byte limits, cross-event batching and UI integration pending.

### Puppeteer III — 2026-12-01

- [x] Resource grammar and AST, isolated literal configuration, E0210 diagnostics and regression test authored.
- [ ] Validate parser and compilation; typed resource config, defaults, runtime registration and reactive resource references remain pending. No external execution from declarations yet.

### Summoner — 2026-12-01

- [x] Typed ResourceConfig and ResourceFormat, shared E0210 validation, decoded literal argv, defaults (ndjson, retain 100, queue 32), regression test authored.
- [ ] Scheduler registration, per-resource queue policy, reactive resource object and process lifecycle; compilation/tests pending.

### Awakening — 2026-12-01

- [x] Idle resource snapshots in global evaluation, semantic references, read-only user state, internal transactional resource writes, bounded snapshot publication and reactive regression test authored.
- [ ] Validate compilation and parser; scheduler dispatch to snapshots, lifecycle transitions, typed member validation and process execution remain pending.

### Ringmaster I — 2026-12-01

- [x] Scheduler::from_program registers declarative resources, sums queue capacities (shared queue, maximum 10000), dispatches snapshot events, preserves legacy array targets; integration test authored.
- [ ] Lifecycle transitions, process execution, individual queue quotas and validation pending.

### Ringmaster II — 2026-12-01

- [x] Typed lifecycle transitions, atomic metadata updates, stale generation rejection, scheduler supervisor API and regression test authored.
- [ ] Automatic producer lifecycle, terminal data rejection, restart coordination, external process execution and compilation validation pending. History is retained across transitions.

### Reactive Arena I — 2026-12-01

- [x] Isolated experiment at `experiments/reactive-arena`, pinned reactive_graph 0.2.7 (declared MSRV 1.88), candidate transaction validation, ArcMemo lazy computation and unrelated-signal regression tests authored.
- [ ] Run `cargo test --manifest-path experiments/reactive-arena/Cargo.toml`; verify transitive MSRV, benchmark against current Store, test dynamic dependencies, diamond graphs, concurrency and effects. Single-signal atomic publication proves only the scalar candidate model; no general rollback or runtime migration yet.
- Reference: https://docs.rs/crate/reactive_graph/0.2.7

### Reactive Arena II — Diamond Challenge

- [x] Authored diamond graph and conditional dependency switching tests with recomputation counters.
- [ ] Execute tests in isolated checkout; compare equivalent workloads against Store. Pull-based consistency is not proof of asynchronous effect consistency.

### Reactive Arena III — Speed Arena

- Added isolated microbenchmarks (10k warmup, 7 samples of 100k operations per case), CSV artifact and manually dispatchable CI workflow with cancellation of superseded runs.
- Arithmetic baseline is not a Store comparison. Equivalent Store workload, fan-out, memory, locked dependency resolution and MSRV validation remain pending.

### Reactive Arena IV — Great Duel

- Initial isolated CI succeeded (run 46783196988); median ns/op: signal write 143.01857, cached read 93.95373, write/read 582.99536, unrelated write/read 175.5818.
- Added real Store vs ArcMemo fanout workloads (10/100/1000/10000), correctness checks, seven samples, setup excluded, parser CLI installation and RodLang test gate. Store interprets expressions and returns change names; ArcMemo uses compiled closures, so results measure end-to-end implementations rather than isolated graph algorithms. Memory and transaction parity pending.

### Great Duel — Semantic repair

- Run 46783877764 compiled RodLang; 54 passed, 3 failed because builtin count reserved state names. Restrict builtin reservation to function declarations; regression test covers state and builtin coexistence and function rejection. Removed unused stream test import. Awaiting clean rerun.

### Memory Palace I — 2026-12-01

- Great Duel run 46784143851 succeeded. Median ns/update+all reads (Store vs reactive_graph): 10: 2800.194/3209.798; 100: 37720.179/43600.24; 1000: 617151.05/1787918.63; 10000: 7777018.8/149812261.6. Keep Store pending broader workloads; no general superiority claim.
- Added unrelated string payload benchmark (0, 1 KiB, 64 KiB, 1 MiB, 8 MiB), seven samples, bounded iterations and final correctness checks. Measures latency, not allocations or RSS. Baseline before optimization; investigate transactional overlay and shared values after measurements.

### Ghost Copy — transactional overlay

- Memory Palace baseline run 46785357733 passed; median ns/update by payload bytes: 0=317.985, 1024=311.862, 65536=1765.49, 1048576=35261.6875, 8388608=575085.5.
- Introduced borrowed ValueScope and record-local scope; public evaluate_in remains unchanged. Store evaluates against base plus staged changes, then extends base only after successful evaluation. Existing rollback tests retained; new test checks unchanged string allocation identity. Referenced values still clone when evaluated; no RSS or allocation count claim. Awaiting CI and benchmark comparison.

### Index Express I — sparse topological queue

- Ghost Copy run 46787547465 passed. Median ns/update: 0=269.396, 1024=270.709, 65536=270.718, 1048576=355.703125, 8388608=236.4. Cross-run 8 MiB speedup ~2432.7x; different runners, not controlled paired comparison.
- Store now queues dirty topological ranks rather than scanning every symbol on each transaction. BTreeSet deduplicates shared consumers; rank ordering preserves producer-before-consumer semantics. Added diamond regression test. Full symbol interning and sparse benchmark pending.

### Index Express II

- Index Express I CI 46848847232 passed. Compiled forward/reverse adjacency and derived expressions into dense rank-indexed vectors. Public dependency inspection retains alphabetical ordering; values and expression references remain name-based. Added regression test and sparse benchmark with 10–10000 unrelated nodes, seven samples of 1000 updates. Pending CI; no paired pre-optimization baseline yet.

### Jurassic Arena I

- Separate CI compares release Rod against awk, gawk, sed (text filtering) and jq, jaq (NDJSON filter/project), at 1, 1000 and 100000 records. Seven randomized-order samples per case; exact output checked before and during timing. CSV includes input bytes and output hash; versions and CPU recorded. Measures end-to-end wall time including startup, not isolated processing or RSS. Nushell, aggregation and memory measurements deferred. No speed claims before CI results.

### Jurassic Arena II

- Index Express II run 46850822484 passed; sparse median ns/update for 10/100/1000/10000 unrelated nodes: 558.215/641.07/770.081/831.416. No paired baseline.
- Added NDJSON sum/count against jq and jaq, and text integer sum against awk/gawk. Streaming reducers, exact expected output, same seven randomized samples. 336 timed executions total. Average and Nushell deferred. First Jurassic run was still building when this block began.

### Jurassic Arena I — measured results

Run 46851015630 succeeded; all 147 timed executions matched expected bytes. Median ms at 1/1000/100000 records: NDJSON Rod 1.039859/2.087384/80.241842, jq 1.890126/3.544666/88.024654, jaq 2.334585/5.453580/201.217714. Text Rod .853954/1.651019/60.374955, awk 1.137723/1.228971/9.039215, gawk 1.158794/1.221352/9.098122, sed .872224/.982944/10.054347. Rod wins measured NDJSON cases, loses large text case to awk by 6.68x. Synthetic fixtures only; text predicates equivalent on fixture but not arbitrary input. Profile record construction, expression evaluation and output flushing before optimizing. Aggregation run 46851450371 dispatched.

### Fast Lane I

- Streaming filter/map now borrow the record through evaluate_record instead of allocating a BTreeMap scope for each stage and record. Existing output flushing is deliberately unchanged to preserve live streaming semantics. Existing stream tests cover text/CSV/NDJSON and early termination. Pending CI and paired benchmark; record objects and referenced strings still allocate/clone.

### Buffered Beast

- Fast Lane I and Jurassic II CI passed (46851775450 and 46851450371). Added opt-in `rod --stream --buffered` with 64 KiB output buffer, explicit final flush including valid prefix on input error, default immediate mode preserved. Added parity regression and paired buffered/unbuffered CLI cases (378 timed runs). `rodtui lang query` remains immediate. First-output latency not yet measured.

### Naked String I

- Buffered Beast CI passed (46865769398, 46865777439). At 100k records median ms immediate/buffered: NDJSON 61.169973/37.461837; text 53.183036/27.894396. Same runner jq 80.243425, awk 8.190242.
- Added exact AST specialization for text/raw filter(contains(.line, literal)) |> map(.line), reusing bounded line buffer and borrowed UTF-8, with shared line decoder and generic fallback. Added differential tests for empty/Unicode/escaped literals and CRLF. No new performance claim until CI. Other pipelines remain generic.

### Performance reference

See [Performance · Behind the Tent](performance.md) for architecture history, reproducible commands, measured results, caveats and outstanding work. Update alongside this working log for each performance block.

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

Marathon / First Blood run 46870872815 passed. At 1M records, NDJSON filter/project median ms / KiB: Rod buffered 228.368 / 4728, Rod immediate 412.819 / 4636, jq 803.198 / 3468, jaq 1547.345 / 12768. Text buffered 35.672 ms vs awk 70.704 ms. NDJSON sum Rod 235.040 ms vs jq 686.128 and jaq 749.255. First visible line median ms: Rod 0.948195, jq unbuffered 2.105926, jaq 2.600313; Rod buffered 0/7 visible within 2s. Nushell 0.105.0 added to filter workloads, materialized string join for exact output, including empty output. Installation and syntax await CI; no Nushell performance claim yet.

### Function Factory I

Prioritize jq-inspired native functions with JS familiarity. Added keys, values, type, abs, starts_with, ends_with, has, get, default. Object order is sorted; default is eager and null-only (not jq false-or-null); missing get returns null; has distinguishes present null. Negative array indices are unsupported. Function benchmarks compare equivalent fixtures with jq/jaq and publish root benchmarks.md after validated CI, refusing stale source commits. Full Jurassic Arena remains available manually. New results pending.

### Object Magic II

Added entries/from_entries (key/value records), pick/omit (array of string keys), merge (shallow, right wins), set/del (literal top-level key). All return new objects; missing keys ignored by pick/omit/del, duplicate entries last wins. Example: `rod 'pick(["name"]) |> set("active", true)'`. Seven new jq/jaq fixtures; previous Function Benchmarks run 46878138699 passed and automatically published root benchmarks.md. Full Jurassic Arena now dispatch-only. New validation pending.

### Array Wonderland I

Object Magic II run 46878819398 passed. Added first/last/at (null on missing), slice (exclusive end, clamped negative indices), flatten (one level), compact (null only), unique (stable, null/bool/int/string keys only), chunk (positive size), zip (shortest input), concat. Ten functions, owned collection operations, type inference and comparative fixtures. Example: `rod 'compact() |> unique() |> chunk(2)'`. Full validation pending.

### String Symphony I

Twelve new string helpers: substring, index_of, last_index_of, repeat, pad_start/end, trim_start/end, replace_first, chars, lines, capitalize. Unicode scalar indexing (not graphemes/UTF-16), missing search -1, substring clamps and swaps endpoints, lines follows Rust str::lines. Repeat/padding growth bounded to 8 MiB (padding conservative worst-case UTF-8). Case conversion helpers deferred. Run `bash examples/rodlang/string-symphony.sh` after release build. Comparative fixtures use equivalent outputs, some jq expressions fixture-specific. CI pending.


### Error Couture III

Query diagnostics now run semantic preflight before evaluation. Unknown builtin typos are reported against the exact call span, use the same E0401 query-facing code, and suggest only the nearest function name without inventing arguments. Syntax/runtime diagnostics share one renderer against the original user expression, and the standalone `rod` binary uses the non-buffered wrapper so release builds remain warning-free.


### Signature Boutique I

Builtin metadata now lives in `crates/rodlang/src/builtin.rs`. The registry is the source of truth for builtin name, family, implicit-input-aware arity, parameter names/types, return type, runtime validation, type checking, typo candidates and user-facing signatures.

Examples include `pad_start(width: int, fill: string) -> string` and `chunk(size: int) -> array`. Query mode now runs semantic and type preflight before evaluation, so a literal type error can point at the exact argument and show the official signature in Help. Overloaded inputs that cannot yet be expressed precisely remain `any` in the first registry version.

Run `bash examples/rodlang/signature-boutique.sh` after building the release binary.


### Semantic Highlighting I

RodLang already uses `tree-sitter-highlight` for lexical source highlighting. Semantic terminal rendering now adds a second layer based on evaluated `Value` types. Strings, integers, floats, booleans, nulls, object keys and punctuation have distinct shared palette tokens. Human-facing JSON is colored only when stdout is a TTY and `NO_COLOR` is absent; redirected or piped output stays byte-clean JSON. The palette is centralized in `palette.rs` and rendered through `anstyle`, avoiding duplicated raw ANSI definitions.

This is intentionally closer to an inspector than a token colorizer: integer and float values can receive different colors even though both are JSON numbers. Source-level inferred-type overlays for references and expressions remain the next semantic-highlighting phase.


### The Guillotine I

Jurassic Arena run 46920607853 passed at source `993618ce9dc541cbee47d256f54b3ffdbc3c2dee`. The Guillotine now measures isolated process baseline with 15 randomized samples, GNU time peak RSS, binary size and exact-output validation before the full arena.

Median process baselines on the same runner:

| Case | Engine | Median ms | Peak RSS KiB | Binary bytes |
| --- | ---: | ---: | ---: | ---: |
| `--version` | Rod | 1.784376 | 3328 | 6,267,384 |
| `--version` | jq | 1.872767 | 2728 | 30,952 |
| `--version` | jaq | 2.055347 | 5660 | 7,273,736 |
| one NDJSON record | Rod | 2.137318 | 4612 | 6,267,384 |
| one NDJSON record | jq | 3.349648 | 3460 | 30,952 |
| one NDJSON record | jaq | 3.272109 | 11352 | 7,273,736 |

First Blood in the same run measured first visible line medians of Rod 1.274222 ms, jq 2.345063 ms and jaq 1.996650 ms; buffered Rod intentionally produced no visible line before EOF in all seven samples. Cold start is therefore not the current optimization target. Rod uses more peak RSS than jq in these tiny process cases, so memory/allocation profiling remains more useful than splitting the CLI purely to chase startup.

The CI Rod binary is a dynamically linked PIE, not stripped, and links only the normal system runtime libraries reported by `ldd` (libgcc_s, libc and loader). The package-level `cargo tree` still lists TUI/REPL dependencies but does not prove they are linked into the standalone `rod` binary. A controlled strip/size experiment is reasonable later; no runtime or RSS gain is assumed.

Nushell 0.105.0 is now validated with explicit `--stdin` for `nu -c`. At 1M records in this run, NDJSON filter/project median was Rod buffered 274.892 ms / 4720 KiB versus jq 903.524 ms / 3476 KiB, jaq 2288.328 ms / 12764 KiB and Nu 3846.415 ms / 144452 KiB. Text filter median was Rod buffered 41.883 ms / 4604 KiB versus awk 85.942 ms / 4188 KiB and Nu 1238.961 ms / 127020 KiB. These are fixture-specific same-run results, not general language rankings.


### Heap Hunter I / Output Needle I

Heap Hunter run 46927888642 established the allocation baseline with an isolated DHAT harness, leaving the production `rod` allocator untouched. Three samples were collected at 1, 1k and 10k records for buffered NDJSON filter/project, NDJSON sum and the fused text filter.

The important result is shape, not profiler wall time: live heap stayed flat as record count increased. At 10k records, NDJSON filter/project peaked at 77,841 bytes and ended at 9,237 live bytes; NDJSON sum peaked at 77,643 and ended at 9,226. Text filter peaked at 77,431 and ended at 9,227. Between 1k and 10k records the peak did not increase at all.

Before the output fix, incremental allocation cost from 1k to 10k was:

| Workload | Allocations / record | Bytes / record |
| --- | ---: | ---: |
| NDJSON filter/project | 3.5 | 699 |
| NDJSON sum | 3.0 | 635 |
| Fused text filter | 0 | 0 |

The extra 0.5 allocation in filter/project corresponded exactly to one `serde_json::to_vec` staging allocation for each emitted record. Replacing it with `serde_json::to_writer` in commit `b4d87895` removed 5,000 allocations and 640,000 allocated bytes from the 10k-record filter fixture, exactly one allocation and 128 bytes per emission. The final sum emission likewise dropped one fixed 128-byte allocation.

Post-fix Heap Hunter run 46928869836 converged both NDJSON workloads to approximately 3.0 allocations and 635 incremental bytes per input record, with unchanged peak heap. Function Benchmarks run 46928852803 passed all language tests and byte-equivalence checks after the change.

The remaining NDJSON churn is now the next target. The native JSON visitor builds each object into a `BTreeMap<String, Value>`; the measured three-allocation-per-record shape is consistent with owned object-key strings plus object storage. This is a hypothesis about allocation call sites, not yet a call-stack proof. The next experiment should profile or specialize compiled field pipelines so they can decode only required fields while preserving the generic fallback and duplicate-key semantics.


### Regex Cabaret I

Ten text-processing builtins are now part of the central signature registry:

- `test(pattern)` returns whether a regex matches.
- `match(pattern)` returns the first full match or `null`.
- `match_all(pattern)` returns all non-overlapping full matches.
- `capture(pattern)` returns named capture groups as an object, with unmatched optional groups as `null`.
- `regex_replace(pattern, replacement)` replaces all matches and supports `$1` / `$name` replacement references.
- `regex_split(pattern)` splits on regex matches.
- `snake_case()`, `camel_case()`, `pascal_case()` and `kebab_case()` use Unicode-aware word boundaries from `heck`.

Regexes use Rust's `regex` engine, so searches are bounded rather than backtracking-explosive; look-around and backreferences are intentionally unsupported. Patterns are limited to 64 KiB. Invalid patterns surface through normal RodLang runtime diagnostics instead of raw crate errors.

Function Benchmarks run 46931844815 passed unit tests, release build and equivalent jq/jaq output validation for all six comparable regex functions. Median wall times including startup/I/O were: capture 1.325 ms, match 1.105 ms, match_all 1.054 ms, replace 1.095 ms, split 1.107 ms and test 1.190 ms. Case conversion behavior is covered by unit tests rather than synthetic jq rewrites.

Run `bash examples/rodlang/regex-cabaret.sh` after installing Rod. See [Regex Cabaret](regex.md) for contracts and examples.


### Math Wonderland I

Math helpers live in `math.rs` and use the central builtin signature registry. Scalar helpers: `round`, `floor`, `ceil`, `trunc`, `sqrt`, `pow`, `log`, `clamp` and `range`. Collection helpers: `min`, `max`, `median`, `variance`, `stddev` and `percentile`.

The statistics contract is explicit: variance is population variance, percentile uses 0–100 with linear interpolation, empty numeric collections return `null`, and statistical calculations use `f64`. Range end is exclusive, negative steps are supported, step zero is invalid, and generation is capped at one million items per call.

See [Math Wonderland](math.md) for the full semantics and run `bash examples/rodlang/math-wonderland.sh` after installing `rod`.

### Array Functional Wonderland I

Predicate expressions use the same record scope as filter. Examples with input `[{"n":1},{"n":3}]`:

| Expression | Result |
| --- | --- |
| `find(.n > 1)` | `{"n":3}` |
| `find_index(.n > 1)` | `1` |
| `some(.n > 1)` | `true` |
| `every(.n > 1)` | `false` |
| `partition(.n > 1)` | `[[{"n":3}],[{"n":1}]]` |

Find returns null when absent; find_index returns -1 and uses zero-based indices. Some returns false on empty arrays, every returns true. Partition preserves order within both groups. Find, find_index, some and every short-circuit. Predicates must return booleans.

Signed numeric literals are supported, including descending ranges. Square root and logarithm report explicit domain errors.


## CLI-first functional language roadmap (2026-12-04)

Product decision: prioritize the standalone `rod` CLI and composable data transformations over general-purpose scripting. Existing record-scope predicates (find, find_index, some, every, partition) remain supported; extend the existing registry, parser and evaluator rather than duplicating them.

### Planned, not yet validated

- P0: expression callbacks `n => n * 2`, multiple parameters `(acc, n) => acc + n`, map/filter/reduce, implicit record expressions, nested calls and pipeline composition. Reuse existing implementations where present.
- P1: complete functional collection coverage (flat_map, group_by, sort_by, scan and existing predicate operations); external immutable bindings via `--arg` and `--argjson`.
- P2: optional immutable `let` bindings for one-liners. Defer mutable variables, general lexical blocks, declared functions and complex closures. Callback parameter bindings are internal implementation details.
- Proposed examples: `reduce((acc, n) => acc + n, 0)`, `filter(.age >= 18) |> map(.name)`, `map({name: .name, total: .price * .quantity})`.

### Differentiation from jq

Prioritize familiar syntax, explicit collection versus stream semantics, predictable missing/null behavior, consistent signatures, actionable source-span diagnostics, type inference where possible, builtin discovery, semantic highlighting, formatting and pipeline inspection. Explore exact numeric representations, multiple data formats, bounded-memory streaming, optional parallelism and reproducible performance comparisons. Do not claim superiority without equivalent-output benchmarks and memory measurements. Preserve jq/jaq interoperability for advanced filters. Treat streaming, precision and parallel execution as explicit contracts rather than silent behavior changes.

Acceptance: end-to-end CLI examples with stdin, nested callbacks, accumulator initial values, empty arrays, type errors, exit codes and output equivalence. Validate locked workspace tests and release builds on Orb. Track planned, implemented and validated separately.
