# 2026-12-22 — Bazel: `tddy-daemon-rpc` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-3` 7/10 (`feature/bazel-rust-3/daemon-rpc`, PR #1345) — build tddy-daemon-rpc with Bazel

## Why it was deferred

Initial Pass 2 grep screen of `tddy-daemon-rpc`'s tests (Lesson 34: `/green` runs every non-Docker entry once and keeps only proven failures). LiveKit Docker container suites stay excluded per operator decision (2026-12-23); cargo still runs every test (`./test -p tddy-daemon-rpc`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-daemon-rpc/tests/async_start_acceptance.rs` | spawns host `ssh-keygen` (not on Bazel's clean `PATH`; Lesson 54); `/green` screens it once (Lesson 34) |
| `packages/tddy-daemon-rpc/tests/in_jail_conversation_acceptance.rs` | applies a nested macOS seatbelt / sandbox profile refused inside Bazel's sandbox (Lesson 51); `/green` screens it once (Lesson 34) and keeps it excluded if it fails |
| `packages/tddy-daemon-rpc/tests/sandboxed_codebase_seatbelt_acceptance.rs` | applies a nested macOS seatbelt / sandbox profile refused inside Bazel's sandbox (Lesson 51); `/green` screens it once (Lesson 34) and keeps it excluded if it fails |
| `packages/tddy-daemon-rpc/tests/settling_git_key_gate_acceptance.rs` | spawns host `ssh-agent` (not on Bazel's clean `PATH`; Lesson 54); `/green` screens it once (Lesson 34); spawns host `ssh-keygen` (not on Bazel's clean `PATH`; Lesson 54); `/green` screens it once (Lesson 34) |
| `packages/tddy-daemon-rpc/tests/workspace_tool_sandbox_acceptance.rs` | applies a nested macOS seatbelt / sandbox profile refused inside Bazel's sandbox (Lesson 51); `/green` screens it once (Lesson 34) and keeps it excluded if it fails |
| `packages/tddy-daemon-rpc/tests/workspace_tool_sandbox_seatbelt_acceptance.rs` | applies a nested macOS seatbelt / sandbox profile refused inside Bazel's sandbox (Lesson 51); `/green` screens it once (Lesson 34) and keeps it excluded if it fails |

`bazel/acceptance/daemon-rpc.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh` checks that this file names it.

## What would close it

- **LiveKit Docker container tests** — add per-test `test_tags` (`["requires-network", "no-sandbox"]`) with Docker / `LIVEKIT_TESTKIT_WS_URL`, or replace container startup with an in-process LiveKit signalling double.
- **Nested seatbelt / host tools (`tmux`, `ssh-keygen`, `ssh-agent`)** — per-test `no-sandbox` tag or hermetic tool fixtures; `/green` verifies each non-Docker file first (Lesson 34) and deletes any row that passes as-is.
