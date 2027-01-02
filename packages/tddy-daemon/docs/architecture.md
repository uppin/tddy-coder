# tddy-daemon architecture

`tddy-daemon` is wiring only: it loads configuration, assembles every RPC
service from its owning crate, and serves them. See
[daemon-endpoint.md](daemon-endpoint.md) for the endpoint itself. This page
records what the wiring installs into other crates' slots.

## What `runtime::build` installs

`runtime/build_context.rs` (`BuildContext`) is the one install point for
the stdio framings the daemon's process needs, each
`tddy_stdio::framing()` and each `let _ =` (an install already made by an
embedding host is kept):

- `tddy_core::toolcall` — the toolcall listener and client;
- `tddy_session_tool_client` — every tool call over a local socket;
- `tddy_daemon_sandbox` — every jail the daemon talks to over its pipes;
- `tddy_supervisor` — the daemon's calls to the supervisor's privileged
  socket, since `#flat-t4` 12 (PR #1571).

Because both `tddy-daemon`'s `main` and Tddy Desktop's daemon host reach
`runtime::build`, that one line covers both processes; the desktop needs
no install of its own. A crate the daemon merely calls does not get a
framing installed for it: each deep crate that opens channels through free
functions holds its own slot and fails loudly (`NoStdioFraming`) until its
binary or wiring installs one.

## The work queue's item worktrees (`runtime/queue_sync/worktrees.rs`)

`QueueSyncHost` keeps the worktree of each work item's session on the item (`#queue-truth` 10/12), through the queue's
own door. `SessionWorktreeFacts` is the `WorktreeFactsSource` the queue's `QueueWorktreeSync` reads: the worktree the
session's changeset records, whether it exists, its size (`directory_size_bytes_best_effort`) and what removing it would
lose (`read_local_worktree_loss`, against the changeset's integration base), off the async runtime. A Coder-target
session's worktree lives on its target and is not read.

Nothing runs on a timer. A worktree is read again on:

- a session starting to live or ending — the lifecycle recorder `recorder_for` builds is wrapped in
  `WorktreeRefreshedAfterLifecycle`, whose `AliveSessions` also tells the facts whether the session is running;
- the worktree service removing, cleaning or restoring a checkout — `worktree_changes()` is the `WorktreeChanges`
  listener installed on the service (`with_worktree_changes`); a removed or cleaned path is found among the items'
  sessions' changesets;
- the daemon starting — `sweep_worktrees` reads every item of every queue the mapped OS users store, one after the
  other, in the background.

A session of no item, or whose queue is held by another daemon, records nothing here.
