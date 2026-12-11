# 2026-12-11 — A session stop ends an agent that ignores SIGTERM

**Type:** Fix
**PR:** [#1189](https://github.com/uppin/tddy-coder/pull/1189) (`#hard-stop` 1/5)

Every per-session stop runs as a kept `terminate_session` task: SIGTERM, the configured
grace (`session_stop.grace_secs`, default 30), then SIGKILL of the pid and its own process
group. Cancelling the task kills at once. The web Terminate button shows Terminating…
until the stop answers. See the [cross-package entry](../../../docs/dev/changesets/2026-12-11-hard-stop-terminate-task.md).
