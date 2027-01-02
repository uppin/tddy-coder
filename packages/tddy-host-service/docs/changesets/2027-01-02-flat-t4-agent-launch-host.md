# 2027-01-02 — The interface holds the Coder ports and a `gh` port

**Type:** Refactor (#1720, `#flat-t4` 24c)

- `api/` gained `coder_workspaces` (the credential and listing ports and their values) and `github_cli` (`GhUser`,
  `GithubCliRefusal` and the `HostGithubCli` port, which `GithubCli` implements). `tddy-host-service` shows the moved
  names at their old paths.
- `host_session_service` moved to `tddy-agent-launch`, its only production user.
