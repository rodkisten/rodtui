#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
bin="${RODTUI_BIN:-rodtui}"
check() {
  local expected="$1" actual
  shift
  actual=$("$@")
  if [[ "$actual" != "$expected" ]]; then
    printf 'FAIL: expected %s, got %s\n' "$expected" "$actual" >&2
    exit 1
  fi
  printf 'PASS: %s\n' "$*"
}
data() {
  check '[10,20,30]' bash -c 'printf "[1,2,3]" | "$1" data --query "map(. * 10)"' _ "$bin"
  check '[80,20]' bash -c 'printf "{\"cpu\":20}\n{\"cpu\":80}\n" | "$1" data --input jsonl --sort /cpu --descending --select /cpu' _ "$bin"
  check '[{"count":0}]' bash -c 'printf "[]" | "$1" data --count' _ "$bin"
  check '["007"]' bash -c 'printf "id,name\n007,Ana\n" | "$1" data --input csv --select /id' _ "$bin"
  check '["007"]' bash -c 'printf "id\tname\n007\tAna\n" | "$1" data --input tsv --select /id' _ "$bin"
  check $'1\n2' bash -c 'printf "[1,2]" | "$1" data --output jsonl' _ "$bin"
  check '[{"count":2,"key":"OPEN"}]' bash -c 'printf "[{\"state\":\"OPEN\"},{\"state\":\"OPEN\"}]" | "$1" data --group-by /state' _ "$bin"
  if printf 'invalid' | "$bin" data >/dev/null 2>&1; then
    printf 'FAIL: malformed JSON accepted\n' >&2; exit 1
  fi
  printf 'PASS: malformed JSON rejected\n'
}
menu() {
  printf 'Test hierarchy, Back, duplicates, Unicode, long labels, disabled nodes, cancellation and typed output.\n' >&2
  "$bin" menu --file fixtures/menu.json "$@"
}
case "${1:-data}" in
  data) data ;;
  menu) shift; menu "$@" ;;
  scale) "$bin" data --query '[range(0;10000) | {label:("Item "+tostring),value:.}]' <<< '[]' | "$bin" menu --title '10000 records' ;;
  *) printf 'Usage: bash run.sh data|menu|scale\n' >&2; exit 2 ;;
esac
