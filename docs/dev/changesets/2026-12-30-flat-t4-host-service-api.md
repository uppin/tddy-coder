# 2026-12-30 — A host-service api for routing, lifecycle and registry ports

**Type:** Refactor

PR #1589 (`#flat-t4` 24) cuts the allowlist rows `P116`, `P183`, `P264`, `P274`, `P355` and `P388`
(`tddy-daemon-livekit`, `tddy-host-roster`, `tddy-session-agents`, `tddy-session-files`,
`tddy-telegram-control` and `tddy-vm` → `tddy-host-service`) without a behaviour change.

- New interface `tddy-host-service/api`: the eligible-daemon values and port, `PeerRouting` and its
  routing rules, the host-registry, host-lifecycle and hosts-roster ports, and the derived-host source.
- Forwarding a call to a peer (`rpc_served_by_peer`, `stream_served_by_peer`) stays in the
  implementation as the `PeerForwarding` trait (`tddy_host_service::peer_forwarding`).

## Decisions

- Five planned rows are restored unchanged, each needing a much larger cascade than planned:
  `P19` (`tddy-agent-launch`) names `GithubCli`, `AskpassEndpoint`, `WellKnownAgentSockets` and the
  Coder and host-session types, and five vault-unlock suites build the real `HostServiceImpl`;
  `P138` (`tddy-daemon-rpc`) holds `Arc<HostServiceImpl>`; `P295` (`tddy-session-lifecycle`) names the
  same types and its `test_util` builds `HostServiceImpl`; `P237` (`tddy-screen-sharing`) has a
  1,401-line inline suite over private items with the real keypair, target store and prompt registry;
  `P326` (`tddy-session-split`) would thread the agent-socket lookup through about 30 call sites.
- `PeerRouting` is a value in the api: it holds the config, the eligible-daemon port and the kernel's
  `CommonRoom`, and only classifies. Rejected: a routing port trait, which nothing needs; and keeping
  the forwarding methods on it, which puts I/O in an interface.
- `tddy-host-service` keeps its public surface: it re-exports its api (`api`) and, at its own module
  paths, what moved there (`multi_host`, `peer_routing`, `host_roster_port`, and the types of
  `host_registry`, `host_lifecycle` and `derived_hosts`), as other split crates do (`tddy-task`,
  `tddy-lsp`, `tddy-session-store`). The six cut crates name `tddy_host_service_api`.
- `tddy-daemon-livekit` no longer re-exports `PeerRouting`; no caller named it there.
- The `ssh_agent`, prompt, keypair and desktop-target ports are not moved: no cut row uses them.

Durable reference: [`host-service.md`](../../../packages/tddy-host-service/docs/host-service.md),
[`flat-dependencies.md`](../guides/flat-dependencies.md).
