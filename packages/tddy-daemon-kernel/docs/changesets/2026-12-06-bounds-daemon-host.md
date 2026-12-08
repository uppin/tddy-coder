# 2026-12-06 — the socket acquisition moves to `agent_tool_sockets/bind.rs`

**Type:** Refactor
**Streak:** `#bounds` n15 of 15 · PR #1174 · base `master` (standalone)

Engine moves (two plans, one per seam): the `LISTEN_*` descriptor reading (`user_socket_fds`), the
inherited-socket adoption (`InheritedAgentToolSocket`, `adopt_user_sockets_from_environment`,
`adopt_user_descriptors`, `adopt_user_descriptors_on`) and the socket acquisition
(`acquire_agent_tool_socket_on`, `bind_embedded_socket_on`) left `agent_tool_sockets.rs` for
`agent_tool_sockets/bind.rs`, with the `pub use` facades `agent_tool_sockets.rs` keeps for the
callers in `tddy-daemon` and `tddy-session-lifecycle`; the engine re-pointed the placed test
module's reference and widened `acquire_agent_tool_socket_on` to `pub(super)` for its one caller in
the origin. `agent_tool_sockets.rs` 515 → 387 whole lines (**384 production** — the final
measurement that closed `code-issues/oversized-file-agent-tool-sockets.md`); `bind.rs` 145.

The file's own `#[path]`-placed test module is the shape the sweep's engine fix unblocked: the
moves ran `check --deep` and apply clean over a crate holding one, and `verify --against HEAD`
accounted for every statement. Scoped gates: `cargo check --tests`, clippy `-D warnings`,
`./test -p tddy-daemon-kernel` — green, failing set equal to the baseline (empty).
