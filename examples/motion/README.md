# RodMotion showcase

Run `cargo run --locked --bin rodtui -- render examples/motion/showcase.json --viewport fullscreen`.

Keys: 1 dissolve/coalesce, 2 foreground fade from black, 3 top-to-bottom sweep, 4 left-to-right slide, 5 parallel coalesce and fade, 6 sequential coalesce then fade, R replay, Esc/q exit. JSON/YAML effect names: `dissolve`, `fade-in`, `reveal`, `slide-in`, `parallel`, `sequence`. Parallel children share the configured duration; sequence splits it into two parts. These are fixed native composition presets, not arbitrary effect trees. Direction, gradient and black starting color are fixed for now. All five easing curves map to TachyonFX. Reduced motion and zero duration skip animation; static rendering bypasses it.
