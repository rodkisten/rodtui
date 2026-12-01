# RodTUI contributor instructions

Deliver substantial, cohesive feature blocks. Finish the behavior through
the normal CLI entry point and validate realistic terminal and pipeline use
before handing it off. Group related changes in a single commit when possible.
Include commands to exercise the feature and report verification gaps.

Use `[skip ci]` on intermediate commits and `[deploy]` on the final commit
of a completed block.

## Ratatui-first parity

Inspect the pinned Ratatui API before implementing any widget or layout feature. Target functional 1:1 coverage of native widgets and their options through CLI, JSON, YAML and the Rust SDK. Prefer native primitives and document any higher-level extension or unsupported feature. Maintain a parity inventory and executable kitchen sinks; do not claim parity until verified.
