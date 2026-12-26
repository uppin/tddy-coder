# 2026-12-22 — Bazel: `tddy-daemon` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-3` 9/12 (`feature/bazel-rust-3/daemon`, PR #1347) — build tddy-daemon with Bazel

## Why it was deferred

The seven suites below start a LiveKit server Docker container through `testcontainers` (`LiveKitTestkit::start()` — a grep of `tests/` names exactly these seven), a host service outside Bazel's sandbox; they stay excluded per operator decision (2026-12-23). Every other suite of `tddy-daemon` (the unit target and 41 integration suites, 301 tests) runs hermetically under Bazel, and none needs a host tool: all of them pass with `git`, `tmux`, `ssh*`, `rg`, `gh`, `docker`, the agent CLIs, `node`, `bun` and `python3` taken off `PATH`. cargo still runs every test (`./test -p tddy-daemon`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-daemon/tests/common_room_key_trust_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-daemon/tests/first_login_enrolment_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-daemon/tests/remote_managed_worktree_cross_host_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23); its jailed half also applies a nested macOS Seatbelt profile, which Bazel's sandbox refuses (lesson 51) |
| `packages/tddy-daemon/tests/runtime_signing_identity_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-daemon/tests/session_agent_remote_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-daemon/tests/session_room_cross_host_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-daemon/tests/split_session_resume_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |

`bazel/acceptance/daemon.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh` checks that this file names it.

## What would close it

- **LiveKit Docker container tests** — add per-test `test_tags` (`["requires-network", "no-sandbox"]`) with Docker / `LIVEKIT_TESTKIT_WS_URL`, or replace container startup with an in-process LiveKit signalling double.
