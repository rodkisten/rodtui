# Component-local bindings

List, table, tabs and button accept an optional `on` map with focus, blur, change and activate handlers. Local handlers require a stable widget ID and are normalized into source-filtered global bindings. Global bindings execute first, then local bindings in tree traversal order. Unknown local events are rejected. The JSON and YAML fixtures demonstrate activation and resetting shared state. Visibility and toast actions are not yet implemented.
