#!/usr/bin/env bash
set -euo pipefail

# Usa o binário instalado diretamente.
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"

# Rich Paragraph: spans independentes, alinhamento, wrapping e scroll nativo.
"$bin" text   --line-json '{"spans":[{"text":"✖ UNKNOWN OPTION","fg":"destructive","bold":true}],"alignment":"left"}'   --line-json '{"spans":[{"text":"error: ","fg":"muted"},{"text":"unknown option ","fg":"foreground"},{"text":"verbsoe","fg":"warning","underline":true}]}'   --line-json '{"spans":[{"text":"✦ Did you mean? ","fg":"success"},{"text":"--verbose","fg":"foreground","bold":true}]}'   --line-json '{"spans":[{"text":"zsh · exit 129 · SH_UNKNOWN_OPTION","fg":"muted","dim":true}]}'   --wrap --wrap-trim   --border rounded --border-color muted   --padding 1   --width 52 --height 8   --static --ansi

# Paragraph scroll nativo.
"$bin" text $'line 0\nline 1\nline 2\nline 3\nline 4\nline 5'   --scroll-y 2   --width 20 --height 3   --static

# Block com múltiplos títulos em posições diferentes.
{
  "$bin" text 'Body assembled from normal RodTUI children.' --emit
} | "$bin" block   --title 'Diagnostic'   --title-position top   --title-fg primary   --title-json '{"text":" ERROR ","position":"top","alignment":"right","fg":"destructive","bold":true}'   --title-json '{"text":" zsh · 129 ","position":"bottom","alignment":"left","fg":"muted"}'   --title-json '{"text":" rodlog ","position":"bottom","alignment":"right","fg":"info","italic":true}'   --border rounded   --padding 1   --width 52 --height 7   --static --ansi
