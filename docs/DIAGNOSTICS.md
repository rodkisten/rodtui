# Diagnostics

Configuration diagnostics support pretty, plain, JSON and YAML via RODTUI_ERROR_FORMAT. ANSI respects NO_COLOR and TTY detection. RODTUI_HYPERLINKS=1 enables documentation links. Source context includes up to two neighboring lines on each side; the active line wraps with its caret and neighboring lines are dimmed and clipped. Structured output includes numbered context lines. Suggestions never edit files. Source excerpts and context may contain sensitive values. Test with invalid-context.json and the other invalid fixtures.
