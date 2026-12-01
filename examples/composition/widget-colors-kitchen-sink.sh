#!/usr/bin/env bash
set -euo pipefail
# Seleciona o executável instalado, com possibilidade de sobrescrever pelo ambiente.
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"
# Renderiza indicadores com cores independentes.
"$bin" gauge --ratio 0.375 --use-unicode --filled-color '#f59e0b' --width 30 --static --ansi
"$bin" line-gauge --ratio 0.625 --filled-color success --unfilled-color muted --width 30 --static --ansi
# Renderiza abas com destaque personalizado.
"$bin" tabs Orb Jardim Rodtui --highlight-fg '#ffffff' --highlight-bg '#7c3aed' --divider '│' --width 30 --static --ansi
# Verifica a representação fracionária sem valor redundante.
"$bin" gauge --ratio 0.375 --filled-color success --emit
