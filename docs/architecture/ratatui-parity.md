# Ratatui parity

## Current baseline · 2026-12-05

PR [#4](https://github.com/rodkisten/rodtui/pull/4) is merged into main at [d834760](https://github.com/rodkisten/rodtui/commit/d83476057eb57accbdaab093b1e4242219af1923). The public Rust SDK, declarative IR, composition engine, native widget CLI, shared styles and responsive layout engine coexist with RodLang and legacy commands. The PR passed formatting, Clippy, Rust tests, PTY and release build. Orb verified 103 tests on the merged revision (job `73897409-0fce-4a2d-8a56-cf286a1357b3`, 17.239 s). The [main CI](https://github.com/rodkisten/rodtui/actions/runs/47554264223) was still running at the last recorded check. Full widget parity, stable releases and exhaustive interactive validation are not claimed.

Pinned dependency: Ratatui 0.30.2 (exact Cargo pin). Functional parity is a goal, not a completed claim.

| Area | Status |
|---|---|
| Native Length, Percentage, Ratio, Min, Max, Fill | IR mapping exists |
| Native Flex modes | CLI and IR exposed; user exercised layout |
| Responsive grid, auto rows, cross-axis alignment, intrinsic sizing, weighted flex | Rodtui extensions; user exercised initial examples |
| Horizontal wrapping and cell aspect ratio | Implemented; corrected compilation error; revalidation pending |
| Sparkline | Direction, max, native three/nine-level sets, absent samples/symbol/style exposed; per-bar styles and custom Set pending |
| Gauge/LineGauge | Ratio/percent semantics, native default labels, rich Span/Line labels, unicode Gauge precision, independent widget/filled/unfilled styles and LineGauge symbols exposed |
| BarChart | Native Bar/BarGroup rendering, groups, gaps, direction, bar sets, global styles and per-bar text/styles exposed; fine-grained Line styling audit pending |
| Chart/Dataset/Axis | Multiple datasets, line/scatter/bar/area, fill baseline, all current markers, colors, bounds, labels/alignment, legend positions and legend constraints exposed; rich Line styling remains pending |
| Canvas | Native line, FilledLine, rectangle, circle, points, labels, maps, layers, background color, map resolution and all 0.30.2 marker families exposed; custom Shape trait remains Rust-SDK-only by design |
| List/ListState | Direction, stateful row selection/offset, highlight symbol/spacing, repeat symbol, scroll padding, selection colors and rich multi-line/styled ListItem content exposed |
| Table/TableState | Stateful rows, selected column/cell highlighting, widths, footer, column spacing, flex, highlight symbol/spacing, offset persistence, rich Row/Cell spans, row height and margins exposed across declarative and interactive CLI surfaces |
| Calendar/Monthly | Month/weekdays/surrounding visibility and styles, today style, CalendarEventStore rich events and default date styling exposed; custom DateStyler remains Rust-SDK-only by design |
| Scrollbar/ScrollbarState | All orientations, content/viewport/position state, single/double symbol sets, custom thumb/track/endcaps and independent styles exposed |
| Paragraph/Text | Plain and rich Lines/Spans, alignment, wrap/trim, native x/y scroll and standard text modifiers exposed; rendered-line-info feature remains intentionally disabled |
| Block | Borders/padding plus simple title position/style and multiple rich top/bottom aligned titles exposed; custom BorderSet remains pending |
| Tabs | Rich Line titles, optional selection, highlight style, rich Span divider, rich Line left/right padding and interactive selection exposed |
| Widget options, styles, text spans, stateful rendering, buffers, backend capabilities | Detailed per-option inventory pending |

Next: audit the pinned API against CLI, JSON, YAML and SDK, recording missing options and test evidence. Layout extensions are not native Ratatui features. See [roadmap](../ROADMAP.md).
