# 2026-12-30 — Telegram starts a session's process through a port

**Type:** Refactor

`TelegramWorkflowSpawn` holds an `Arc<dyn SessionSpawner>` in place of the spawn worker client and
the backend choice, and the crate names `tddy-spawn`'s api alone. Its inputs are resolved on the
blocking pool under their own deadline before the spawn.

[Cross-package entry](../../../../docs/dev/changesets/2026-12-30-flat-t4-session-spawn-port.md).
