# Configuration formats

Menu, run and flow accept JSON and YAML using the same typed Serde contracts. `.json` is strict JSON; `.yaml` and `.yml` select YAML. Stdin and unknown extensions try JSON then YAML. Existing document shapes are unchanged. Menu uses an array; run and flow retain their existing versioned objects. Data input formats are independent.

Try `rodtui menu --file examples/kitchen-sink/fixtures/menu.yaml` or pipe that file to `rodtui menu`. YAML supports multiline previews and typed values. Global configuration, conversion and validation subcommands are not implemented yet.
