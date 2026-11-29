# Layout engine

`rodtui layout FILE` renders a static recursive dashboard. `--inline --height 20` uses an inline viewport; `--dry-run` validates without a terminal. Escape or q exits; Ctrl+C cancels. Nodes: row, column, panel, text, spacer, divider. Child sizes: fixed, percent, min, max, fill. JSON and YAML supported. No focus or dynamic state yet.
