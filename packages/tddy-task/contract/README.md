# tddy-task-contract

Flat-dependency class: `contract`.

The `Tasks` port over a task registry: the trait a caller holds when it spawns, lists and
cancels background tasks without knowing the registry that keeps them, the `TaskBody` trait
its bodies implement, the port's vocabulary — the list filter, the lifecycle state and the
registry events — and the in-memory fake of the port (`MemTasks`) that the tests of its
callers run against.

A fake lives here and not in a library for tests because a library for tests may not
implement an `:api` trait, and the port must stay reachable through the `:api`, which
re-exports it. The registry that implements the port stays in `tddy-task` itself; the wiring
crates build it and pass it as `Arc<dyn Tasks>`.
