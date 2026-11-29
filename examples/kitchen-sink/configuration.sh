#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
root=examples/kitchen-sink/fixtures
bin=${RODTUI_BIN:-rodtui}
for format in json yaml; do
  "$bin" validate menu --file "$root/menu.$format"
  "$bin" convert --file "$root/menu.$format" --to json | "$bin" validate menu
  "$bin" convert --file "$root/menu.$format" --to yaml | "$bin" validate menu
 done
for code in CFG001 CFG002 MNU001; do
  "$bin" explain "$code"
done
for fixture in invalid.json invalid.yaml invalid-typo.yaml invalid-context.json invalid-semantic.yaml; do
  status=0
  "$bin" validate menu --file "$root/$fixture" || status=$?
  test "$status" -eq 2
 done
