# Ratatui parity

Pinned dependency: Ratatui 0.30.0. Functional parity is a goal, not a completed claim.

| Area | Status |
|---|---|
| Constraint Length, Percentage, Ratio, Min, Max, Fill | IR mapping exists |
| Flex Legacy, Start, Center, End, SpaceBetween, SpaceAround, SpaceEvenly | IR and container CLI exposed; verification pending |
| Widget options, styles, text spans, stateful rendering, buffers and backend capabilities | Detailed inventory pending |
| CSS grow/shrink/basis, wrapping and responsive grid | RodTUI extensions; not equivalent to native Flex |

Use `--justify space-between` on a row or column with fixed child sizes. JSON/YAML use `layout.justify: space-between`. Run `bash examples/composition/native-flex-kitchen-sink.sh` after installing. Native Ratatui Layout performs distribution.
