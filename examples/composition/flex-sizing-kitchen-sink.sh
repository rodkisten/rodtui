#!/usr/bin/env bash
set -euo pipefail
# Usa a largura real do terminal, limitada a 60 células.
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"
width=$(tput cols 2>/dev/null || printf 40)
(( width > 60 )) && width=60
# Distribui espaço em proporção 1:2:3.
{
 for weight in 1 2 3; do
  "$bin" text "$weight" --flex-basis 0 --flex-grow "$weight" --border rounded --emit
 done
} | "$bin" row --width "$width" --height 3 --gap 1 --static
# Reduz bases maiores que o espaço disponível.
{
 "$bin" text A --flex-basis 40 --flex-shrink 1 --border rounded --emit
 "$bin" text B --flex-basis 40 --flex-shrink 2 --border rounded --emit
} | "$bin" row --width "$width" --height 3 --gap 1 --static
