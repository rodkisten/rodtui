# Structured menus

`rodtui menu --file menu.json` or pipe a JSON array. Nodes support label, icon, group, description, disabled, value and children. Enter opens children; Back returns to the parent. Escape cancels. Disabled nodes are hidden. Selected leaf values are emitted as JSON. No shell commands are executed.

Navigation reuses one compact inline viewport by default, sized for the largest menu level and capped by terminal height. The transient viewport is cleared before JSON output. Use `--fullscreen` for an alternate-screen session.

```json
[{"label":"Build","children":[{"label":"Test","value":"test"}]}]
```

Use Left to return to the parent and Right or Enter to select. At the root, Left resets the current search. Enter with no matches keeps the menu open. Test with `bash examples/kitchen-sink/run.sh menu`: search for a nonexistent label, press Enter, clear the search, enter GitHub / Workflows and return using Left.

Menu rows now render group, icon, label, description and state as separate styled spans. Disabled rows remain searchable and visible but cannot be accepted. Test the existing kitchen sink fixture by attempting Enter and Right on Disabled and on Unavailable inside All disabled children. Escape or Left remains available.
