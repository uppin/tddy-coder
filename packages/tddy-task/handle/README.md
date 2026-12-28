# tddy-task-handle

Flat-dependency class: `library`.

The stateful value types of a background task: its lifecycle status, its handle, its body
context, its I/O channels and its line log, and the child-exit channel. The terminal capture
behind the channels is the `tddy-task-terminal` library part, re-exported here. A library part, not the `:api`: the types hold mutexes and shared state,
and a library may not depend on an interface — the `:api` re-exports them at their old paths.

The task body trait and the `Tasks` port over the task registry live beside this part in
`tddy-task`'s contract, and the registry that spawns, tracks and cancels tasks stays in
`tddy-task` itself.
