#!/usr/bin/env bash
# Exemplo 1: Dashboard simples composto via pipes NDJSON e --emit.
# O uso de `set -euo pipefail` interrompe o script caso qualquer comando falhe.
set -euo pipefail

# Permite apontar para um binário específico (ex.: target/debug/rodtui) via variável de ambiente.
BIN="${RODTUI_BIN:-rodtui}"

# Cada comando dentro do bloco `{ ... }` emite exatamente uma linha JSON compacta (--emit).
# O container `rodtui column` lê essas linhas pelo stdin e monta a árvore declarativa.
# Por padrão em terminais interativos use `--render`; aqui usamos `--static` para permitir execução em pipes/CI.
{
  "$BIN" text "Build dashboard" --bold --emit
  "$BIN" gauge --value 75 --emit
  "$BIN" text "25 tests passed" --fg success --emit
} | "$BIN" column \
      --gap 1 \
      --border rounded \
      --padding 1 \
      --render \
      "${@:---static}"
