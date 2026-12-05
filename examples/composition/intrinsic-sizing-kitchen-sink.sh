#!/usr/bin/env bash
set -euo pipefail
# Usa o executável instalado, evitando versões antigas no PATH.
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"
# Compara dimensões naturais, Unicode, limites e preenchimento.
{
  "$bin" text Orb --width auto --border rounded --emit
  "$bin" text '界界 🦀' --width auto --border rounded --emit
  "$bin" text Jardim --width auto --min-width 12 --border rounded --emit
  "$bin" text Rodlog --width 1fr --border rounded --emit
} | "$bin" row --width 60 --height 3 --justify start --gap 1 --static
# Exercita a largura natural no eixo transversal.
for align in start center end stretch; do
  printf '\n=== %s ===\n' "$align"
  "$bin" text '🦀 Rodtui' --border rounded --emit | "$bin" column --width 40 --align-items "$align" --static
done
