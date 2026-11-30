#!/usr/bin/env bash
# Interrompe o script se um comando falhar ou uma variável estiver indefinida.
set -euo pipefail
# Cada argumento --widget contém tamanho e objeto JSON; aspas simples preservam $state.
# Prefere o binário recém-instalado; RODTUI_BIN permite testar outro executável.
"${RODTUI_BIN:-$HOME/.local/bin/rodtui}" layout --mouse --gap 1 \
  --state 'details=true' \
  --widget '3:{"type":"button","id":"toggle","label":"Toggle","on":{"activate":[{"toggle":"details"}]}}' \
  --widget '1:{"type":"text","text":"Visibility","bind":"$state.details"}' \
  --child '{"size":{"fill":1},"visible":"$state.details","node":{"type":"list","id":"projects","items":["Orb","Jardim","rodtui"]}}' \
  "$@"
