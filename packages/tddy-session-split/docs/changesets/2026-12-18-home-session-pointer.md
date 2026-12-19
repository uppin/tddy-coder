# 2026-12-18 — Split session pointers move to tddy home with per-session PATH wrapper

**Type:** Architecture Change

`#session-isolation` 4/5 ([#1246](https://github.com/uppin/tddy-coder/pull/1246)).

- `svc_spawn_split_agent/launch.rs`: split launches write `<context_dir>/session.json` plus `<session_dir>/bin/tddy-tools` with `<session_dir>/bin` on the split agent's `PATH`, removed with the context; no `.tddy/session.json` in the context dir.
- Docs: [module-layout.md](../module-layout.md). Tests: `tests/split_room_hosting_port.rs`.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-18-home-session-pointer.md).
