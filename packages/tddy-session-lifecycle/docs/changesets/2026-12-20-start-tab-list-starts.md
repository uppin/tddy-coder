# 2026-12-20 — Dismissing a session start

**Type:** Feature

Every `SessionService` impl answers `DismissSessionStart` — the production impls by delegating
to `tddy_agent_launch`'s dismiss handler at the session coordinate, the test host by forwarding
to the service it wraps, and the handler that does not serve starts with `UNIMPLEMENTED`.
Pinned by `tests/session_list_starts_acceptance.rs` (8 tests over a real streamed start).
Cross-package record:
[start-tab list-starts](../../../../docs/dev/changesets/2026-12-20-start-tab-list-starts.md).
