# 2026-12-22 — Bazel: `tddy-daemon-rpc` tests outside the hermetic Bazel run

**Category:** Future enhancement
**Source:** `#bazel-rust-3` 7/12 (`feature/bazel-rust-3/daemon-rpc`, PR #1345) — build tddy-daemon-rpc with Bazel

## Why it was deferred

Every file was run under Bazel once (Lesson 34); the host-tool suites were run once more with the OpenSSH tools taken off
the test's `PATH` (`--test_env=PATH=<a copy of /usr/bin without ssh, ssh-keygen, ssh-agent, ssh-add, scp, sftp>`), where
they failed with `ssh-keygen runs: … NotFound`, so each row below names the cause it actually needs. cargo still runs every
test (`./test -p tddy-daemon-rpc`, CI).

### Seatbelt (`nonhermetic_tests`, tag `seatbelt`)

Built by `scripts/bazel-acceptance.sh`, run by it on macOS (`bazel test --config=seatbelt <label>`). CI is
`ubuntu-24.04`, where they hold no test or only ignored ones, so none has been run since it became a Bazel target.

| Test | State |
|---|---|
| `packages/tddy-daemon-rpc/tests/in_jail_conversation_acceptance.rs` | `#![cfg(target_os = "macos")]`; not run under Bazel |
| `packages/tddy-daemon-rpc/tests/sandboxed_codebase_seatbelt_acceptance.rs` | every test is `#[ignore]`d off macOS; not run under Bazel |
| `packages/tddy-daemon-rpc/tests/workspace_tool_sandbox_seatbelt_acceptance.rs` | `#![cfg(target_os = "macos")]`; not run under Bazel |

### Non-hermetic (`nonhermetic_tests`, tag `host-tools`)

Built by `scripts/bazel-acceptance.sh`, run with `bazel test --config=host-tools <label>` (the host's `PATH` forwarded).

| Test | Host tool |
|---|---|
| `packages/tddy-daemon-rpc/tests/async_start_acceptance.rs` | `ssh-keygen`, `ssh` (a remote target's clone path) |
| `packages/tddy-daemon-rpc/tests/settling_git_key_gate_acceptance.rs` | `ssh-keygen`, `ssh-agent`, `ssh-add` |
| `packages/tddy-daemon-rpc/tests/orchestrator_reach_acceptance.rs` | `rg` (its `Grep` call) |

## What would close it

- **Seatbelt suites** — on a Mac, `bazel test --config=seatbelt` each `nonhermetic-test-<stem>` above and fix what it
  reports.
- **OpenSSH suites** — hermetic `ssh-keygen` / `ssh-agent` fixtures delivered by Bazel, then move them back to `test-*`.
