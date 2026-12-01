#!/usr/bin/env bash
set -euo pipefail

# Usa o binário instalado diretamente para evitar o shim antigo do Mise.
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"

# Shapes nativos, layers e mudança de marker dentro do mesmo Canvas.
"$bin" canvas \
  --x-bounds 0,100 --y-bounds 0,60 \
  --marker braille \
  --background-color '#101014' \
  --shape-json '{"type":"rectangle","x":5,"y":5,"width":90,"height":50,"color":"muted","layer":0}' \
  --shape-json '{"type":"filled-line","x1":10,"y1":10,"x2":45,"y2":42,"fill_to_y":5,"color":"info","layer":1}' \
  --shape-json '{"type":"circle","x":70,"y":30,"radius":15,"color":"warning","marker":"octant","layer":2}' \
  --shape-json '{"type":"points","coords":[[20,20],[30,25],[40,18],[50,35]],"color":"success","marker":"half-block","layer":3}' \
  --shape-json '{"type":"label","x":8,"y":56,"text":"RodTUI Canvas","color":"foreground","bold":true,"layer":4}' \
  --width 44 --height 16 --static --ansi

# Mapa nativo em alta resolução.
"$bin" canvas \
  --x-bounds=-180,180 --y-bounds=-90,90 \
  --marker braille --map-resolution high \
  --shape-json '{"type":"map","color":"muted"}' \
  --shape-json '{"type":"label","x":-45,"y":-20,"text":"BR","color":"success","bold":true,"layer":1}' \
  --width 48 --height 16 --static --ansi

# Confere a representação declarativa.
"$bin" canvas --marker octant --background-color '#101014' --shape-json '{"type":"circle","x":50,"y":50,"radius":20,"color":"primary","layer":2}' --emit
