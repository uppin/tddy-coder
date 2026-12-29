# 2026-12-29 — Telegram-control takes session access through ports in its own api

**Type:** Refactor

PR #1580 (`#flat-t4` 15) cuts the allowlist rows `P357` (`tddy-telegram-control` →
`tddy-session-activity`), `P358` (`tddy-telegram-control` →
`tddy-session-lifecycle`) and `T40` (`tddy-telegram-control` →
`tddy-agent-launch`, test-only) without a behaviour change.

- `tddy-telegram-control/api` gains the session ports in its own interface:
  `SessionCatalog` (`api/session_catalog.rs` — listing, enriching, deleting and
  branch ownership), `SessionIdentityPort` (`api/session_identity.rs` — the Local
  gh commit identity of a Telegram start), `ProjectRegistry`
  (`api/project_registry.rs` — registry reads, integration base ref and remote)
  and the presenter ports (`api/presenter_ports.rs` — `PresenterObserver` and
  `PresenterIntent`). `tddy-telegram-control` names no session implementation;
  `LastDeliveredPerSession` moved into `telegram_session_subscriber.rs` and out
  of `tddy-session-activity`, since the chat-side state stays in this crate.
- `tddy-daemon` implements the ports in `runtime/telegram_ports.rs`
  (`DaemonSessionCatalog` and its siblings over the session reader, list
  enrichment, deletion path, branch rule, presenter task and client, project
  registry and session account access), and `runtime/telegram_wiring.rs`
  injects them where it builds the harness.
- The suites that build a real `DaemonSessionHost` run in
  `tddy-telegram-control/whole/wiring-tests`; the remaining suites inject
  recording doubles for the ports (`tests/support/session_ports.rs`).

## Decisions

- The ports sit in `tddy-telegram-control/api` (the consumer's interface), as
  #1570's TC1 follow-up named them. Rejected: a new
  `tddy-session-lifecycle/api` — lifecycle's own api is a larger node of its
  own, and no other caller is cut here.
- The session test doubles were corrected to match production semantics rather
  than weakening assertions: `FsSessionCatalog` now carries the coding-agent
  registry and removes a deleted session's daemon-managed worktree unless its
  spec keeps it, mirroring `DaemonSessionCatalog` over
  `delete_session_directory_on`, and `YamlProjectRegistry` falls back to
  `FALLBACK_DEFAULT_INTEGRATION_BASE_REF` (`origin/master`), matching
  `effective_integration_base_ref_for_project`.
- The shared wiring-test support module
  (`whole/wiring-tests/tests/support/telegram_ports.rs`) carries
  `#![allow(dead_code)]`, per the crate precedent for support shared across
  suites that each use a subset of it.
- The host-tools tmux/git-key failures seen during CI are pre-existing
  nonhermetic flakes on master: a different test failed per attempt, in crates
  this PR does not touch. The final Bazel run (attempt 3) is fully green.

Durable reference: [`architecture.md`](../../../packages/tddy-telegram-control/docs/architecture.md),
[`session-notifications.md`](../../../packages/tddy-session-activity/docs/session-notifications.md),
[`flat-dependencies.md`](../guides/flat-dependencies.md).
