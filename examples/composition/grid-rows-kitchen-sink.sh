#!/usr/bin/env bash
# Falha imediatamente se algum comando ou pipe falhar.
set -euo pipefail
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"
# Compara três políticas de altura usando os mesmos componentes.
for policy in auto 4 1fr; do
  printf '\n=== rows: %s ===\n' "$policy"
  { for name in Orb Jardim Rodtui Rodlog; do
      "$bin" text "$name" --border rounded --emit
    done
  } | "$bin" grid --columns 2 --min-column-width 12 --auto-rows "$policy" --gap 1 --width 30 --height 12 --static
done
# Uma política inválida deve ser rejeitada.
if "$bin" grid --auto-rows invalid --emit </dev/null; then exit 1; fi
