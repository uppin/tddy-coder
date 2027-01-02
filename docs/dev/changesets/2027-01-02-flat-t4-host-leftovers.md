# 2027-01-02 — Screen sharing and split sessions name the host service's interface

**Type:** Refactor (#1719, `#flat-t4` 24b, first of four PRs for the node)

- `tddy-screen-sharing` and `tddy-session-split` name `tddy-host-service/api` and not the implementation. Allowlist rows
  P237 and P326 are cut. No RPC, file format or message changes.
- The interface gained the host prompts and their registry port, the host keypair, the desktop targets and their store
  port, the `AgentSocketResolver` port and forwarding over a `PeerRouting`. `tddy-host-service` shows the moved names at
  their old paths.
- A split session asks `InstalledAgentSockets`. `tddy-daemon` installs the live lookup with `set_agent_sockets`; in a
  process that installs none, a daemon-run git uses the ambient environment and says so in a warning.
- `git_remote_ssh_env_for` no longer takes a filesystem; `ScreenSharingServiceImpl::running_bridge` is new.
- The host-desktop suite of `tddy-screen-sharing` is in its wiring part (`host_desktop_streams_acceptance`, 17 tests).
- Code issue closed: `tddy-host-service` oversized-file `host_prompts.rs`, 571 → **330** production lines (budget 500).
  The interface half is `api/host_prompts.rs`, 252 lines.

## Left of node 24b

| Node | Row | After |
|---|---|---|
| 24c | P19 `tddy-agent-launch` | this change |
| 24d | P295 `tddy-session-lifecycle` | this change, 24c, #1686. `installs.askpass` becomes the two asker traits; the `gh` port goes through the builders, since `HostAssembly` cannot hold interface-typed fields; `wait_until_peer_discovered` and several suites move to test support and wiring parts |
| 24e | P138 `tddy-daemon-rpc` | this change, 24c, 24d. `attach_host_service` takes a `DerivedHosts` port in the interface (the two listings and `resolve_derived_host`), in place of the `OnceLock<Arc<HostServiceImpl>>` |
