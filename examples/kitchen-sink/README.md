# Kitchen sink

## Current baseline · 2026-12-05

PR [#4](https://github.com/rodkisten/rodtui/pull/4) is merged into main at [d834760](https://github.com/rodkisten/rodtui/commit/d83476057eb57accbdaab093b1e4242219af1923). The public Rust SDK, declarative IR, composition engine, native widget CLI, shared styles and responsive layout engine coexist with RodLang and legacy commands. The PR passed formatting, Clippy, Rust tests, PTY and release build. Orb verified 103 tests on the merged revision (job `73897409-0fce-4a2d-8a56-cf286a1357b3`, 17.239 s). The [main CI](https://github.com/rodkisten/rodtui/actions/runs/47554264223) was still running at the last recorded check. Full widget parity, stable releases and exhaustive interactive validation are not claimed.

Run `bash examples/kitchen-sink/run.sh data` for automated data assertions, `bash examples/kitchen-sink/run.sh menu` for manual navigation, or `bash examples/kitchen-sink/run.sh menu --fullscreen` to compare terminal modes. `scale` exercises 10,000 menu records. Set RODTUI_BIN to an absolute binary path. Test resize, cancellation, duplicate labels, disabled nodes (currently hidden), Unicode, nested navigation and stdout cleanup manually. Other widgets are not yet covered.
