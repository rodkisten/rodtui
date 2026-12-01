# 🎪 The Pocket Circus

## Implemented interface (validation pending)

```sh
rodtui lang query 'filter(.active) |> map(.name)' users.json
gh repo list --json name | rodtui lang query 'map(.name)' -c
rodtui lang query -i csv 'count_by(.category)' sales.csv
rodtui lang query -i yaml -o json '.' config.yaml
```

Input defaults to JSON and stdin. Supported input codecs: json, yaml, csv, tsv, ndjson. Output: json, yaml, ndjson, raw. The isolated dot is identity; other expressions are function pipelines with implicit input. CSV fields remain strings. NDJSON is materialized, not streaming. Data is never interpolated into source. Runtime errors go through CLI diagnostics; static semantic preflight and precise query spans remain pending.

## Target interface (planned)

```sh
rod 'filter(.active) |> map(.name)' users.json
rod -i csv 'map(int(.amount)) |> sum()' sales.csv
rod -i ndjson 'count_by(.status)' events.ndjson
rod --watch 'count_by(.status)' events.ndjson -o table
journalctl -f -o json | rod -i ndjson -s 'filter(.PRIORITY == "3") |> map(.MESSAGE)' -o raw
```

Standalone rod executable and rodtui lang -e shorthand, root dot in record expressions, automatic codec detection, CSV output, numeric conversion, multiple files, streaming, null input, named arguments, explain/profile, watch and TUI table output are planned. No claim of jq/AWK performance superiority without benchmarks. Keep stdout for data and stderr for diagnostics.
