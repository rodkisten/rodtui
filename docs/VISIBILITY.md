# Dynamic visibility

A row or column child accepts `visible: true`, `visible: false` or `visible: $state.path`. Hidden children occupy no space and retain preorder focus indices and selection state. Missing or non-boolean references are hidden. Actions `show`, `hide`, and `toggle` target top-level boolean state keys, not widget IDs. Missing keys start false. Non-boolean values are rejected transactionally. The visibility fixture exercises all three actions in both formats.
