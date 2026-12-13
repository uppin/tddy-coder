# Initial discovery — host-launch script store (n1)

## Exploration 1 — whole work

See the whole-work conclusions: roster model in
`packages/tddy-host-roster/src/model.rs` (`RosterRecord.manual` plus a flattened
`extra` mapping that already preserves unknown keys), atomic store in
`src/store.rs`, roster RPCs in `packages/tddy-service/proto/host.proto`, port in
`packages/tddy-host-service/src/host_roster_port.rs`, task tools in
`packages/tddy-daemon-rpc/src/exec_tool/host_tools.rs`. Scripts attach by host
id in a new list on `RosterRecord`, so automatic entries can carry scripts too,
not only manual ones.

## Exploration 2 — node seams

- Hash: SHA-256 hex of the exact body bytes, computed at put time and returned
  on get; the stored body is the source of truth.
- Examples are embedded text in `tddy-host-roster` chosen by `RosterHostKind`;
  Daemon and VM kinds get a clear unsupported error, never a guessed script.
