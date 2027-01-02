# tddy-session-lifecycle-whole-wiring-tests

Flat-dependency class: `wiring_tests_only` (`testonly`). The suites of `tddy-session-lifecycle` that
wire it to another deep module's implementation, which `tddy-session-lifecycle` itself may not name:

- `session_room_acceptance.rs` (LiveKit), `refused_delete_keeps_the_session_acceptance.rs`,
  `remote_managed_worktree_acceptance.rs`, `split_session_roster_routing_acceptance.rs` and
  `supervisor_spawn_delegation.rs` install the LiveKit plugin of `tddy-daemon-livekit`.
- `host_launch_one_call_start_acceptance.rs` installs a launch script through the roster of
  `tddy-host-roster`.
- `managed_codebase_workflow_acceptance.rs` installs the workflow recipes of `tddy-workflow-recipes`:
  it asserts the start goal of the real `tdd` recipe and the refusal of an unknown recipe name.
- `token_renewal_constants_agree.rs` compares the constants of `tddy-session-tool-client` with those of
  `tddy-agent-launch`.
- `freeze_watchdog.rs` (the watchdog captures a session gone quiet mid-turn) and
  `agent_capture_notification.rs` (a capture taken before a kill raises a notification naming it)
  install the OS's real capturer of `tddy-process-capture`, whose api alone `tddy-session-lifecycle`
  names (`P594` cut).
- `tool_session_local_gh.rs` gives the host the `gh` of `tddy-host-service`, and
  `passphrase_notices_acceptance.rs` raises prompts on its registry and askpass endpoint (`P295` cut).

The fixtures stay in `packages/tddy-session-lifecycle/tests/` and are named with `#[path]`.
