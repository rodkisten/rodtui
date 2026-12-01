# Grid row policies

Use `--auto-rows auto` for content-sized tracks, `--auto-rows 4` for fixed tracks, or `--auto-rows 1fr` for flexible tracks. Omission preserves flexible rows. JSON and YAML use `layout.auto_rows` with the same constraint strings. Explicit column templates take precedence over responsive column counts. See `examples/composition/grid-rows-kitchen-sink.sh`.
