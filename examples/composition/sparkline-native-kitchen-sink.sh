#!/usr/bin/env bash
set -euo pipefail

# Usa o binário recém-instalado diretamente para não cair no shim antigo do Mise.
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"

# Gaps reais: null é ausência, enquanto 0 continua sendo uma amostra numérica válida.
"$bin" sparkline --samples 1,3,null,0,7,4 --max 8 --bar-set nine-levels --absent-symbol '·' --absent-color warning --direction right-to-left --fg success --width 20 --height 3 --static --ansi

# Compara a resolução vertical do conjunto nativo de três níveis.
"$bin" sparkline --samples 1,3,null,8 --max 8 --bar-set three-levels --absent-symbol '×' --width 16 --height 3 --static

# Personaliza diretamente os símbolos nativos do LineGauge.
"$bin" line-gauge --ratio 0.63 --filled-symbol '━' --unfilled-symbol '─' --filled-color success --unfilled-color muted --width 30 --static --ansi

# Confere que null e as opções nativas sobrevivem na representação declarativa.
"$bin" sparkline --samples 1,null,3 --bar-set nine-levels --absent-symbol '·' --emit
