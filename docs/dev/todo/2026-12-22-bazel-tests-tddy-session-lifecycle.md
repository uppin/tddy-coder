# 2026-12-22 — Bazel: `tddy-session-lifecycle` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-3` 5/10 (`feature/bazel-rust-3/session-lifecycle`, PR #1343) — build tddy-session-lifecycle with Bazel

## Why it was deferred

Initial Pass 2 grep screen of `tddy-session-lifecycle`'s tests (Lesson 34: `/green` runs every non-Docker entry once and keeps only proven failures). LiveKit Docker container suites stay excluded per operator decision (2026-12-23); cargo still runs every test (`./test -p tddy-session-lifecycle`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-session-lifecycle/tests/claude_cli_tmux_session_acceptance.rs` | uses tmux support helpers that spawn host `tmux` (not on Bazel's clean `PATH`; Lesson 54); `/green` screens it once (Lesson 34) and keeps only files that actually spawn `tmux` |
| `packages/tddy-session-lifecycle/tests/close_session.rs` | uses tmux support helpers that spawn host `tmux` (not on Bazel's clean `PATH`; Lesson 54); `/green` screens it once (Lesson 34) and keeps only files that actually spawn `tmux` |
| `packages/tddy-session-lifecycle/tests/delete_session.rs` | uses tmux support helpers that spawn host `tmux` (not on Bazel's clean `PATH`; Lesson 54); `/green` screens it once (Lesson 34) and keeps only files that actually spawn `tmux` |
| `packages/tddy-session-lifecycle/tests/primary_checkout_claim_acceptance.rs` | uses tmux support helpers that spawn host `tmux` (not on Bazel's clean `PATH`; Lesson 54); `/green` screens it once (Lesson 34) and keeps only files that actually spawn `tmux` |
| `packages/tddy-session-lifecycle/tests/resume_tab_roster_acceptance.rs` | uses tmux support helpers that spawn host `tmux` (not on Bazel's clean `PATH`; Lesson 54); `/green` screens it once (Lesson 34) and keeps only files that actually spawn `tmux` |
| `packages/tddy-session-lifecycle/tests/sandbox_behavior_acceptance.rs` | applies a nested macOS seatbelt / sandbox profile refused inside Bazel's sandbox (Lesson 51); `/green` screens it once (Lesson 34) and keeps it excluded if it fails |
| `packages/tddy-session-lifecycle/tests/sandboxed_session_lifecycle_acceptance.rs` | applies a nested macOS seatbelt / sandbox profile refused inside Bazel's sandbox (Lesson 51); `/green` screens it once (Lesson 34) and keeps it excluded if it fails |
| `packages/tddy-session-lifecycle/tests/session_room_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-session-lifecycle/whole/tools-cli-tests/tests/session_sync_livekit_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-session-lifecycle/tests/shutdown_terminations.rs` | uses tmux support helpers that spawn host `tmux` (not on Bazel's clean `PATH`; Lesson 54); `/green` screens it once (Lesson 34) and keeps only files that actually spawn `tmux` |
| `packages/tddy-session-lifecycle/tests/target_agent_tab_acceptance.rs` | uses tmux support helpers that spawn host `tmux` (not on Bazel's clean `PATH`; Lesson 54); `/green` screens it once (Lesson 34) and keeps only files that actually spawn `tmux` |
| `packages/tddy-session-lifecycle/tests/target_git_key_session_acceptance.rs` | spawns host `ssh-keygen` (not on Bazel's clean `PATH`; Lesson 54); `/green` screens it once (Lesson 34) |
| `packages/tddy-session-lifecycle/tests/target_shell_tab_acceptance.rs` | uses tmux support helpers that spawn host `tmux` (not on Bazel's clean `PATH`; Lesson 54); `/green` screens it once (Lesson 34) and keeps only files that actually spawn `tmux` |

`bazel/acceptance/session-lifecycle.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh` checks that this file names it.

## What would close it

- **LiveKit Docker container tests** — add per-test `test_tags` (`["requires-network", "no-sandbox"]`) with Docker / `LIVEKIT_TESTKIT_WS_URL`, or replace container startup with an in-process LiveKit signalling double.
- **Nested seatbelt / host tools (`tmux`, `ssh-keygen`, `ssh-agent`)** — per-test `no-sandbox` tag or hermetic tool fixtures; `/green` verifies each non-Docker file first (Lesson 34) and deletes any row that passes as-is.
