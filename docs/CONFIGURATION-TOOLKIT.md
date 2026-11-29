# Configuration toolkit

- `rodtui validate menu --file menu.yaml`: typed and semantic menu validation.
- `rodtui validate document --file config.json`: JSON-compatible document decoding only.
- `rodtui convert --file menu.yaml --to json`: convert JSON-compatible values; comments and YAML-specific formatting are not preserved.
- `rodtui explain MNU001`: embedded offline documentation.

Omit --file to read stdin. Input limit: 16 MiB. Success writes stdout; errors write stderr and exit 2. No commands initialize a terminal or edit source files.
