#!/usr/bin/env bash
# Interrompe em caso de erro, inclusive dentro de pipelines.
set -euo pipefail
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"
# Cria uma árvore NDJSON aninhada usando somente comandos públicos.
tree="$(
  {
    "$bin" text '🦀 Workspace 界' --bold --emit
    {
      "$bin" text Explorer --width 30% --emit
      "$bin" text Editor --width 1fr --emit
    } | "$bin" row --gap 1 --emit
    {
      "$bin" text Alpha --emit
      "$bin" text Beta --emit
      "$bin" text Gamma --emit
      "$bin" text Delta --emit
    } | "$bin" grid --columns 2 --gap 1 --emit
    for pct in 0 25 50 75 100; do
      "$bin" gauge --value "$pct" --label Build --emit
    done
    "$bin" list Orb Jardim rodtui --emit
  } | "$bin" column --gap 1 --border rounded --padding 1 --emit
)"
# Renderiza a mesma árvore em larguras de celular, desktop e casos extremos.
for width in 1 12 32 48 80 120; do
  printf '\n=== %s columns ===\n' "$width"
  printf '%s\n' "$tree" | "$bin" render - --static --width "$width" --height 24
done
# Exercita a versão colorida e o limite de alocação.
printf '%s\n' "$tree" | "$bin" render - --static --ansi --width 48 --height 24
if printf '%s\n' "$tree" | "$bin" render - --static --width 2000 --height 2000; then
  echo 'Expected viewport limit failure' >&2
  exit 1
fi
