# 2026-12-13 — Give target agents tddy-tools send and monitor

**Type:** Feature

The daemon installs a per-session `tddy-tools` bash shim into the target
worktree's `.tddy/bin/` — baked with that session's hook token, hook log
and message file — and puts its directory on the launched agent's `PATH`.
`send` writes the remote message event with a generated `message_id`;
`monitor` polls the worktree message file the daemon appends orchestrator
messages to. Target guidance names `tddy-tools send`.

Delivery: a `TargetInboxSubscriber` on the daemon's notification bus
(registered where `DaemonSessionHost` builds that bus) appends a posted
message for a followed target session to the child's worktree messages
file through the shell its hook log is followed through; a followed shim
`send` is posted under the `message_id` the shim printed, minted as before
for a pre-shim hook line. Both launch paths (one-call manifest env and
legacy remote-command env) install the shim when a hook token exists —
that is one install per path taken, not a duplication: the two paths are
alternatives and an agent on either needs the shim.

This closes nothing in `docs/dev/todo/` and claims no `code-issues`
record. It touches one open record's function and re-measures it:
`complexity-mount-host-build-session-host.md` gains a 2026-12-14 row
(`build_session_host` 75 → 76 on the stack base — the one wiring line
sits inside it; stays open).

Stack: `#host-launch` 4/5 (PR #1238, branch
`feature/host-launch/tools-shim`, base `feature/host-launch/one-call-start`
#1237). Permanent state: `tddy_host_roster::shim` (+ `shim_script.sh`)
rustdoc, `tddy_agent_launch::{shim_install, target_messages}` rustdoc,
product note:
[2026-12-13-host-launch-tools-shim](../../ft/daemon/changelog/2026-12-13-host-launch-tools-shim.md),
feature doc `project-concept.md` § Reporting to the orchestrator (target
row, report and inbox bullets).

Validation (scoped, on the final tree): `cargo fmt --check` clean after a
`cargo fmt` pass over this PR's own files; `cargo clippy -p
tddy-agent-launch -p tddy-host-roster -p tddy-agent-backend -p tddy-daemon
-p tddy-session-lifecycle -- -D warnings` clean; `./test -p
tddy-agent-launch -p tddy-host-roster -p tddy-agent-backend` green —
1053 passed, 0 failed across 79 suites (incl. the new shim, guidance,
delivery and shell acceptance tests); `./test -p tddy-session-lifecycle
-p tddy-daemon`: tddy-daemon green, lifecycle green except 10 suites that
fail on this machine, not on this diff — cgroup v2 sandbox unavailable
(sandboxed_*, jail_linux, cursor sandbox test), the unbuilt
`tddy-remote-git-repo` helper (session_sync_livekit), SSH/remote fixtures
(start_cancel, target_git_key_session), one tmux timing wait
(claude_cli_tmux_reattach) — plus one managed-workflow failure that
passes alone on rerun (flake). Full-repo green is CI's job.

File-length gate (re-measured 2026-12-14 against the stack base
`357fe826d`, production lines to the first `#[cfg(test)]`): two touched
non-test source files are at or over 500 — both already over on the base
and both grown here, so both stay unsplit per the operator ruling (no
splits in this streak) and the stack rule (n5 works the same manifest
seam). `opencode_cli_spawn/harness_launch.rs` 594 → 638 (the shim
install on both launch paths: manifest env for one-call, remote-command
env for legacy) — new record
`oversized-file-opencode-cli-spawn-harness-launch.md`, split deferred to
a follow-up after the stack lands. `daemon/src/runtime/mount_host.rs`
533 → 534 (the one `.with_remote_hook_followers(...)` wiring line) —
open record `oversized-file-mount-host.md` gains a row, stays open.
Staleness left behind on purpose (same follow-up as n3's entry names,
after the stack lands): `packages/tddy-agent-launch/docs/module-layout.md`
still describes the hook-log `HookLog` command as the target channel and
has no rows for `shim_install`, `target_messages` or the shim renderer.

Landing note: this branch forked at `357fe826d` and predates the base
tip `c4b183222` ("offer legacy_connect on StartSession"), which landed
after the fork — the leak check is clean (only this PR's 3 commits above
the merge-base) but the landing rebase must carry that commit.
