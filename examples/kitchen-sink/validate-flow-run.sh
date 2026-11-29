#!/usr/bin/env bash
set -euo pipefail
bin=${RODTUI_BIN:-rodtui}
for format in json yaml; do
  printf '%s\n' '{"version":1,"steps":[{"id":"ask","component":"confirm"}]}' | "$bin" convert --to "$format" | "$bin" validate flow
  printf '%s\n' '{"version":1,"component":"confirm","args":{}}' | "$bin" convert --to "$format" | "$bin" validate run
done
status=0
printf '%s\n' '{"version":1,"steps":[{"id":"ask","component":"confirm","next":"missing"}]}' | "$bin" validate flow || status=$?
test "$status" -eq 2
status=0
printf '%s\n' '{"version":1,"component":"unknown"}' | "$bin" validate run || status=$?
test "$status" -eq 2
"$bin" explain FLW001
"$bin" explain RUN001
