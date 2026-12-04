# Layout widgets

Progress (0–100), sparkline (u64 samples), list (strings), table (headers and rectangular rows), tabs (zero-based selected index), status (success, warning, error, info, neutral). Widgets are static and inherit panel styles where applicable. Tabs do not yet accept navigation. See widget-dashboard JSON and YAML fixtures.

Tables accept optional `widths` using existing layout constraints, e.g. `[{"fixed":6},{"fixed":7},{"fill":1}]`. Omitted widths preserve equal columns. Progress accepts `hide_label: true` for a label-free gauge. Both work in JSON widget fragments via `layout --widget`.

Tables accept optional `details` (one string per row). Enter opens the selected row's detail modal when no explicit document action is configured. Esc closes it. The strings are display data, never shell commands.

Detail-enabled table rows also open their modal on a left mouse press (including terminal taps translated to mouse events). Headers and blank space do not activate rows. Success status uses a brighter green and detail tables display contextual shortcuts.

### Table appearance

Optional `cell_styles` is a matrix of Paint objects matching rows and columns. `header_style` and `selection_style` accept Paint objects (`fg`, `bg`, `bold`). Omitted fields retain legacy appearance. A background-only selection preserves semantic foreground colors.

Detail dialogs support Up/Down, PageUp/PageDown and mouse wheel scrolling. Closing resets the scroll offset.
