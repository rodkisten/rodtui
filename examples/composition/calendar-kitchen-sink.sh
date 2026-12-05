#!/usr/bin/env bash
set -euo pipefail

# Usa o binário recém-instalado diretamente.
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"

# Eventos independentes usam CalendarEventStore nativo.
"$bin" calendar   --year 2026 --month 12 --day 1   --show-surrounding   --today-color accent   --month-color primary   --weekdays-color muted   --surrounding-color muted   --highlights 5,12,19   --highlight-color foreground   --highlight-bg primary   --event-json '{"date":"2026-12-25","fg":"warning","bold":true,"underline":true}'   --event-json '{"day":31,"fg":"success","bg":"#16351f","bold":true}'   --width 24 --height 9 --static --ansi

# Sem estilo especial para a data real.
"$bin" calendar --year 2026 --month 12 --day 1 --no-today --no-weekdays --width 24 --height 8 --static --ansi

# IR preserva eventos e estilos.
"$bin" calendar --year 2026 --month 12 --event-json '{"day":24,"fg":"warning"}' --emit
