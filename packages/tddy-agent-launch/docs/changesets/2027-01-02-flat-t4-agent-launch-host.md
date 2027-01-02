# 2027-01-02 — Agent launch names the host service's interface

**Type:** Refactor (#1720, `#flat-t4` 24c)

- `tddy-agent-launch` names `tddy-host-service/api` and not the implementation (allowlist row P19 is cut). No RPC,
  file format or message changes.
- `LaunchSessions.askpass` is `OperatorAskers`, the endpoint by its `OperatorPassphrase` and `VaultPassphraseAsker`
  ports. The ssh-agent lookup is `InstalledAgentSockets`, which `tddy-daemon` installs.
- `SessionAccountAccess` builds no `gh` of its own: `with_github_cli` takes any `HostGithubCli`.
- `host_session_service` (one file, 16 tests) came here from `tddy-host-service`; so did its page.
- The four suites over a real `sshd` (14 tests) are in `whole/wiring-tests`.
