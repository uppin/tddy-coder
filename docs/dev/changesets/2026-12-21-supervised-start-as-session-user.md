# 2026-12-21 — A supervised start runs as the session's user, end to end

**Type:** Fix
**Packages:** `tddy-agent-launch`, `tddy-spawn` (tests), `tddy-fs` (`testing`)

Follow-up to #1287. A Cursor start on a supervised host failed with *"cursor could not mint its
conversation … Permission denied"*: the daemon spawned `agent create-chat` itself, as its own
account, which cannot reach the user's `0700` home. The mint, the hooks prep's git, the host slot
files and a cancelled start's branch delete now run as the session's user through the supervisor
(`OsUserShell`). A real supervisor relaying as another user is proven in `tddy-spawn`, and a guard
test keeps new daemon-side spawns out of `tddy-agent-launch`. The paths still run as the daemon —
tabs, the agent clone, the close path — are recorded in `docs/dev/todo/`, two with operator
questions.

Details: [`packages/tddy-agent-launch/docs/changesets/2026-12-21-supervised-start-as-session-user.md`](../../../packages/tddy-agent-launch/docs/changesets/2026-12-21-supervised-start-as-session-user.md),
[`module-layout.md` § A supervised start runs as the session's user](../../../packages/tddy-agent-launch/docs/module-layout.md#a-supervised-start-runs-as-the-sessions-user),
[`spawning-as-another-user.md`](../../../packages/tddy-spawn/docs/spawning-as-another-user.md#osusershell-over-the-supervisor).
