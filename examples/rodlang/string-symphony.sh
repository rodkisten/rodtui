#!/usr/bin/env bash
# Executa exemplos contra o binário recém-compilado, sem instalar globalmente.
set -euo pipefail
ROD="${ROD:-target/release/rod}"

# Cada chamada recebe JSON pela entrada padrão e imprime o resultado.
demo() {
  printf '\n%s\n' "$2"
  printf '%s\n' "$1" | "$ROD" -i json -o json -c "$2"
}

demo '"🦀éabc"' 'substring(0, 2)'
demo '"🦀éabc"' 'index_of("a")'
demo '"abcabc"' 'last_index_of("bc")'
demo '"rod"' 'repeat(3)'
demo '"7"' 'pad_start(4, "0")'
demo '"rod"' 'pad_end(6, ".")'
demo '"  rod  "' 'trim_start()'
demo '"  rod  "' 'trim_end()'
demo '"abcabc"' 'replace_first("a", "x")'
demo '"🦀é"' 'chars()'
demo '"a\nb"' 'lines()'
demo '"rodlang"' 'capitalize()'
demo '"  rodlang  "' 'trim() |> capitalize() |> pad_end(12, "!")'
