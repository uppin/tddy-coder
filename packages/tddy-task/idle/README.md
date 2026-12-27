# tddy-task-idle

Flat-dependency class: `library`.

Idle-timeout tracking: record activity and report when a resource has been idle long enough to
tear down. `IdleTimeoutTracker` is a clock-driven value with no I/O — it keeps a `Mutex<Instant>`,
which is why it is a library and not part of `tddy-task`'s `:api`.

It is shared by the relay daemon (`tddy-daemon-kernel`) and the worktree service, and re-exported
by `tddy-task` at its old path.
