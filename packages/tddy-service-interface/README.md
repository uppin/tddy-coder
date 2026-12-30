# tddy-service-interface

**Class: `interface`** — the generated protocol of `tddy-service`, a crate of its own: the
protobuf / connect-rpc / tonic code compiled from this crate's `.proto` files, the combined
`SERVICE_DESCRIPTOR_BYTES` for gRPC reflection, `tonic_status` (`to_tonic_status` / `to_rpc_status`,
the one conversion pair every tonic adapter converts through), the wire coordinates and broadcast
constants (`service_coordinates`, `session_activity`, `session_agents`, `worktree_activity`,
`participant_identity`), the redacted `Debug` impls of the generated credential-carrying types, the
Codex OAuth scan and validation helpers, and the pure mappings (`convert`, `agent_activity`) from
plain data onto generated messages. The ACP messages are `tddy-service-acp`'s, and the replay of a
session's transcript is `tddy-service-replay`'s. It depends on libraries, contracts and
other interfaces only; it holds no implementation, so any crate that needs nothing but the protocol
depends on this crate instead of `tddy-service`.

`tddy-service` — the deep module whose protocol this is — depends on this crate and re-exports it,
so every existing `tddy_service::proto::…` path keeps resolving. The service implementations, the
transcript I/O and the conversions that reach `tddy-core` stayed there.
