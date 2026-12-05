# RodMotion showcase

Run `cargo run --locked --bin rodtui -- render examples/motion/showcase.json --viewport fullscreen`. Press 1 for dissolve (native coalesce), 2 for foreground fade from black, 3 for reveal (currently a coalesce alias), R to replay, Esc or q to exit. These shortcuts apply to animated root documents. Reduced motion disables shortcuts and effects. All five declared easing curves map to native TachyonFX interpolation. Static rendering bypasses motion. The dashboard remains read-only; composition and FPS instrumentation are pending.
