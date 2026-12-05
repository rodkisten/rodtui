# 🧰 The Circus Toolbox

## Current baseline · 2026-12-05

PR [#4](https://github.com/rodkisten/rodtui/pull/4) is merged into main at [d834760](https://github.com/rodkisten/rodtui/commit/d83476057eb57accbdaab093b1e4242219af1923). The public Rust SDK, declarative IR, composition engine, native widget CLI, shared styles and responsive layout engine coexist with RodLang and legacy commands. The PR passed formatting, Clippy, Rust tests, PTY and release build. Orb verified 103 tests on the merged revision (job `73897409-0fce-4a2d-8a56-cf286a1357b3`, 17.239 s). The [main CI](https://github.com/rodkisten/rodtui/actions/runs/47554264223) was still running at the last recorded check. Full widget parity, stable releases and exhaustive interactive validation are not claimed.

## RodLang CLI baseline

The `rod` executable supports native pipelines, nested collection expressions, regex and math, `map`, `filter`, `flat_map`, `reduce`, `scan`, `group_by`, `sort_by` and `index_by`. Reducers use `$acc` and `.` rather than JavaScript arrow callbacks. Example: `echo '[1,2,3]' | rod 'reduce($acc + ., 0)'` returns `6`. Run `bash examples/rodlang/kitchen-sink.sh` after installing the current binary. Arrow callbacks and general lexical variables remain roadmap items; the shell kitchen sink is not included in the recorded 103-test count.

Prefer mature third-party libraries over bespoke infrastructure. Evaluate maintenance, license, MSRV (currently Rust 1.88 in RodTUI), security, binary size, performance and API compatibility before adoption. Pin compatible versions and commit the lockfile. Candidates below are not claims of installation or verified compatibility.

| Act | Candidates |
| --- | --- |
| 🎪 Syntax | Tree-sitter, tree-sitter-highlight |
| 🎯 Diagnostics | Ariadne or Miette, strsim |
| 🎟️ CLI | Existing Clap |
| 🧩 Semantics | Salsa when justified, IndexMap, Petgraph; Rowan only if a separate lossless tree is needed |
| 🤹 Runtime | Tokio, Serde, existing jaq |
| 🎡 Dev mode | notify, reedline |
| 🎩 Editor | tower-lsp-server, CodeMirror 6, Lezer or Tree-sitter adapter |
| 🧪 Testing | insta, proptest, criterion, cargo-fuzz, cargo-nextest |
| 🛡️ Supply chain | cargo-deny, cargo-audit |
| 🎨 Docs | Astro Starlight, Shiki |

## 📚 Rust learning conventions

Write didactic Brazilian Portuguese comments in Rust source, especially around ownership, borrowing, lifetimes, traits, generics, enums, pattern matching, error propagation, concurrency and architectural trade-offs. Explain why a design is chosen and what the compiler guarantees. Avoid redundant comments that merely translate an obvious statement. Keep identifiers and CLI messages in English. Public examples should be runnable and tests should explain the behavior being protected.

## 🎯 Acceptance gates

Every feature includes documentation, examples, diagnostics and tests. Run cargo test --workspace, cargo fmt checks and cargo clippy --workspace --all-targets -- -D warnings. Measure before claiming performance gains. Never implement a second parser or renderer merely for convenience. Keep JSON/YAML compatibility. External execution must be explicit; imports and static tooling must not execute user programs.

## 🎫 Adoption sequence

Start with Tree-sitter, rich diagnostics, existing Clap/Serde and focused tests. Add async runtime and editor tooling when the corresponding features land. Introduce semantic incremental frameworks only after profiling the simpler query architecture. Record rejected alternatives and reasons.
