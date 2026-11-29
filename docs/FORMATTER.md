# Configuration formatter

`rodtui fmt --file menu.yaml` writes normalized YAML to stdout. JSON files produce JSON. Use `--to json` or `--to yaml` for stdin or explicit format selection. The formatter reuses the JSON-compatible conversion engine; comments, anchors and original layout are not preserved. No source files are modified. Run `bash examples/kitchen-sink/formatter.sh` for idempotence and validation checks.
