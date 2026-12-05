# RodMotion showcase

Run `cargo run --locked --bin rodtui -- render examples/motion/showcase.json --viewport fullscreen` in a terminal. The styled dashboard dissolves in over 2200 ms. Press R (or r) to replay and Esc or q to exit. Replay is disabled when RODTUI_REDUCED_MOTION is set. Static rendering does not animate. The dashboard uses the existing declarative panel, row and column layout. Native dissolve uses backend interpolation; effect selection, composition and FPS instrumentation are not yet implemented.
