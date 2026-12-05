#!/usr/bin/env bash
# Interrompe se qualquer comando ou etapa do pipe falhar.
set -euo pipefail
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"
# Cria quatro componentes e configura até quatro colunas responsivas.
tree="$({ for name in Alpha Beta Gamma Delta; do "$bin" text "$name" --emit; done; } | "$bin" grid --columns 4 --min-column-width 12 --gap 1 --emit)"
# Captura cada viewport sem imprimir linhas maiores que o terminal físico.
for width in 12 25 38 80; do
  output="$(printf '%s\n' "$tree" | "$bin" render - --static --width "$width" --height 12)"
  for name in Alpha Beta Gamma Delta; do
    [[ "$output" == *"$name"* ]]
  done
  printf 'OK: %s columns\n' "$width"
done
# Renderiza uma prévia compatível com a largura física.
printf '%s\n' "$tree" | "$bin" render - --static --height 12
