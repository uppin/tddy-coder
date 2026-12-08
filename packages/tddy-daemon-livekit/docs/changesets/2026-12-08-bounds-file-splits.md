# 2026-12-08 — the LiveKit daemon's three oversized files are split into topic modules

**Type:** Refactor

The `#bounds` sweep's second PR split the three files the `oversized-file` records named, every
move an engine move (`tddy-tools restructure`, one seam per plan, `check --deep` before each apply,
`verify` after each), and no behaviour change: 58 + 225 tests green before and after, failing set
equal by name (empty on both sides).

| File | Was | Now |
|---|---|---|
| `session_room.rs` | 2,690 production lines | **≈ 154** (a 249-line facade parent: `mod` lines, re-exports, the token TTL constant, `same_worktree*`) |
| `livekit_peer_discovery.rs` | 1,500 production lines | **75** |
| `common_room_supervisor.rs` | 621 production lines | **≈ 387** (rejoin 160 and running 94 moved out) |

The new modules, all ≤ 473 production lines: `session_room/{wip_ref 236, delta_store 243,
patch_parse 276, git_diff 178, remote_checkout 114, tick 147, poll 412, poll/uncommitted 211,
registry 460, registry/opening 408}`; `livekit_peer_discovery/{advertisement 258,
peer_registry 473, metadata_publish 276, discovery_loop 402}`;
`common_room_supervisor/{rejoin 160, running 94}`.

The parents keep named re-exports for everything another package or the packages' own `tests/`
reach, so cross-crate paths are unchanged; the engine re-pointed the in-crate callers
(`session_delta_stores.rs`, `split_rooms.rs`, `session_reach.rs`, `agent_room_ports.rs`,
`session_rooms_port.rs`, `lib.rs`). Every statement accounted for by `restructure verify`
(nothing lost); the comment multiset differs only by the marked hand-fix comments and one
intra-doc link the engine respelled after the moved item.

This closes the three `oversized-file` records: **`session_room.rs` 2,690 → ≈ 154**, **`livekit_peer_discovery.rs` 1,500 → 75**, **`common_room_supervisor.rs` 621 → ≈ 387** production lines — all under the 500 budget, measured with the file-length gate's counter.
