#!/usr/bin/env bash
set -euo pipefail

bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"

# Thumb proporcional: 12 unidades visíveis dentro de 100.
"$bin" scrollbar   --orientation vertical-right   --total 100 --viewport-length 12 --position 38   --symbol-set double   --thumb-color primary   --track-color muted   --begin-color info   --end-color info   --height 12 --width 2 --static --ansi

# Skin completamente customizada, sem endcaps.
"$bin" scrollbar   --orientation horizontal   --total 80 --viewport-length 20 --position 30   --thumb-symbol '▓'   --track-symbol '─'   --begin-symbol none   --end-symbol none   --thumb-color success   --track-color muted   --height 1 --width 32 --static --ansi

"$bin" scrollbar --total 50 --viewport-length 10 --position 15 --symbol-set single --emit
