# Layout actions

The optional document-level `actions` map binds Enter on a named widget to a typed action: `modal` (title and text), `select` (target and index), or `message` (text in footer). References and selection bounds are validated before rendering. Modal overlays block background input; Enter or Escape dismisses them, Ctrl+C exits. Actions never execute shell commands. See action-dashboard fixtures.
