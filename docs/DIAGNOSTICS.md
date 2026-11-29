# Diagnostics

Configuration errors use a typed diagnostic carried through io::Error. Set RODTUI_ERROR_FORMAT to json, yaml or plain; default pretty output uses ANSI only on a terminal and honors NO_COLOR. All output goes to stderr. Source excerpts are bounded around the reported column. Other errors retain their original text. Suggestions are heuristic; excerpts may contain sensitive values.
