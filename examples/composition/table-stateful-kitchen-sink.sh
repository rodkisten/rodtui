#!/usr/bin/env bash
set -euo pipefail
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"

# Comando interativo antigo, agora usando mais estado nativo da Table.
printf 'command,meaning,exit\ncheckout,Switch branches,0\ncommit,Record changes,0\nverbsoe,Unknown option,129\n' | \
  "$bin" table --column-spacing 2 --flex start --selected-column 1 --footer ',rodlog diagnostic table,' --column-highlight-fg cyan --cell-highlight-bg '#4c1d95' --scrollbar

# Renderer declarativo determinístico.
"$bin" render examples/composition/table-stateful-kitchen-sink.yaml --static --ansi
