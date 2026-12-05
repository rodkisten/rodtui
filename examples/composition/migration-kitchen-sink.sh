#!/usr/bin/env bash
# Fail on errors, unset variables and failed pipeline stages.
set -euo pipefail
# Resolve the repository independently of the caller's working directory.
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
bin="${RODTUI_BIN:-$HOME/.local/bin/rodtui}"
# Export the legacy document and verify every translated action with jq.
"$bin" render examples/composition/legacy-events.json --emit-document |
  jq -e '.events[0].actions[0].type == "set" and (.root.children[0].events.activate | map(.type)) == ["toggle","when","emit"]'
# Exercise the equivalent YAML input without requiring a temporary file.
printf '%s\n' 'type: text' 'props:' '  content: Hello' |
  "$bin" render - --emit-document | jq -e '.root.props.content == "Hello"'
# Verify that malformed actions fail instead of disappearing.
if printf '%s\n' '{"version":1,"bindings":[{"on":"start","actions":[{"unknown":true}]}],"root":{"type":"row","children":[{"size":{"fixed":1},"node":{"type":"text","text":"Hi"}}]}}' | "$bin" render - --emit-document; then
  echo "Expected migration failure" >&2
  exit 1
fi
