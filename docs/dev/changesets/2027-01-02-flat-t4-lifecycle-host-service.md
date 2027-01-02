# flat-t4 24d: the session host names the host service's interface

Row P295 of the flat-dependency allowlist is gone. `tddy-session-lifecycle` names `tddy-host-service/api` only; the daemon gives the
session host its `gh` and askpass endpoint. The daemon behaves as before. Detail:
[the package entry](../../../packages/tddy-session-lifecycle/docs/changesets/2027-01-02-host-service-interface.md).

## Decisions

- A host given no `gh` holds one that refuses by name, not an `Option` checked by each reader. It runs nothing, so it is no fallback.
- The ssh-agent lookup is the process-wide one agent launch reads for the same sessions.
- `tddy_session_lifecycle::peer_routing` stays and names the interface: 109 files name it, and dropping it cuts nothing.
- The row of `tddy-daemon-rpc` on the host service (P138) is left to node 24e.
- The two test files and `wait_until_peer_discovered` were moved by hand (operator, 2027-01-02).
