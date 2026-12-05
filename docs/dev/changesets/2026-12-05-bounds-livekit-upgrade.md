# 2026-12-05 — The daemon runs livekit 0.12.2

**Type:** Architecture Change · PR [#1151](https://github.com/uppin/tddy-coder/pull/1151) (`#bounds` 2/14, supersedes #1133)

The workspace moves from `livekit 0.7.47` / `livekit-api 0.5.2` to `livekit 0.12.2` (webrtc-sys
0.3.55, libwebrtc tag `webrtc-a545de4`). 0.12.2 carries upstream livekit/rust-sdks #1745, which
closes the signalling and session of a failed or cancelled join, including the failed
`wait_pc_connection` path; 0.11/0.12 also fix participant and track leaks on room close. The
#899 `pin_webrtc_runtime()` stays. `livekit-api` stays on its matching `0.5` server-API line
(0.5.2, with its `livekit-protocol` 0.7 line held at 0.7.8 in the lock); the SDK's own protocol
0.10.0 arrives transitively. No tddy source needed a compile fix — the surface this repo uses
is source-compatible across 0.8–0.12 — so the delta is manifests, `Cargo.lock`, the regression
guard below, and these docs.

`failed_joins_leave_no_session_tasks_behind` in
`packages/tddy-livekit-compat-tests/tests/webrtc_runtime_bounded.rs` asserts tokio
`num_alive_tasks()` returns to baseline after eleven ICE-failed joins. Measured on 0.7.47 it
already passed (the session tasks wake when the dropped session's watch sender drops), so it
is a regression guard, not a red test; it passes on 0.12.2 too. The upstream-leak backlog entry
(`docs/dev/todo/2026-11-13-livekit-failed-join-leaks-its-session.md`) is narrowed to what
#1745 does not cover: the `pending_requests` oneshot per timed-out signal request and the
unbounded signal queue while reconnecting.

Validation (macOS, local testkit server, `LK_CUSTOM_WEBRTC` pointed at a `webrtc-a545de4`
extract — build outputs verified to link that tag): `./test -p tddy-livekit
-p tddy-daemon-livekit` 276 passed / 0 failed; `./test -p tddy-livekit-compat-tests` 76 passed
/ 0 failed; `cargo check --all-targets` clean on every bumped crate; clippy `-- -D warnings`
clean on the bumped crates (clippy over the full dependency graph stops in
`tddy-session-activity` on macOS over its Linux-only `tddy_fs::Fs` import — untouched here,
used on Linux, and the reason clippy was also run `--no-deps`). A local
`tddy-daemon`/`tddy-coder-cli` run reached 362 passed with 7 failures in cross-host acceptance
tests (six `Unauthenticated: invalid or expired session` in
`remote_managed_worktree_cross_host_acceptance`, one LiveKit-twirp `not_found` on participant
removal in `session_agent_remote_acceptance`) and one test stopped mid-run
(`a_commit_on_the_codebase_daemon_is_broadcast_in_the_facilitating_daemons_room`); none is in
this PR's diff and CI is the authority for those packages. Local builds after this merges need
`LK_CUSTOM_WEBRTC` in `~/.cargo/config` repointed to a `webrtc-a545de4` extract (also noted on
the PR); CI downloads libwebrtc itself.

Per-package accounts: [tddy-livekit](../../../packages/tddy-livekit/docs/changesets/2026-12-05-bounds-livekit-upgrade.md),
[tddy-livekit-compat-tests](../../../packages/tddy-livekit-compat-tests/docs/changesets/2026-12-05-bounds-livekit-upgrade.md).
Daemon changelog: [2026-12-05-bounds-livekit-upgrade.md](../../ft/daemon/changelog/2026-12-05-bounds-livekit-upgrade.md).
