#!/usr/bin/env bash
set -euo pipefail

# Usa o executável instalado diretamente para evitar resolução pelo shim antigo.
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"

# Série simples com CSV de pontos.
"$bin" chart --name CPU --kind line --marker braille --points '0:20,1:35,2:31,3:58,4:46' --dataset-color success --x-title time --y-title percent --x-labels 0,2,4 --y-labels 0,50,100 --legend-position top-left --width 40 --height 12 --static --ansi

# Múltiplos datasets simples.
"$bin" chart --dataset 'CPU=0:20,1:35,2:31,3:58' --dataset 'RAM=0:42,1:45,2:50,3:54' --x-title time --y-title percent --legend-position bottom --width 42 --height 12 --static --ansi

# Dataset rico com área, marker e cor independentes.
"$bin" chart --dataset-json '{"name":"requests","kind":"area","marker":"half-block","color":"info","fill_to_y":0,"points":[[0,2],[1,5],[2,4],[3,8]]}' --dataset-json '{"name":"errors","kind":"scatter","marker":"custom:×","color":"destructive","points":[[0,1],[1,0],[2,2],[3,1]]}' --legend-position right --legend-width-constraint '40%' --legend-height-constraint '50%' --x-axis-color muted --y-axis-color muted --width 46 --height 14 --static --ansi

# Confere a representação declarativa.
"$bin" chart --dataset 'CPU=0:20,1:35,2:31' --dataset 'RAM=0:42,1:45,2:50' --legend-position top --emit
