# tddy-daemon-rpc-whole-wiring-tests

Flat-dependency class: `wiring_tests_only` (`testonly`). Tests of `tddy-daemon-rpc` that drive
`tddy-session-tool-client`'s real transport implementation against the daemon RPC handlers, so
`tddy-daemon-rpc` itself depends only on `//packages/tddy-session-tool-client/api` and carries no
edge to `tddy-session-tool-client`'s implementation (`P147` cut):

- `approval_round_trip_through_the_tool_client.rs` drives `request_approval_via_rpc_transport`
  against an in-process `ExecToolService`.
- `remote_codebase_clone_placement_acceptance.rs` drives `conversation_worktree` and
  `diff_conversation_worktree` over the daemon's `/rpc` HTTP relay to a codebase host. `-in-jail-conversation-acceptance` drives an in-jail `tddy-sandbox-runner --stdio` and the
  daemon's conversation RPCs through the jail's tool-IPC socket: it needs the sandbox
  implementation (`SandboxHandle`, the egress-log diagnostics) and a real Seatbelt jail, which
  `tddy-daemon-rpc` itself may not depend on (`T62` cut).
- `roster_stream_over_daemon_http_integration.rs` follows the daemon's session-agent roster through
  discovery's follower, with the `SessionToolFacilitatingDaemon` that `tddy-tools` installs.
- `sandboxed_codebase_seatbelt_acceptance.rs`, `workspace_tool_sandbox_seatbelt_acceptance.rs`,
  `sandboxed_codebase_lifecycle_exec_tool_acceptance.rs` and
  `sandboxed_codebase_placement_exec_tool_acceptance.rs` start a real workspace jail, so they install
  the platform sandbox backend from `tddy-daemon-sandbox-whole`.
- `project_home_metrics_tools_acceptance.rs` lists and queries the series of the real SQLite
  `MetricsStore`, and `terminate_session_capture_acceptance.rs` reads what the OS's real capturer
  leaves of an agent that outlived its stop grace. `tddy-daemon-rpc` names only the two crates'
  apis (`P140`, `T71` cut); both suites share its `tests/support` with `#[path]`.

- `project_automations_rpc_acceptance`, `project_home_automation_events_acceptance` and
  `project_home_automation_tools_acceptance` keep and run automations with the real `AutomationStore`
  and engine of `tddy-automations`; `tddy-daemon-rpc` names only that crate's api (`P124` cut). They
  share its `tests/support` with `#[path]`.

So too the suites that run a daemon's handlers with the peer routing of `tddy-daemon-livekit`, which
`tddy-daemon-rpc` itself may not name (`T9` cut). No LiveKit server is needed:

- projects: `add_project_key_gate`, `add_project_to_host`, `create_project`, `list_project_branches`,
  `list_projects_local_only`, `list_projects_multi_daemon_aggregation`, `set_project_accounts`,
  `set_project_default_branch`, `set_project_local_gh`, `project_orchestrator_defaults_rpc`,
  `project_home_session_entry`, `supervisor_clone_delegation`;
- peers: `non_blocking_peer_fanout`, `relay_peer_forwarding`, `remote_managed_worktree_exec_tool`,
  `cross_host_stack_parent`, `cross_host_back_channel_after_restart` (which shares
  `tddy-daemon-rpc`'s `tests/support/` with `#[path]`).

The suites that follow sessions through the real notification log, watch store and bus of
`tddy-session-activity`, which `tddy-daemon-rpc` reads only through that crate's `api/` and `rules/`
(`P144` cut). The hosts that keep those stores are built by `tests/support` under the
`session-stores` feature, which only this part turns on:

- watches: `activity_watch`, `cross_host_watch`, `watch_follow_unreachable_host`,
  `project_home_session_watch`, `project_home_session_ended`, `project_home_watch_stream`,
  `project_home_watch_wake`, `project_home_watch_wait_windows`;
- waits and inbox: `project_home_wait`, `project_home_pending_waits`, `session_messages`;
- notifications: `notify_operator_tool`, `path_access_elicitation`.

And the suite that runs a daemon's handlers over the real model registry, which `tddy-daemon-rpc`
reads only through `//packages/tddy-model-registry/api` (`P141` cut):

- `registry_assistant_as_agent_acceptance.rs` creates assistants in a real `ModelRegistryStore` and
  resolves them through `ListSubagents` and `StartSession`.
