# 2026-12-19 — Local and orchestrated sessions settle SSH keys through `tddy-tools git-ssh`

**Type:** Bug Fix

`#orch-git-ssh` 1/2 ([#1243](https://github.com/uppin/tddy-coder/pull/1243)).

Orchestrated workers and plain local CLI sessions running git with `GIT_SSH_COMMAND="tddy-tools git-ssh"`
failed on every SSH operation. Five defects on that path are fixed:

- **Owner recorded** — local CLI start, resume (backfilled from the caller) and `start_spawned_cli_child` record `owner_subject` ([agent-launch entry](../../../packages/tddy-agent-launch/docs/changesets/2026-12-19-orch-git-ssh-wrapper.md)).
- **Local settlement** — `OwnSessionSshKeys` settles a session with no target on the daemon host through `SessionSshKeyHandler`; target sessions keep `TargetSshKeyHandler`.
- **Credentials for every agent** — every CLI start and resume carries a `hook_token` and the own-session coordinates in the session pointer (`<session_dir>/session.json`); `SettleOwnSshKey` no longer requires `Capability::OperatorNotify` ([session-activity entry](../../../packages/tddy-session-activity/docs/changesets/2026-12-19-orch-git-ssh-wrapper.md)).
- **`agent_socket`** — `SettleOwnSshKeyResponse.agent_socket = 3` and `SshKeyResponse::Ready { agent_socket }` carry the settled daemon-host agent socket, and `tddy-tools git-ssh` exports it as `SSH_AUTH_SOCK` ([service](../../../packages/tddy-service/docs/changesets/2026-12-19-orch-git-ssh-wrapper.md), [toolcall](../../../packages/tddy-toolcall/docs/changesets/2026-12-19-orch-git-ssh-wrapper.md), [tools](../../../packages/tddy-tools/docs/changesets/2026-12-19-orch-git-ssh-wrapper.md)).
- **Target shim** — `tddy-host-roster`'s `shim_script.sh` delegates `git-ssh` to the next `tddy-tools` on `PATH` and fails readably when none exists ([entry](../../../packages/tddy-host-roster/docs/changesets/2026-12-19-orch-git-ssh-wrapper.md)).

Decisions and behaviour:

- `SSH_AUTH_SOCK` is delivered in the settle answer (operator-approved 2026-12-15), so a mid-session agent restart cannot leave a stale launch-time variable, and target sessions' pinned socket is untouched.
- `ReportOperatorNotification` and `RenameOwnSession` keep their `OperatorNotify` gate.
- Because every CLI start now mints a hook token, a **target start of an agent without `Capability::Hooks` now installs the `tddy-tools` shim on the target and follows its hook log** (`harness_launch.rs` keys both on the hook token). That is what lets `git-ssh` reach the real `tddy-tools` through the shim.
- Deferred: a session started before this change by an agent without `operator_notify` has no recorded hook token, and a resume reuses only a recorded one, so its `git-ssh` cannot settle until the session is restarted — [todo](../todo/2026-12-19-pre-existing-sessions-have-no-hook-token-for-git-ssh.md).
- Code issues re-measured, not split: `opencode_cli_spawn/resume.rs` 541 → 540 production lines; `wire_session_agent` 105 → 117 lines and `resumed_session_wiring` 106 → 115 lines (both still over 60, unclaimed).
- Product changelog: [docs/ft/daemon/changelog/2026-12-19-orch-git-ssh-wrapper.md](../../ft/daemon/changelog/2026-12-19-orch-git-ssh-wrapper.md).
