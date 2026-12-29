# 2026-12-28 — Flat dependencies: the projects api and the `ProjectStore` port (#flat-t4 2)

- **New `packages/tddy-projects/api`**: the project value types, `refuse_if_deleted`, `ProjectHandler`
  and a `ProjectStore` port. `tddy-projects` re-exports them at their old paths and implements the port
  with `project_storage::FileProjectStore`.
- **Rows cut**: P42 (app-debug), P252 (session-activity), P266 (session-agents), P327 (session-split),
  P406 (worktree-service) and T42 (telegram-control, test-only), all `-> tddy-projects`.
- The callers take the store from their wiring. `tddy-worktree-service` no longer re-exports
  `project_storage` or `project_provision`, so `tddy-session-files` takes the store too.
- Five signatures take parameter structs, so that none passes seven parameters: `HostDocumentRoots`,
  `PackSources`, `ProjectBranchesQuery`, `RegisteredProjects` and `WorktreeHostPorts`.
- Left for wave 2: agent-launch, session-lifecycle and daemon-rpc still depend on `tddy-projects`, and
  build a `FileProjectStore` from their own filesystem where they call a signature that takes the store.

Docs: [project-service.md § The interface](../../../packages/tddy-projects/docs/project-service.md#the-interface-api).

## Decisions

- Fixed a lost wake-up in the `room_outbox_acceptance` test helper only: its publisher now signals
  with `notify_one()` (which stores a permit, as `room_outbox.rs`'s drain does) instead of
  `notify_waiters()` (which stores none, so a send landing before `has_sent` registered its waiter
  was missed until the 1s timeout). No assertion was weakened or changed; the product code and this
  PR's daemon-livekit sources are untouched.
