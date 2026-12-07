# 2026-12-06 — Optional `github:` config for headless daemons

**Type:** Feature

The daemon's session identity — its Ed25519 signing key, the verifier over its own and its peers'
keys, the session-user resolver, the local-token and room-token mints — no longer depends on a
`github:` block. Only GitHub sign-in (`auth.AuthService`), the credential vaults and first-login
enrolment do. A headless daemon therefore advertises itself on the common room, mounts every session
service and starts sessions forwarded to it. The forwarded caller's token is verified against the
signer's advertised key, and its login is mapped to an OS user through the receiver's `users.yaml`,
with no default arm. The two gates that checked only token validity (`DaemonConfigService`,
`TokenService`) now also require a mapped login, on every daemon.

Accepted trade-off (operator): every daemon in the room is a signer the fleet trusts (T1), and more
advertised keys raise the weight of the learned-peer-key-revocation TODO (`2026-09-23`), which stays
open. The "no peer discovery" warning now names its real cause — a common room gained at runtime —
and the runtime gained a `CommonRoomConnectorFactory` seam (`RuntimeOptions::with_common_room_connector`,
LiveKit by default), proven over an in-memory `RoomHub` in `tddy-room-testkit`.

Resolved the rpi-5 not-selectable investigation (PR #1171): a complete `livekit:` block with no
`github:` block now joins fully instead of half-joining with a misleading warning; fail-fast was
rejected — such a daemon is a valid peer. Guarded oversized files did not grow: `mount.rs` 515 → 510,
`auth.rs` 567 → 566, `common_room_supervisor.rs` 621 → 621 production lines.

Acceptance: `packages/tddy-daemon/tests/optional_github_acceptance.rs` — ten tests over the real
`runtime::build`, in process and over the in-memory hub.
