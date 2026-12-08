# 2026-12-06 — `DaemonRpcHandler` moves beside the jail bridge; the host's constant defaults regroup

**Type:** Refactor
**Streak:** `#bounds` n15 of 15 · PR #1174 · base `master` (standalone)

Two changes to `connection_service`, one engine move and the operator-consented hand regrouping
(2026-12-06, *"Hand-group the defaults"*):

- **`DaemonRpcHandler`** — the struct, its doc and its `host()` upgrade — left
  `connection_service.rs` for the existing `connection_service/daemon_rpc_handler.rs`, beside the
  `BoundJailSession` and the `HostRpcHandler` impl it serves; the engine widened the struct and its
  fields to `pub(super)` for its builder and tidied the destination's now-redundant import.
  `connection_service.rs` 600 → 557 whole lines; `daemon_rpc_handler.rs` 300 → 347.
- **The constant defaults** left the 65-field `DaemonSessionHost` and its ~85-line builder literal
  for three groups in the new `connection_service/svc_host_groups.rs` — `HostPorts::unwired()` (the
  no-op ports), `HostInstalls` (the `None` slots the `with_*` builders fill; its `rpc_families`
  field keeps the `pub(crate)` reach the field had on the host) and `HostRegistries` (the fresh
  in-memory stores) — fields keeping their names and doc comments, 122 access sites gaining one
  hop. `DaemonSessionHost::new` 108 → **57** lines (the final measurement that closed
  `code-issues/complexity-svc-host-builders-new.md`); `connection_service.rs` 557 → **413** whole
  lines, **288 by `tddy-tools restructure lines`** — the operator's closure counter for
  `code-issues/oversized-file-connection-service.md`. The comment multiset is preserved: 43 field
  doc comments moved verbatim, the literal's four field-specific comments carried across, nothing
  deleted. Seven same-named fields on other types (`LocalExecTools`,
  `CliManagerTerminalRoster`, `TurnLoopsThisDaemonCanOpen`) were caught untouched by the compile
  gate.

Scoped gates: `cargo check --tests`, clippy `-D warnings`, `cargo fmt` — clean. The package's test
run is CI's (the local build exceeded the build host's disk); master is green on this package, so
the post-move failing set must be empty on CI.
