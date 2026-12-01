#!/usr/bin/env bash
set -euo pipefail
# Detecta a largura real e limita a composição a 36 células.
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"
width=$(tput cols 2>/dev/null || printf 36)
if (( width > 36 )); then width=36; fi
# Compara a ordem visual das linhas mantendo a ordem lógica dos componentes.
for mode in wrap wrap-reverse; do
 printf '\n=== %s ===\n' "$mode"
 { for name in Orb Jardim Rodtui Rodlog Uai Shell; do
 "$bin" text "$name" --width 12 --height 3 --border rounded --emit
 done; } | "$bin" row --width "$width" --height 14 --flex-wrap "$mode" --align-content start --row-gap 1 --column-gap 1 --static
done
# Deriva a altura a partir da largura em células.
"$bin" text Ratio --width 12 --aspect-ratio 2/1 --border rounded --emit | "$bin" row --width "$width" --height 8 --justify start --static
