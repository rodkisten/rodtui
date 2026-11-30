#!/usr/bin/env bash
# Exemplo 2: Composição aninhada usando blocos `{ ... }` em Bash/Zsh.
# Demonstra layouts combinados (column -> row -> widgets) com constraints em % e fr.
set -euo pipefail

BIN="${RODTUI_BIN:-rodtui}"

# O bloco interno gera dois painéis lado a lado e emite o `row` já composto como uma única linha NDJSON.
# O `column` externo recebe o cabeçalho, a linha composta e o rodapé na ordem exata de emissão.
{
  "$BIN" text "Workspace" --bold --class "fg-primary" --emit
  {
    "$BIN" text "Explorer" --border rounded --width 30% --emit
    "$BIN" text "Editor" --border rounded --width 1fr --emit
  } | "$BIN" row --gap 1 --emit
  "$BIN" text "Ready" --fg muted --emit
} | "$BIN" column \
      --border rounded \
      --padding 1 \
      --render \
      "${@:---static}"
