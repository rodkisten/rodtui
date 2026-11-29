# Mouse interaction

Run `rodtui layout examples/kitchen-sink/fixtures/reactive-dashboard.yaml --mouse` in fullscreen. Click a visible list/table row to focus and select it. Wheel events move selection within the hovered list/table. Scroll offsets persist between redraws. Mouse reporting is opt-in and restored on exit using a drop guard. Inline mode and tab hit testing are not supported yet. SSH clients must forward mouse events.
