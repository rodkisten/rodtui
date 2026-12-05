# RodMotion

P0 foundation: public Rust module `rodtui::motion`. No terminal effects or CLI flags are implemented yet.

## Timing API

`Timing { duration_ms: u32, easing: Easing }` accepts JSON and YAML through Serde. Default easing is `cubic-out`. Unknown fields and negative durations are rejected. `sample(elapsed: Duration, reduced_motion: bool)` returns normalized progress; `finished` reports completion. Zero duration and reduced motion resolve immediately. Curves: linear, cubic-in, cubic-out, cubic-in-out, sine-in-out. NaN progress resolves to zero; other inputs are clamped.

```rust
use rodtui::motion::{Timing, Easing};
use std::time::Duration;
let timing = Timing { duration_ms: 400, easing: Easing::Linear };
assert_eq!(timing.sample(Duration::from_millis(100), false), 0.25);
```

Run `cargo test --locked motion::tests`. TachyonFX compatibility, renderer integration, animation IR and CLI/RodLang syntax remain pending.
