# 2027-01-02 — The session host names the host service's interface

**Type:** Refactor (#1733, `#flat-t4` 24d)

- `tddy-session-lifecycle` names `tddy-host-service/api` and not the implementation (allowlist row P295 is cut). No
  RPC, message on the wire or file on disk changes.
- `with_github_cli` takes any `HostGithubCli` and `github_cli()` returns the port. A host given none refuses with
  `gh could not answer: this host was given no gh`; `tddy-daemon` gives it the `gh` on the spawned child's `PATH`.
- `with_askpass_endpoint` takes the endpoint by its `OperatorPassphrase` and `VaultPassphraseAsker` ports.
- The ssh-key handler's agent socket comes from `InstalledAgentSockets`, which `tddy-daemon` installs.
- The re-exports of the host service's modules are gone; `peer_routing` is re-exported from the interface.
- `test_util::wait_until_peer_discovered` moved to `tddy-daemon/tests/peer_discovery`.
- `passphrase_notices_acceptance` and `tool_session_local_gh` are in `whole/wiring-tests`.
