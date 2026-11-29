#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
bin=${RODTUI_BIN:-rodtui}
root=examples/kitchen-sink/fixtures
for ext in json yaml; do
  first=$("$bin" fmt --file "$root/complex-menu.$ext")
  second=$(printf '%s\n' "$first" | "$bin" fmt --to "$ext")
  test "$first" = "$second"
  printf '%s\n' "$second" | "$bin" validate menu
done
"$bin" fmt --file "$root/operations.yaml" | "$bin" validate menu
"$bin" fmt --file "$root/operations.yaml" --to json | "$bin" validate menu
