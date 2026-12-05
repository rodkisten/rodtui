#!/usr/bin/env bash
set -euo pipefail

bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"

"$bin" gauge --ratio 0.375 --use-unicode   --filled-style-json '{"fg":"success","bg":"#15311f","bold":true}'   --bg '#15151b' --width 36 --height 2 --static --ansi

"$bin" gauge --ratio 0.73   --label-json '{"text":"CPU 73%","fg":"foreground","bg":"primary","bold":true}'   --filled-color primary --width 36 --height 2 --static --ansi

"$bin" line-gauge --ratio 0.61   --label-json '{"spans":[{"text":"RAM ","fg":"info","bold":true},{"text":"61%","fg":"foreground"}]}'   --filled-symbol '━' --unfilled-symbol '─'   --filled-style-json '{"fg":"info","bg":"#102832","bold":true}'   --unfilled-style-json '{"fg":"muted","bg":"#15151b","dim":true}'   --width 40 --height 1 --static --ansi

"$bin" tabs --no-selection   --title-json '{"spans":[{"text":"● ","fg":"success"},{"text":"Overview","bold":true}]}'   --title-json '{"spans":[{"text":"⚡ ","fg":"warning"},{"text":"Runtime"}]}'   --title-json '{"spans":[{"text":"✖ ","fg":"destructive"},{"text":"Errors"}]}'   --divider-json '{"text":" • ","fg":"muted","dim":true}'   --padding-left-json '{"text":"[","fg":"muted"}'   --padding-right-json '{"text":"]","fg":"muted"}'   --highlight-style-json '{"fg":"foreground","bg":"primary","bold":true,"underline":true}'   --width 52 --height 1 --viewport fixed:1
