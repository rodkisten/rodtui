# Event runtime

`rodtui events FILE` evaluates JSON or YAML scenarios. Exact and namespace wildcard bindings optionally filter by source. Ordered set and emit actions update state and enqueue events in FIFO order. Explicit references support event payload, source and state keys. A 1024-event budget bounds cycles. Live widget bindings, timers, IPC and external execution are not implemented yet.
