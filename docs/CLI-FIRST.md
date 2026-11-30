# CLI-first contract

Every feature must have a command-line entry point, JSON/YAML representation and a shared Rust runtime. Prefer concise native flags for common operations and structured fragments for complete schema coverage. No separate rendering engine.

`rodtui layout --widget '2:{"type":"text","text":"Hello"}' --widget '*:{"type":"list","items":["A","B"]}'`

Sizes: fixed cells, percentages (50%), weighted fills (2*). Repeat --widget to append widgets; --child accepts a complete child including visibility and nested nodes, appended after widgets. --state KEY=JSON initializes state; --on JSON adds global bindings. Local handlers live in widget JSON. --print-config validates and prints the generated document. --dry-run validates without a TTY.

Current scope: composition of layout documents. Native shorthand flags for each widget/action, CLI parity audit of other commands and public SDK parity remain pending. New features must document their CLI entry points.
