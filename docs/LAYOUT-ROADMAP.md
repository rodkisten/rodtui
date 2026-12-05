# Layout roadmap

## Current baseline · 2026-12-05

PR [#4](https://github.com/rodkisten/rodtui/pull/4) is merged into main at [d834760](https://github.com/rodkisten/rodtui/commit/d83476057eb57accbdaab093b1e4242219af1923). The public Rust SDK, declarative IR, composition engine, native widget CLI, shared styles and responsive layout engine coexist with RodLang and legacy commands. The PR passed formatting, Clippy, Rust tests, PTY and release build. Orb verified 103 tests on the merged revision (job `73897409-0fce-4a2d-8a56-cf286a1357b3`, 17.239 s). The [main CI](https://github.com/rodkisten/rodtui/actions/runs/47554264223) was still running at the last recorded check. Full widget parity, stable releases and exhaustive interactive validation are not claimed.

## Next priorities

1. Audit widget option parity across CLI, JSON/YAML and SDK; add executable examples.
2. Unify interaction, focus, state and keybindings while preserving legacy behavior.
3. Extend RodLang callbacks and collection operators with regression tests.
4. Improve live data, bounded streaming, cancellation and effects.
5. Publish verified documentation/playground and checksum-verified releases.

Configuration baseline: validate/check, convert, fmt, fmt --check, explain and menu diagnostic batches. Deferred: source-preserving edits, automatic fixes, language server, full multi-error flow validation and semantic source mapping.

Next: recursive row/column layout, fixed/min/max/ratio/fill constraints, responsive breakpoints, text and panel widgets, list/table, focus traversal, scrolling, tabs, split panes, overlays, progress and charts. JSON and YAML share typed contracts. Use Ratatui and existing terminal lifecycle; keep stdout reserved for results. Each milestone includes complex fixtures and tests.
