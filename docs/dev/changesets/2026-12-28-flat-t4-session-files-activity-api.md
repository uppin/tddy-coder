# 2026-12-28 — Session-files and session-activity interfaces

**Type:** Refactor

PR #1570 (`#flat-t4` 13) cuts the allowlist rows `P119` (`tddy-daemon-livekit` →
`tddy-session-activity`), `P254` (`tddy-session-activity` → `tddy-session-files`), `T22`
(`tddy-model-registry` → `tddy-session-lifecycle`), `T44` (`tddy-tool-engine` →
`tddy-session-lifecycle`) and `T55` (`tddy-worktree-service` → `tddy-session-lifecycle`)
without a behaviour change. `P357`, `P358` and `T40` (telegram-control) stay, for the
follow-up node TC1.

- `tddy-session-activity/api` gains `session_deltas` (the `SessionDeltaStores` port and its
  values) and `codebase_host_reports` (the four reports the discovery loop and the peer
  forwarder make); the watcher implements the second, and `tddy-daemon` injects it as the
  trait object. No compatibility re-exports: callers import from the api.
- A new `tddy-session-files/api` holds the context-doc values and the `SessionContextDocs`
  port; the listing stays in `tddy-session-files` as `SessionContextDocsOn`, which
  `tddy-agent-launch` builds (interim wiring through `P28`, removed by HA1).
- `agent_list_mapping` moves into the kernel's `:api`; its callers import it there.
- The context-doc enrichment suites run in `tddy-session-files/whole/wiring-tests` against
  the real listing; `branch_owner_unit` runs beside `DaemonSessionListing` in
  `tddy-session-activity/tests`.

Durable reference: [`flat-dependencies.md`](../guides/flat-dependencies.md).
