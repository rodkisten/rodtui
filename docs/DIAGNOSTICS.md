# Configuration diagnostics

CFG001 identifies JSON errors; CFG002 identifies YAML errors. Diagnostics include parser cause, source location when available, bounded source excerpt, and heuristic help. Errors remain on stderr. No configuration is automatically changed. Try `rodtui menu --file examples/kitchen-sink/fixtures/invalid.json` and the corresponding invalid.yaml fixture. Source snippets may contain configuration values; avoid sharing sensitive excerpts.
