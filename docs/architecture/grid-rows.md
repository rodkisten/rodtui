# Grid row policies

Use `--auto-rows auto` for content-sized tracks, `--auto-rows 4` for fixed tracks, or `--auto-rows 1fr` for flexible tracks. Omission preserves flexible rows. JSON and YAML use `layout.auto_rows` with the same constraint strings. Explicit column templates take precedence over responsive column counts.

Fixed tracks contribute their declared height to automatic viewport measurement. A two-cell track with top and bottom borders intentionally clips its content; use at least three cells or auto. Relative tracks require available space to distribute; use an explicit viewport height for predictable results.

See `examples/composition/grid-rows-kitchen-sink.sh`. Regression coverage checks natural heights for auto and fixed tracks.
