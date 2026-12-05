#!/usr/bin/env bash
set -euo pipefail

# Usa o binário recém-instalado diretamente para evitar o shim antigo do Mise.
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"

# Teste interativo principal.
# ↑/↓, j/k ou ←/→ movem a seleção; Enter encerra; Esc/q cancela.
"$bin" list Alpha Beta Gamma Delta Epsilon   --selected 3   --direction bottom-to-top   --highlight-symbol '▶ '   --highlight-spacing always   --scroll-padding 1   --highlight-fg foreground   --highlight-bg primary   --height 5   --viewport fixed:5

# Renderização determinística separada para validar itens multilinha e repeat_highlight_symbol.
"$bin" list $'build\nunit tests' $'deploy\nproduction'   --selected 1   --repeat-highlight-symbol   --highlight-symbol '» '   --height 5   --static   --ansi

# Confere as propriedades no IR sem abrir terminal.
"$bin" list Alpha Beta   --direction bottom-to-top   --highlight-spacing never   --scroll-padding 2   --emit
