# 2027-01-02 — The ssh-agent lookup is installed by the daemon

**Type:** Refactor (#1719, `#flat-t4` 24b)

- The crate names `tddy-host-service/api` only (row P326 cut).
- `service_util::set_agent_sockets` installs the process's lookup, beside `set_user_shells`;
  `InstalledAgentSockets` reads it and refuses by name when none is installed.
- `git_remote_ssh_env_for(os_user)` takes no filesystem. `supervised_shell_for_user` no longer uses the one it takes.
