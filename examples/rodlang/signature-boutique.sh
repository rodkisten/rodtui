#!/usr/bin/env bash
# Demonstra os contratos centralizados de funções da RodLang.
# Use ROD=/caminho/para/rod para testar outro binário sem alterar o PATH.

set -euo pipefail

ROD="${ROD:-target/release/rod}"

# Executa um caso que deve falhar sem interromper a sequência inteira.
expect_error() {
  local input="$1"
  local expression="$2"
  printf '\n=== %s ===\n' "$expression"
  printf '%s\n' "$input" | "$ROD" "$expression" || true
}

# Tipo incorreto: o diagnóstico deve marcar somente o argumento 0.
expect_error '"7"' 'pad_start(5, 0)'

# Tipo incorreto em função de coleção.
expect_error '[1,2,3]' 'chunk("2")'

# Aridade incorreta: a assinatura oficial aparece no Help.
expect_error '[1,2,3]' 'slice(1)'

# Outro contrato escalar vindo do mesmo registro central.
expect_error '"abc"' 'repeat("3")'

# Typo continua usando o catálogo central de nomes.
expect_error '"abc"' 'uppper()'

# Casos válidos confirmam que a validação não altera a execução correta.
printf '\n=== VALID ===\n'
printf '%s\n' '"7"' | "$ROD" 'pad_start(5, "0")'
printf '%s\n' '[1,2,3,4]' | "$ROD" 'chunk(2)'
