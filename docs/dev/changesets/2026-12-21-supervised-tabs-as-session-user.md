# 2026-12-21 — A supervised session's tabs run as its user

**Type:** Fix
**Packages:** `tddy-cli-sessions`, `tddy-agent-launch`, `tddy-session-lifecycle`

The tabs half of the supervised-start fix (#1288). On a supervised host a session's shell and agent
tabs ran as the daemon's own account, because no OS user reached `spawn_tool`. A new or restored
agent tab looked for its agent in the daemon's environment and minted its chat as the daemon. Every
tmux tab was refused, since the unprivileged daemon cannot become the user. A tmux-run agent's pane
environment file was chowned to the user by a daemon that may not chown. Each of these now runs as the
session's user through the supervisor. An unsupervised daemon refuses as before.

Details: [`packages/tddy-agent-launch/docs/changesets/2026-12-21-supervised-tabs-as-session-user.md`](../../../packages/tddy-agent-launch/docs/changesets/2026-12-21-supervised-tabs-as-session-user.md),
[`packages/tddy-cli-sessions/docs/changesets/2026-12-21-supervised-tabs-as-session-user.md`](../../../packages/tddy-cli-sessions/docs/changesets/2026-12-21-supervised-tabs-as-session-user.md),
[`module-layout.md` § A supervised start runs as the session's user](../../../packages/tddy-agent-launch/docs/module-layout.md#a-supervised-start-runs-as-the-sessions-user).
