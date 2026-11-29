# Diagnostics

Configuration errors support pretty, plain, JSON and YAML via RODTUI_ERROR_FORMAT. ANSI respects NO_COLOR and TTY detection. Cause and Help wrap within the terminal width. Unknown menu item fields are rejected and uniquely close field names are suggested using edit distance. This is a strictness change: previously ignored keys now fail. Suggestions never edit files. Try invalid.json, invalid.yaml and invalid-typo.yaml in the kitchen sink fixtures.
