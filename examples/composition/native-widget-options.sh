#!/usr/bin/env bash
set -euo pipefail
# Usa o binário instalado e uma largura compatível com terminais móveis.
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"
# Exercita valores fracionários e blocos Unicode.
"$bin" gauge --ratio 0.375 --use-unicode --width 30 --height 1 --static --ansi
"$bin" line-gauge --ratio 0.625 --width 30 --height 1 --static --ansi
# Exercita separadores e espaços independentes.
"$bin" tabs Orb Jardim Rodtui --divider '│' --padding-left '[' --padding-right ']' --width 30 --static
# Confere as propriedades serializadas no IR.
"$bin" gauge --ratio 0.375 --use-unicode --emit
"$bin" tabs Orb Jardim --divider '│' --padding-left '[' --padding-right ']' --emit
