# 2026-12-11 — A running session gone quiet mid-turn is captured and the operator told

**Type:** Feature
**PR:** [#1197](https://github.com/uppin/tddy-coder/pull/1197) (`#hard-stop` 4/5)
**Scope:** `tddy-session-activity` (state machine), `tddy-session-lifecycle`
(gathering, capture task, tick), `tddy-daemon-kernel` (config),
`tddy-daemon` (runtime task), `tddy-process-capture` (trigger variant, additive)
**Shipped state:** [a quiet session is captured, not killed](../ft/daemon/background-tasks.md#a-quiet-session-is-captured-not-killed)

On 2026-12-06 the agents' event loops stopped about 14 minutes before anyone
tried to stop them. A capture taken at stop time comes too late to get it. The
freeze watchdog checks every live local session once a minute (`FREEZE_WATCHDOG_TICK`,
60 s) and flags one whose agent is mid-turn (`Running` / `ExecutingTool`) and
**all quiet** for `freeze_watchdog.quiet_minutes` (default 50): no hook status
report, no new PTY output, no CPU time gained by the agent's process tree (past
a 0.05 s epsilon that sits 100× above blocked-agent accounting noise). A flagged
session is captured once per quiet episode through #1192's `capture_process`
with trigger `quiet-too-long`, in a kept `capture_agent` task, and the operator
gets the `AgentCaptured` attention notification naming the capture. Any activity
re-arms it. The watchdog **never kills**: the operator decides, and Terminate
escalates. A tick racing daemon shutdown cannot capture: the runtime aborts the
watchdog before the children are reaped.

No backlog entries resolved: the `## Prerequisites` records stay as written
(acp-replay complexity unrelated; the #1167 R5 answer). Code issues:
`oversized-file-mount-host.md` re-measured 527 → 533 (+6 this PR owns), split
still deferred to after the stack lands
(`docs/dev/todo/2026-12-11-mount-host-split-after-hard-stop.md`).

Validation (2026-12-11, scoped, macOS, on `142c87d70` over `origin/master`
`b2dbe4868`): `cargo fmt --check` clean; `tddy-session-activity` 533/533,
`tddy-daemon-kernel` 297/297, `tddy-session-lifecycle` `freeze_watchdog` 4/4;
full `tddy-session-lifecycle` 1219 passed / 27 failed, every failure adjudicated
environmental in files outside this diff (no ssh-agent key for the buildbox
suites ×8, BSD `cat` in the jail split-agent fixture ×12, unbuilt
`tddy-remote-git-repo` fixture binary ×6, `/tmp` vs `/private/tmp`
canonicalization ×1). Scoped clippy reports only trunk's two pre-existing
toolchain-1.99.0 lints (`tddy-limits` `fetch_update`, `tddy-task`
`double_must_use`); zero hits in this PR's files.
