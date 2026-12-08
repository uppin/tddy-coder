# 2026-12-06 — the `#bounds` daemon-host sweep: the engine's `#[path]` refusal fixed, three host files split, `DaemonSessionHost::new` regrouped

**Type:** Refactor
**Streak:** `#bounds` n15 of 15 · PR #1174 · base `master` (standalone; #1172 and #1173 are the other
sweep PRs)

The engine fix came first, TDD: `tddy-tools restructure move_item` refused **every** move in a crate
holding one `#[path]`-placed module — the module-file walk resolved each `mod x;` from the module
directory alone (`x.rs` or `x/mod.rs`), never reading the attribute. `agent_tool_sockets.rs`'s
`#[path = "agent_tool_sockets_tests.rs"] mod tests;` was the live blocker. The scanner now reads the
attribute (from the raw text between the masked tokens' `=` and `]`) and the walk resolves such a
child against the **declaring file's own directory**, as rustc does — for an inline module, against
the directory the inline module would be a `mod.rs` of. Reproduced red on master by
`tddy-code-restructuring`'s `move_item_path_attribute_acceptance` suite (three tests), then green
with the fix. The same message's second site (`module_reparent/survey.rs`) needed nothing: refusing
a `reparent_module` of an attribute-placed module is by design, and its guard fires first. The
engine TODO `2026-12-05-restructure-move-item-ignores-path-attr` is deleted by the fixing commit.

The splits it unblocked, all engine moves (`check --deep`, apply, `verify --against HEAD` clean
each):

- **`tddy-daemon-kernel` `agent_tool_sockets.rs`** 515 → 387 whole lines (~384 production): the
  LISTEN_* descriptor reading, the inherited-socket adoption and the socket acquisition
  (`acquire_agent_tool_socket_on`, `bind_embedded_socket_on`) moved to `agent_tool_sockets/bind.rs`
  (145 lines), `reexport: outside` — the facades keep `tddy-daemon` and `tddy-session-lifecycle`'s
  old paths. Closed `oversized-file-agent-tool-sockets` at **384 production lines**.
- **`tddy-daemon-rpc` `exec_tool/project_home.rs`** 534 → 327 whole lines (~325 production):
  `DaemonProjectHome`, its impl and `registered_project` moved to `project_home/daemon_home.rs`
  (217 lines), callers re-pointed, moved private members widened `pub(super)`. Closed
  `oversized-file-project-home` at **~325 production lines**.
- **`tddy-session-lifecycle` `connection_service.rs`**: `DaemonRpcHandler` (struct, doc, `host()`)
  moved into the existing `connection_service/daemon_rpc_handler.rs` (300 → 347 lines), widened
  `pub(super)` for its builder — 600 → 557 whole lines. Closed
  `oversized-file-connection-service` at **288 by `tddy-tools restructure lines`** (413 whole) —
  the operator's closure counter for this record.

And the one hand move the operator consented to (2026-12-06, *"Hand-group the defaults"*): the
host's 43 constant fields left the 65-field `DaemonSessionHost` and its ~85-line builder literal
for three groups in the new `connection_service/svc_host_groups.rs` — `HostPorts::unwired()` (the
no-op ports), `HostInstalls` (the `None` slots the `with_*` builders fill; its `rpc_families` field
keeps the `pub(crate)` reach the field had on the host) and `HostRegistries` (the fresh in-memory
stores) — fields keeping their names and doc comments, 122 access sites gaining one hop
(`self.metrics` → `self.installs.metrics`). `DaemonSessionHost::new` 108 → **57** lines, closing
`complexity-svc-host-builders-new`; the comment multiset is preserved.

Local gates were scoped per package (`cargo check --tests`, clippy `-D warnings`, fmt; the kernel
package also ran its full suite — green, failing set equal to its empty baseline). The
`tddy-daemon-rpc` and `tddy-session-lifecycle` **test runs are CI's**: the local baseline build
exceeded the build host's disk (the engine acceptance suites alone filled it once); master is green
on both packages, so the post-move failing set must be empty on CI.

New debt recorded by the wrap's file-length gate, none of it grown by this PR:
`oversized-file-project-home-watches` (509 production lines, 509 → 509 through this PR). One
alert with no record: `agent_tool_sockets_tests.rs` (576 → 578 whole lines) — a `#[path]`-placed
unit-test file, which the length gate excludes from the budget by design; the +2 are the engine's
re-pointed import lines, and splitting the placed test module is a future planner's question, not
this sweep's.
