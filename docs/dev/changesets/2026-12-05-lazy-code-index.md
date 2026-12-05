# 2026-12-05 — Language servers start on first use

**Type:** Fix

A language server starts only when a worktree's code index is first used, only for the code's own
language, and is let go after ten minutes unused. Eager warming at session start, plus agent-started
`./run-index-daemon` instances that never let go, held about 35 GB of rust-analyzer on a 32 GB Mac
(PR #1153's investigation); this change removes both. PR #1155.

- **tddy-index-daemon** — `languages_served_at(root, supports)`; `Warm` starts only those servers and
  refuses a root holding nothing served (`FAILED_PRECONDITION`); `servers_for_a_run` reaches
  rust-analyzer only when the plan names a `.rs` file; the service reaps idle servers every
  `min(60 s, idle limit)` (600 s in production), keeping busy roots in use first. See
  `packages/tddy-index-daemon/docs/changesets/2026-12-05-lazy-code-index.md`.
- **tddy-lsp** — `LspRegistry::touch` and `idle_timeout()`.
- **tddy-code-restructuring** — `names_a_built_in_file` and `registry_for_waiting_on` (the built-in
  server optional).
- **tddy-daemon-rpc** — the session-start warm (`IndexWarmupObserver`, `warm_for_session*`,
  `code_index_warmup.rs`) is removed; `drain_warm` moves into `code_session.rs`. See
  `packages/tddy-daemon-rpc/docs/changesets/2026-12-05-lazy-code-index.md`.
- **tddy-agent-launch**, **tddy-session-lifecycle** — the `SessionWorktreeObserver` port, its
  `launch_ports` field, both `announce_worktree_ready` calls, `with_worktree_observer` and
  `svc_worktree_observer_wiring.rs` are removed. See the packages' changeset entries of the same name.
- **tddy-daemon** — `install_session_host` installs no observer; `code_index_warmup_acceptance.rs`
  becomes `code_index_watch_acceptance.rs`. See
  `packages/tddy-daemon/docs/changesets/2026-12-05-lazy-code-index.md`.
- **tddy-session-web** — an `IDLE` root is `notLoaded`: the session header reads *Index not loaded*
  (`data-state="not-loaded"`); an ended watch shows nothing; the Code pane strip reads *Code index
  starting…* and marks it `idle`. See
  `packages/tddy-session-web/docs/changesets/2026-12-05-lazy-code-index.md`.
- **`run-index-daemon`** — no warm by default; `--warm` opts in; `--no-warm` is still accepted.

Docs: [Warm code-intelligence daemon](../ft/coder/warm-code-intelligence-daemon.md),
[Indexing indicator](../ft/web/session-code-pane.md#indexing-indicator),
[Start progress](../ft/web/session-drawer.md#start-progress).

Backlog entries edited, not deleted: `2026-11-21-add-lsp-root-warms-by-symbol-query` (its closing step
names `connect_index`) and `2026-10-03-start-phases-and-code-index-warm-skip-sandboxed-tool-and-split-starts`
(the `announce_worktree_ready` clause is struck; the start-phase half remains open).
