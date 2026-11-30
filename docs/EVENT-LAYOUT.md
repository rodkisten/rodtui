# Live layout events

Layouts accept optional root-level state and bindings. app.start runs before terminal initialization, including dry runs. Named widgets emit widget.focus and widget.change with the selected index as payload. Conditional actions use when: {left, equals, then, otherwise} with typed JSON equality. Nested references support object keys and array indices. Dispatch commits state only on success. The footer displays the state key count, not potentially sensitive values. Component-local bindings, activation events, reactive widget properties and IPC remain future work.
