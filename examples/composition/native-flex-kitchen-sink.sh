#!/usr/bin/env bash
set -euo pipefail
# Use the installed binary unless a test explicitly supplies another executable.
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"
# Fixed child sizes leave spare space so each native distribution is visible.
for mode in legacy start center end space-between space-around space-evenly; do
  printf '\n=== %s ===\n' "$mode"
  {
    "$bin" text A --border rounded --emit
    "$bin" text B --border rounded --emit
    "$bin" text C --border rounded --emit
  } | "$bin" row --sizes 6,6,6 --justify "$mode" --width 40 --height 3 --static
done
