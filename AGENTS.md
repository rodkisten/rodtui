# RodTUI contributor instructions

Deliver substantial, cohesive feature blocks. Finish the behavior through
the normal CLI entry point and validate realistic terminal and pipeline use
before handing it off. Group related changes in a single commit when possible.
Include commands to exercise the feature and report verification gaps.

Use `[skip ci]` on intermediate commits and `[deploy]` on the final commit
of a completed block.

## Ratatui-first parity

Inspect the pinned Ratatui API before implementing any widget or layout feature. Target functional 1:1 coverage of native widgets and their options through CLI, JSON, YAML and the Rust SDK. Prefer native primitives and document any higher-level extension or unsupported feature. Maintain a parity inventory and executable kitchen sinks; do not claim parity until verified.

## Mandatory documentation gate

Every feature, fix, and public behavior change must ship with accurate documentation in the same delivery block. Document public APIs, CLI flags, JSON/YAML schemas, defaults, errors, limitations, compatibility, and runnable examples as applicable. Update the README, relevant reference pages, roadmap and worklog. Extend executable kitchen sinks and regression tests. Verify examples and tests on the VPS; report any gaps explicitly. Never mark a feature complete when its documentation or verification is missing. This rule applies across all sessions and contributors.
