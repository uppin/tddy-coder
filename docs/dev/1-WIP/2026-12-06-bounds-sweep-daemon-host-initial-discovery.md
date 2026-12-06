# Initial discovery: `#bounds` sweep (3 of 3): daemon host

**Date**: 2026-12-06 · **Tree**: `origin/master` `86f52d386`
**Method**: text outlines and greps only. No cargo and no rust-analyzer, because the build slot was held.

## Re-measurement

| # | File | Recorded | Master |
|---|---|---|---|
| 9 | `tddy-daemon-rpc/src/exec_tool/project_home.rs` | 518 | 518 prod / 518 whole |
| 11 | `tddy-daemon-kernel/src/agent_tool_sockets.rs` | 512 | 512 / 515 |
| 13 | `tddy-session-lifecycle/src/connection_service.rs` | 525 (older counter) | gate counter **15** (stops at `#[cfg(test)] use` at L16) · whole file **600** · `restructure lines` ~437 on 2026-11-20 |
| 14 | `connection_service/svc_host_builders.rs` `DaemonSessionHost::new` | 97 | **108** (L37–144), 10 params |

## The `#[path]` engine defect

`grep -rn '#\[path' packages/<crate>/src`:

- `tddy-daemon-kernel/src/agent_tool_sockets.rs:514`: `#[path = "agent_tool_sockets_tests.rs"]`. This
  is the file being split.
- `tddy-daemon-rpc/src/work_queue/project_stacks.rs:309`: `#[path = "project_stacks_unit_tests.rs"]`.
- `tddy-agent-launch`, the crate where the TODO was found: **no `#[path]` left**, only comments
  that cite the defect.

The message `` `mod {}` leads to neither `{}.rs` nor `{}/mod.rs` in {} `` is produced in two places:
`packages/tddy-code-restructuring/src/crate_move/module_files.rs:80` and
`packages/tddy-code-restructuring/src/backends/rust/module_reparent/survey.rs:215`
(`files_of_the_module` → `file_of_child`).

## Outlines

- **`agent_tool_sockets.rs`**: `user_socket_path_for_user` L60, `user_socket_fds` L84,
  `InheritedAgentToolSocket` L109, `adopt_user_sockets_from_environment` L120,
  `adopt_user_descriptors_on` L136, `AgentToolSocketPlacement` L156, `BoundServer` Drop L178,
  `AgentToolSockets` L188 + impl L205 (169), `acquire_agent_tool_socket_on` L382 (47),
  `bind_embedded_socket_on` L429 (26), `serve` L455 (58).
- **`project_home.rs`**: `mod terminal;` and the other child declarations plus `use` lines (L32–102),
  `empty_coding_agents` L103, `impl ExecToolRpcHandler` L118 (238), `DaemonProjectHome` L356 (66),
  its impl L422 (81), `registered_project` L508.
- **`connection_service.rs`** (600 whole): 58 `mod` lines, 55 `use` / `pub use` lines, 22
  `#[cfg(test)] mod *_tests;` declarations, 269 comment lines, 67 blank lines.
  `DaemonSessionHost` runs L69–293 (65 doc-commented fields). `DaemonRpcHandler` runs L425–476: doc,
  struct and a one-method impl. `connection_service/daemon_rpc_handler.rs` already exists (it holds
  `BoundJailSession`).
- **`DaemonSessionHost::new`**: `let HostStores { … } = build_host_stores(…)` (L51–58), then one
  `Self { … }` literal. Of its 65 fields, 11 are no-op ports (`Arc::new(No…)`), 17 are `None` slots
  installed later by `with_*`, and 15 are fresh in-memory stores. The rest are the parameters and
  the `HostStores` parts. The 2026-11-10 engine attempt was refused (missing imports for builder
  types, early returns in the range).
- **Access fan-out** of those 43 grouped fields: about 139 sites in `tddy-session-lifecycle/src`,
  counted with `grep -rnE "(self|host|conn|this|svc)\.<field>\b"`. None are outside the crate,
  because the fields are private.

## In-flight overlap

#1168 (n17) touches `tddy-daemon-kernel/src/config.rs`,
`tddy-session-lifecycle/src/terminal_session_adapter.rs` and `…/terminal_session_adapter/session_process_roots.rs`.
**None of these are in this PR's targets.** Step 5's access rewrites could touch
`terminal_session_adapter.rs` only if it reads one of the grouped fields. Re-check at rebase.
