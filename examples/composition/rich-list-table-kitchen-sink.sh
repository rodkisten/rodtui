#!/usr/bin/env bash
set -euo pipefail
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"

"$bin" list   --item-json '{"lines":[{"spans":[{"text":"✖ build failed","fg":"destructive","bold":true}]},{"spans":[{"text":"cargo test","fg":"muted","dim":true}]}]}'   --item-json '{"spans":[{"text":"✓ lint","fg":"success","bold":true},{"text":"  clean","fg":"muted"}]}'   --item-json '{"text":"deploy ready","fg":"info","italic":true}'   --selected 1   --highlight-symbol '▶ '   --highlight-spacing always   --height 7   --static --ansi

"$bin" table   --headers 'Command,Result,Exit'   --row-json '{"cells":[{"spans":[{"text":"cargo ","fg":"muted"},{"text":"test","fg":"white","bold":true}]},{"text":"PASS","fg":"green","bold":true},{"text":"0","fg":"muted"}]}'   --row-json '{"cells":[{"text":"git verbsoe","fg":"yellow","underline":true},{"text":"UNKNOWN OPTION","fg":"red","bold":true},{"text":"129","fg":"red"}],"bottom_margin":1}'   --row-json '{"cells":[{"lines":[{"spans":[{"text":"pnpm","fg":"white","bold":true}]},{"spans":[{"text":"Did you mean pnpm?","fg":"green"}]}]},{"text":"COMMAND NOT FOUND","fg":"red","bold":true},{"text":"127","fg":"red"}],"height":2}'   --widths 18,24,6   --selected-column 1   --scrollbar
