#!/usr/bin/env bash
# Demonstra funções matemáticas e estatísticas da RodLang.

set -euo pipefail

ROD="${ROD:-$HOME/.local/bin/rod}"

demo() {
  local input="$1"
  local expression="$2"
  printf '\n=== %s ===\n' "$expression"
  printf '%s\n' "$input" | "$ROD" -i json -o json -c "$expression"
}

demo '2.6' 'round()'
demo '-2.1' 'floor()'
demo '-2.9' 'ceil()'
demo '-2.9' 'trunc()'
demo '81' 'sqrt()'
demo '2' 'pow(8)'
demo '1000' 'log(10)'
demo '12.5' 'clamp(0, 10)'

demo '1' 'range(10, 2)'
demo '5' 'range(-1, -2)'

demo '[7,1,9,3]' 'min()'
demo '[7,1,9,3]' 'max()'
demo '[1,2,3,4]' 'median()'
demo '[1,2,3,4]' 'variance()'
demo '[1,2,3,4]' 'stddev()'
demo '[1,2,3,4]' 'percentile(25)'
demo '[]' 'median()'

printf '\n=== DOMAIN ERRORS ===\n'
printf '%s\n' '-1' | "$ROD" -i json -o json -c 'sqrt()' || true
printf '%s\n' '10' | "$ROD" -i json -o json -c 'log(1)' || true
printf '%s\n' '0' | "$ROD" -i json -o json -c 'range(10, 0)' || true
printf '%s\n' '[1,2,3]' | "$ROD" -i json -o json -c 'percentile(101)' || true
