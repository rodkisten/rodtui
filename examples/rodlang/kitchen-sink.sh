#!/usr/bin/env bash
set -euo pipefail
ROD=${ROD:-rod}
check() {
  local label=$1 input=$2 query=$3 expected=$4 actual
  actual=$(printf '%s\n' "$input" | "$ROD" "$query")
  python3 -c 'import json,sys; a,b=map(json.loads,sys.argv[1:]); assert a==b,(a,b)' "$actual" "$expected"
  printf 'PASS %s\n' "$label"
}
check 'nested regex and accumulator' '[{"name":"Hello World","items":[2,3]},{"name":"Rust Rocks","items":[4]}]' 'map({
  slug: lower(
    regex_replace(.name, " +", "_")
  ),
  total: reduce(
    .items,
    $acc + pow(., 2),
    0
  )
})' '[{"slug":"hello_world","total":13},{"slug":"rust_rocks","total":16}]'
check 'nested math and scan' '[1,2,3,4]' 'map(round(sqrt(pow(., 2)))) |> scan($acc + ., 0)' '[1,3,6,10]'
check 'structured accumulator' '[1,2,3]' 'reduce({sum: $acc.sum + ., count: $acc.count + 1}, {sum: 0, count: 0})' '{"sum":6,"count":3}'
check 'flatten and filter' '[[1,2],[3,4]]' 'flat_map(.) |> filter(. > 2) |> map(. * 10)' '[30,40]'
check 'explicit logarithm and fractional division' '[100,1000]' 'map({logarithm: round(log(., 10)), ratio: . / 1000.0})' '[{"logarithm":2,"ratio":0.1},{"logarithm":3,"ratio":1.0}]'
