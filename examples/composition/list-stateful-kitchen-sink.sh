#!/usr/bin/env bash
set -euo pipefail
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"

# Lista bottom-to-top com espaço estável de seleção e padding de scroll.
"$bin" list Alpha Beta Gamma Delta Epsilon --selected 3 --direction bottom-to-top --highlight-symbol '▶ ' --highlight-spacing always --scroll-padding 1 --highlight-fg foreground --highlight-bg primary --height 5 --static --ansi

# Multi-line items exercitam o repeat_highlight_symbol nativo.
"$bin" list $'build\nunit tests' $'deploy\nproduction' --selected 1 --repeat-highlight-symbol --highlight-symbol '» ' --height 5 --static --ansi

# IR.
"$bin" list Alpha Beta --direction bottom-to-top --highlight-spacing never --scroll-padding 2 --emit
