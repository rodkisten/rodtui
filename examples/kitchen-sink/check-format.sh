#!/usr/bin/env bash
set -euo pipefail
bin=${RODTUI_BIN:-rodtui}
for format in json yaml; do
  printf '%s\n' '[{"label":"Build","value":{"env":"staging","replicas":2}}]' | "$bin" fmt --to "$format" | "$bin" fmt --to "$format" --check
  printf '%s\n' '[{"label":"Build"}]' | "$bin" check menu
done
status=0
printf '%s' '[{"label":"Build"}]' | "$bin" fmt --to json --check || status=$?
test "$status" -eq 1
