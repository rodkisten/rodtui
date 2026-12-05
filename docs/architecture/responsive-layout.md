# Responsive layout checkpoints

Static output uses terminal cell widths, not byte counts. Wide glyph continuation cells are skipped when serializing the Ratatui buffer. Intrinsic measurement subtracts actual padding, margin and border widths. Split sizes retain their original child index when visibility changes. Monochrome gauges use filled and empty glyphs and retain the percentage; tiny widths fall back to a truncated percentage. Static viewports are limited to one million cells. File rendering defaults to detected terminal width or 80 when unavailable. Explicit --width and --height remain available on render.

Run `bash examples/composition/responsive-kitchen-sink.sh` for nested rows, grids, Unicode, gauges, ANSI and viewport limits. Full overflow and responsive breakpoint support remain pending.
