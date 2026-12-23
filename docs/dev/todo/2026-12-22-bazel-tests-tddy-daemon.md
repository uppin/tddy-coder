# 2026-12-22 — Bazel: `tddy-daemon` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-3` 9/10 (`feature/bazel-rust-3/daemon`, PR #1347) — build tddy-daemon with Bazel

## Why it was deferred

Initial Pass 2 grep screen of `tddy-daemon`'s tests (Lesson 34: `/green` runs every non-Docker entry once and keeps only proven failures). LiveKit Docker container suites stay excluded per operator decision (2026-12-23); cargo still runs every test (`./test -p tddy-daemon`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-daemon/tests/common_room_key_trust_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-daemon/tests/first_login_enrolment_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-daemon/tests/remote_managed_worktree_cross_host_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23); applies a nested macOS seatbelt / sandbox profile refused inside Bazel's sandbox (Lesson 51); `/green` screens it once (Lesson 34) and keeps it excluded if it fails |
| `packages/tddy-daemon/tests/runtime_signing_identity_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-daemon/tests/session_agent_remote_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-daemon/tests/session_room_cross_host_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-daemon/tests/split_session_resume_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |

`bazel/acceptance/daemon.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh` checks that this file names it.

## What would close it

- **LiveKit Docker container tests** — add per-test `test_tags` (`["requires-network", "no-sandbox"]`) with Docker / `LIVEKIT_TESTKIT_WS_URL`, or replace container startup with an in-process LiveKit signalling double.
- **Nested seatbelt / host tools (`tmux`, `ssh-keygen`, `ssh-agent`)** — per-test `no-sandbox` tag or hermetic tool fixtures; `/green` verifies each non-Docker file first (Lesson 34) and deletes any row that passes as-is.
