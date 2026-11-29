#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
bin=${RODTUI_BIN:-rodtui}
root=examples/kitchen-sink/fixtures
for ext in json yaml; do
  "$bin" validate menu --file "$root/complex-menu.$ext"
  "$bin" validate flow --file "$root/complex-flow.$ext"
  status=0
  RODTUI_ERROR_FORMAT=json "$bin" validate menu --all --file "$root/complex-invalid-menu.$ext" || status=$?
  test "$status" -eq 2
done
