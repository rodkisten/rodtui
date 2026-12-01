#!/usr/bin/env bash
set -euo pipefail
# Usa o executável atualizado, sem depender dos shims do Mise.
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"
# Compara as duas direções com a mesma série e escala.
for direction in left-to-right right-to-left; do
  "$bin" sparkline --data 1,3,2,7,4,8,2 --max 8 --direction "$direction" --width 12 --height 3 --static --ansi
done
# Confere a propriedade persistida no documento.
"$bin" sparkline --data 1,3,2 --direction right-to-left --emit
