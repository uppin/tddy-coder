# 2027-01-02 — The RPC handlers name the host service's interface

**Type:** Refactor (#1739, `#flat-t4` 24e)

- `tddy-daemon-rpc` names `tddy-host-service/api` and not the implementation (allowlist row P138 is cut). No RPC,
  message on the wire, tool answer or error text changes in the wired daemon.
- `attach_host_service` takes the `CallerHosts` port.
- `attach_forked_gh` takes the `gh` a session's account access asks. `tddy-daemon` attaches the one on the spawned
  child's `PATH`; handlers given none refuse with
  `gh could not answer: this daemon was given no gh for its sessions' accounts`.
- A worktree restore finds the ssh-agent through `InstalledAgentSockets`. In a process that installed none it warns
  and fetches with the ambient environment.
- A test daemon's default hosts reach none (`test_util`).
- `repoint_local_gh_token` is in `whole/wiring-tests`; `start_options_acceptance` and
  `project_home_start_target_acceptance` are in `whole/worktree-tests`.
