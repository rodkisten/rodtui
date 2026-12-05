# Roadmap after the initial layout milestone

## RodMotion P0

Timing primitives and standalone animation specification implemented; Root reveal renderer, component IR and native TachyonFX dissolve adapter implemented; validation, easing mapping and remaining effects pending. See [motion reference](motion/README.md).

## Current baseline · 2026-12-05

PR [#4](https://github.com/rodkisten/rodtui/pull/4) is merged into main at [d834760](https://github.com/rodkisten/rodtui/commit/d83476057eb57accbdaab093b1e4242219af1923). The public Rust SDK, declarative IR, composition engine, native widget CLI, shared styles and responsive layout engine coexist with RodLang and legacy commands. The PR passed formatting, Clippy, Rust tests, PTY and release build. Orb verified 103 tests on the merged revision (job `73897409-0fce-4a2d-8a56-cf286a1357b3`, 17.239 s). The [main CI](https://github.com/rodkisten/rodtui/actions/runs/47554264223) was still running at the last recorded check. Full widget parity, stable releases and exhaustive interactive validation are not claimed.

## Next priorities

1. Audit widget option parity across CLI, JSON/YAML and SDK; add executable examples.
2. Unify interaction, focus, state and keybindings while preserving legacy behavior.
3. Extend RodLang callbacks and collection operators with regression tests.
4. Improve live data, bounded streaming, cancellation and effects.
5. Publish verified documentation/playground and checksum-verified releases.

Historical snapshot: 2026-11-30, PR #4, base implementation 7e57e77. The merge gate below was satisfied on 2026-12-05.

## Layout feature freeze

Implemented: native constraints and Flex, responsive grid and auto rows, text overflow, cross-axis alignment, independent gaps, initial intrinsic sizing, weighted grow/shrink/basis, horizontal wrapping and cell aspect ratios. User visually validated alignment, intrinsic sizing and weighted flex. The wrapping commit initially failed compilation (E0609); the validation was moved to LayoutProps in 7e57e77. Rebuild and visual confirmation remain pending. Do not merge before green checks. Layout maintenance only: vertical wrap, auto wrapped height, parent sizes, grapheme handling and complex intrinsic sizing are deferred unless needed to fix a real defect.

## Next milestones (proposed order)

1. **Native widget parity audit**: enumerate Ratatui 0.30 widgets, options, state, style, symbols and text spans; classify each CLI/JSON/YAML/SDK surface and add executable kitchen sinks. Do not count a widget name as full parity.
2. **Interaction and state**: audit existing runtime and renderers; unify focus, keyboard/mouse, selection, editing, scroll and event dispatch. Test keyboard and resize with PTY and deterministic backend.
3. **Reusable application components**: command palette, tree/file explorer, multiline editor, dialogs, forms and tabs; reuse native widgets and established compatible crates where practical.
4. **Live data and jobs**: incremental JSONL, process output, cancellation, bounded buffers, async events and restricted Unix IPC; preserve stdout contract.
5. **Motion and effects**: evaluate native rendering and compatible TachyonFX; deterministic clocks, easing, reduced motion, redraw on demand.
6. **Playground and SDK**: interactive gallery, state/event inspector, schema-driven examples, stable public Rust API and consumer integration.
7. **Distribution and hardening**: verify CI, installer, release artifacts, portability and terminal restoration.

Each milestone must include JSON/YAML parity, educational English Rust comments, actionable diagnostics, kitchen sinks, tests and progress updates. Existing implementations must be audited before adding duplicates. No percentage of Ratatui parity is claimed yet.

## Motion dependency decision

TachyonFX is the selected animation library, subject to compatibility with pinned Ratatui and MSRV. Integrate in the motion milestone, not in widget parity.

## Consumer validation targets

- **rodlog diagnostics:** reproduce diagnostic cards from shared primitives rather than bespoke layout code. Required building blocks include block/card chrome, badge, rich text spans, suggestion rows, output regions, separators, status/footer rows, scrolling, compact responsive density, and expandable details.
- **rodtui itself:** every native widget parity block must ship a static kitchen sink and a declarative JSON/YAML example before being considered covered.

## Root viewport behavior

Interactive application composition now treats content height and terminal viewport height as separate concepts. Fullscreen/inline dashboards may exceed the visible terminal and remain scrollable instead of being destructively compressed. Nested component-specific scrolling remains a separate future concern; root page scrolling must not replace ListState/TableState offsets.
