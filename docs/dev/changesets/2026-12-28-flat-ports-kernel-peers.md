# 2026-12-28 — The kernel's peer forwarding went behind a port, and the three peer-routing subsystems hold the api

**Type:** Refactor

- `#flat-ports` 16/16 (stack `kernel`, position 3 of 3, on `#1481`). Deleted the allowlist rows
  `P114` (`tddy-daemon-livekit` → `tddy-daemon-kernel`), `P190` (`tddy-host-service` →
  `tddy-daemon-kernel`) and `P273` (`tddy-session-files` → `tddy-daemon-kernel`) — from
  `allowlist.json` and from `MAY_STAY` of `guard_test.py` in the same commit, so the guard named the
  edges red until every one was cut.
- The whole peer-forwarding surface moved into the kernel's `:api`
  (`packages/tddy-daemon-kernel/api/`), beside the interface values `#flat-ports` p2 and p10 already
  put there: `CommonRoom`, the typed peer calls (`peer_calls`), the stream relay, the routing
  vocabulary (`PeerRoute`, `classify_peer_route`, `daemon_rpc_identity`, `session_room_name`, the two
  `PEER_FORWARD_*` deadlines) and the saturating `now_unix_ms`. No new part was needed, so no
  `crates.json` row was added.
- The new `PeerCalls` port (`peer_calls_port`, re-exported from `peer_calls`) is the object-safe
  form of the room's forwards — `is_connected`, `forward_timeout`, the two boxed generic forwards
  and the two host-document forwards — implemented for `CommonRoom` in the api itself, so a caller
  that may name only the api (`tddy-session-files`, which receives its room from
  `tddy-host-service`'s `PeerRouting`) holds the port instead of a room type that only the kernel
  could name. The room's injection is unchanged: `tddy-daemon` still builds it through livekit's
  `peer_routing_over`.
- `DaemonIdentity` and its `for_config` landed in the api too, with the `local_*` derivations:
  callers that derive from a held config keep deriving. Passing the value in everywhere is tranche
  4's, with the other identity rows (`P131`, `P321`).
- The three callers depend on the `:api` (and the `tddy-daemon-kernel-config` / `-privilege`
  libraries) instead of the kernel, in BUILD and Cargo alike; the api's deps grew only by contracts,
  libraries, an interface and third-party crates, as an interface's may.
- `tddy-session-files`' sessions base is the configured data root: both call sites passed the root
  as the config dir, for which `user_paths::sessions_base_for_user` is the identity, so the per-user
  lookup went; the token-to-OS-user check before it stays. No behaviour change.
- The LiveKit plugin's `*_via_livekit` re-exports of the typed peer calls are deleted: every
  importer outside the crate has moved.
- The api's own unit tests (the saturating clock read, the common room's deadline and relay, the
  routing vocabulary) run through an explicit `api-unit` target on the part, standing in for the
  unit target `tddy_rust_api` does not yet generate — with a TODO naming the root-fix PR that
  retires it.
- Tests: `//tools/flat-dependencies:guard_test` red on the contract commit and green at the end,
  `//tools/flat-dependencies:lines_test` green throughout, and every `test` line of
  `bazel/acceptance/flat-ports-kernel-peers.txt` green at the final head.
