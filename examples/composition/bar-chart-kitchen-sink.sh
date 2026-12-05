#!/usr/bin/env bash
set -euo pipefail

# Usa o binário recém-instalado diretamente para evitar o shim antigo do Mise.
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"

# Forma simples preferida: CSV.
"$bin" bar-chart --bars Build:12,Test:8,Lint:5 --bar-width 4 --bar-gap 1 --bar-set nine-levels --bar-color success --value-color foreground --label-color muted --max 12 --width 28 --height 8 --static --ansi

# Grupos nativos do Ratatui.
"$bin" bar-chart --group 'CI=Build:12,Test:8' --group 'Deploy=Preview:7,Prod:4' --group-gap 3 --bar-width 4 --bar-set three-levels --width 32 --height 10 --static --ansi

# Barras ricas: texto e estilos individuais continuam no mesmo IR.
"$bin" bar-chart --bar-json '{"label":"CPU","value":74,"text_value":"74%","color":"warning","value_color":"foreground"}' --bar-json '{"label":"RAM","value":52,"text_value":"52%","color":"info","label_color":"muted"}' --max 100 --width 24 --height 9 --static --ansi

# Confere a serialização declarativa.
"$bin" bar-chart --bars Build:12,Test:8 --group 'Deploy=Preview:7,Prod:4' --group-gap 2 --bar-set nine-levels --emit
