# RodMotion

P0 foundation: public Rust module `rodtui::motion`. Root-level reveal is implemented in the interactive renderer; other effects and dedicated CLI flags remain pending.

## Backend dependency

TachyonFX is pinned to 0.25.2 with default std/DSL features and std-duration. It shares ratatui-core 0.1.2 with Ratatui 0.30.2. Native effect execution and MSRV verification remain pending.

## Timing API

`Timing { duration_ms: u32, easing: Easing }` accepts JSON and YAML through Serde. Default easing is `cubic-out`. Unknown fields and negative durations are rejected. `sample(elapsed: Duration, reduced_motion: bool)` returns normalized progress; `finished` reports completion. Zero duration and reduced motion resolve immediately. Curves: linear, cubic-in, cubic-out, cubic-in-out, sine-in-out. NaN progress resolves to zero; other inputs are clamped.

```rust
use rodtui::motion::{Timing, Easing};
use std::time::Duration;
let timing = Timing { duration_ms: 400, easing: Easing::Linear };
assert_eq!(timing.sample(Duration::from_millis(100), false), 0.25);
```

Run `cargo test --locked motion::tests`. TachyonFX compatibility, renderer integration, component IR integration and CLI/RodLang syntax remain pending.

## Animation specification

The standalone SDK type `AnimationSpec` contains `effect: Effect` and `timing: Timing`. Supported identifiers are `fade-in`, `dissolve`, and `reveal`. Root reveal uses the existing buffer implementation; dissolve uses a reversed native TachyonFX dissolve. Fade-in remains reserved. Native dissolve currently uses the backend default interpolation; the easing field is not yet mapped. Try `cargo run --locked --bin rodtui -- render examples/motion/dissolve.yaml --viewport fullscreen` in a controlling terminal. Press q to exit. Static output bypasses motion. Unknown effects and fields are rejected.

```yaml
effect: fade-in
timing:
  duration_ms: 300
  easing: cubic-out
```

The equivalent JSON is `{"effect":"fade-in","timing":{"duration_ms":300,"easing":"cubic-out"}}`. Round-trip coverage is included in `motion::tests`.
