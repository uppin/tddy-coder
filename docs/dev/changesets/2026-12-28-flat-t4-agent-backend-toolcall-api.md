# 2026-12-28 — The tool-call and coding-backend interfaces, and the facilitating-daemon port

**Type:** Refactor

PR #1543 (`#flat-t4`) cuts the allowlist rows `P6` (`tddy-agent-backend` → `tddy-toolcall`), `P218`
(`tddy-presenter` → `tddy-toolcall`), `P399` (`tddy-workflow-engine` → `tddy-toolcall`), `P214`
(`tddy-presenter` → `tddy-agent-backend`), `P397` (`tddy-workflow-engine` → `tddy-agent-backend`), `P171`
(`tddy-discovery` → `tddy-agent-backend`), `P174` (`tddy-discovery` → `tddy-session-tool-client`), `T15`
(`tddy-daemon-sandbox` → `tddy-session-tool-client`) and `T24` (`tddy-sandbox-darwin` →
`tddy-session-tool-client`). No wire or file format changes.

- `tddy-toolcall/api` is new: the relay's values and ports, with the transition-handler slot and the
  process-wide submit result.
- `tddy-agent-backend/api` holds the `CodingBackend` port and its values. `SharedBackend::stub()` is
  `stub_shared_backend()`.
- `FacilitatingDaemon` is a port of `tddy-session-tool-client`'s `:api`; its implementation is in that crate
  and `tddy-tools-cli` installs it into discovery's roster.
- The suites that drive the real client through a jail are in `whole/wiring-tests` packages of
  `tddy-daemon-sandbox` and `tddy-sandbox-darwin`; the roster-stream suite is in `tddy-daemon-rpc`'s.
- `tddy-core` names `tddy_changeset::api` explicitly, since two of its glob re-exports carry an `api` module.
- Left in the allowlist: `P86`, `P87`, `P89` (`tddy-coding-agent-specs` / `tddy-coding-subagent`) and `P374`,
  `P380` (`tddy-tools`).
- Code-issue measurements (production lines, all stay open): `tddy-discovery` `roster/conversation.rs`
  580 → 582, `roster/stream.rs` 547 → 547.

Durable reference: [`tddy-toolcall`](../../packages/tddy-toolcall/docs/architecture.md),
[`tddy-agent-backend`](../../packages/tddy-agent-backend/docs/architecture.md),
[the roster](../../packages/tddy-discovery/docs/roster-and-subagent-runtime.md).
