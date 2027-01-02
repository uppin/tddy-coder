# flat-t4 24e: the RPC handlers name the host service's interface

Row P138 of the flat-dependency allowlist is gone. `tddy-daemon-rpc` names `tddy-host-service/api` only, its own tests
included. The wired daemon behaves as before. Detail:
[the daemon-rpc entry](../../../packages/tddy-daemon-rpc/docs/changesets/2027-01-02-flat-t4-host-service-interface.md),
[the host-service entry](../../../packages/tddy-host-service/docs/changesets/2027-01-02-caller-hosts-port.md).

## Decisions

- One new port, `CallerHosts` (the two listings and the resolving of a derived host): `HostService` has associated
  stream types, so it is not object-safe.
- Its listings answer the generated messages, so the reading of `outcome` and the default texts stay in the handler.
- The forked `gh` keeps a slot of its own. The host's `gh` goes through the supervisor when there is one, so using it
  would change behaviour. Handlers given no forked `gh` refuse by name; nothing is fallen back to.
- A worktree restore asks the process-wide ssh-agent lookup the daemon installs, as #1719 and #1733 do.
- `ResolvedDerivedHost` and `DerivedHostResolutionError` moved to the interface, and three suites (11 tests) to the
  wiring parts, all by hand: hand move (operator, 2027-01-02).
