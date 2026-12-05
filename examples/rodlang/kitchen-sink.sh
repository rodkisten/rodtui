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

check 'radioactive structured pipeline' '[1,2,3,4,5,6,7,8,9,10]' 'map({
  number: .,
  math: {squared: pow(., 2), root: sqrt(.), logarithm: log(., 10), normalized: . / 10.0}
}) |> filter(.math.squared > 20.0) |> reduce(
  {count: $acc.count + 1, total: $acc.total + .math.squared, numbers: flat_map([$acc.numbers, [.number]], .)},
  {count: 0, total: 0, numbers: []}
)' '{"count":6,"total":355,"numbers":[5,6,7,8,9,10]}'
check 'nested accumulator shadowing' '[[1,2],[3,4]]' 'reduce($acc + reduce(., $acc + ., 0), 0)' '10'
check 'empty accumulator' '[]' 'reduce($acc + ., 42)' '42'
check 'empty scan' '[]' 'scan($acc + ., 42)' '[]'

check 'relational index' '[{"id":"a","price":2},{"id":"b","price":3}]' 'map({id: upper(.id), total: pow(.price, 2)}) |> index_by(.id)' '{"A":{"id":"A","total":4},"B":{"id":"B","total":9}}'

check 'relational fanout' '[{"id":1,"price":3},{"id":2,"price":5}]' 'join_by([{"id":1,"qty":2},{"id":1,"qty":4}], "id") |> map(.left.price * .right.qty) |> sum()' '18'
check 'left join unmatched' '[{"id":2}]' 'left_join_by([], "id")' '[{"left":{"id":2},"right":null}]'
