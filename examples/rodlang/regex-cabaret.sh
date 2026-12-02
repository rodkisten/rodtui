#!/usr/bin/env bash
# Demonstra regex e conversões de case da RodLang.
# Por padrão usa o binário persistente instalado em ~/.local/bin/rod.

set -euo pipefail

ROD="${ROD:-$HOME/.local/bin/rod}"

demo() {
  local input="$1"
  local expression="$2"
  printf '\n=== %s ===\n' "$expression"
  printf '%s\n' "$input" | "$ROD" -i json -o json -c "$expression"
}

demo '"rod-42"' 'test("\\d+")'
demo '"rod-42"' 'match("\\d+")'
demo '"a1 b22 c333"' 'match_all("\\d+")'
demo '"2026-12"' 'capture("(?<year>\\d{4})-(?<month>\\d{2})")'
demo '"2026"' 'capture("(?<year>\\d{4})(?:-(?<month>\\d{2}))?")'
demo '"a1 b22"' 'regex_replace("\\d+", "#")'
demo '"2026-12-02"' 'regex_replace("(?<y>\\d{4})-(?<m>\\d{2})-(?<d>\\d{2})", "$m/$d/$y")'
demo '"a, b,c"' 'regex_split(",\\s*")'

demo '"XMLHttp request_id"' 'snake_case()'
demo '"XMLHttp request_id"' 'camel_case()'
demo '"XMLHttp request_id"' 'pascal_case()'
demo '"XMLHttp request_id"' 'kebab_case()'

printf '\n=== INVALID REGEX / ERROR COUTURE ===\n'
printf '%s\n' '"rod"' | "$ROD" -i json -o json -c 'test("(")' || true
