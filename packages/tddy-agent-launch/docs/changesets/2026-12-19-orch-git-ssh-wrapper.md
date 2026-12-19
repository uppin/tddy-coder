# 2026-12-19 — Local and orchestrated sessions settle SSH keys through `tddy-tools git-ssh`

**Type:** Bug Fix

`#orch-git-ssh` 1/2 ([#1243](https://github.com/uppin/tddy-coder/pull/1243)).

- `owner_subject` recorded on local CLI start, resume (backfill) and spawned child (`SessionAccountAccess::subject()`).
- `target_ssh_key.rs`: `DaemonOwnSessionSshKeys` settles a session without a target locally through `SessionSshKeyHandler` (`agent_socket` returned) and one with a target through `TargetSshKeyHandler`.
- `cli_agent_steps.rs`, `cli_agent_steps/resumed_wiring.rs`, `notify_env.rs`: every CLI start and resume has a `hook_token`; specs without `operator_notify` get `own_session_env` in the session pointer. Hooks and the answer-wait stay with `Capability::Hooks`.
- Behaviour: a target start of an agent without `Capability::Hooks` now installs the `tddy-tools` shim and follows its hook log (`harness_launch.rs` keys both on the hook token).
- Code issues re-measured: `resume.rs` 541 → 540, `wire_session_agent` 105 → 117, `resumed_session_wiring` 106 → 115 lines. Docs: [module-layout.md](../module-layout.md).

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-19-orch-git-ssh-wrapper.md).
