# Structured menus

`rodtui menu --file menu.json` or pipe a JSON array. Nodes support label, icon, group, description, disabled, value and children. Enter opens children; Back returns to the parent. Escape cancels. Disabled nodes are hidden. Selected leaf values are emitted as JSON. No shell commands are executed.

Navigation reuses one alternate-screen terminal session. The shell screen is restored before JSON output is written. This intentionally uses fullscreen rather than stacking inline selectors.

```json
[{"label":"Build","children":[{"label":"Test","value":"test"}]}]
```
