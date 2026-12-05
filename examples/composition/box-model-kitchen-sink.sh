#!/usr/bin/env bash
set -euo pipefail
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"
for align in stretch start center end; do
  printf '\n=== %s ===\n' "$align"
  {
    "$bin" text Orb --border rounded --height 3 --emit
    "$bin" text Jardim --border rounded --height 4 --align-self end --emit
    "$bin" text Rodtui --border rounded --height 5 --emit
  } | "$bin" row --align-items "$align" --height 8 --width 48 --gap 1 --static
done
{
  for name in Orb Jardim Rodtui Rodlog; do
    "$bin" text "$name" --border rounded --emit
  done
} | "$bin" grid --columns 2 --auto-rows auto --row-gap 2 --column-gap 1 --width 48 --static
