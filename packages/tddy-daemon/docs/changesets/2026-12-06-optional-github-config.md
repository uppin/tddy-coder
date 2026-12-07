# 2026-12-06 — The daemon mounts its session services without `github:`

**Type:** Feature

Wiring only. `Keys::resolve` loads the signing key unconditionally and `Identity` carries the session
identity (key, tokens, resolver, advertised key) as non-Optional, so `mount_session_services` lost
its early return: peer discovery, the session host, every session entry, the local socket and the
local-token mint mount on every daemon. GitHub-only surfaces stay gated individually, with one
startup `info` line naming the absent `github:` block and the key id. The integration board gains a
`github` / GitHub sign-in reporter derived from the block. `RuntimeOptions` gained the
`common_room_connectors` factory (LiveKit by default), which `serve_common_room` asks instead of
building `DaemonCommonRoomConnector` by name.
