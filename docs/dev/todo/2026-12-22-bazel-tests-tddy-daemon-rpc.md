# 2026-12-22 — Bazel: `tddy-daemon-rpc`'s seatbelt suites have not run on macOS, and its OpenSSH suites want hermetic tools

**Category:** Future enhancement
**Source:** `#bazel-rust-3` 7/12 (`feature/bazel-rust-3/daemon-rpc`, PR #1345) — build tddy-daemon-rpc with Bazel

## Where it stands

Every test file of `tddy-daemon-rpc` is a Bazel target, none is left out. Each was run under Bazel once (lesson 34),
and the host-tool suites once more with the OpenSSH tools taken off the test's `PATH`
(`--test_env=PATH=<a copy of /usr/bin without ssh, ssh-keygen, ssh-agent, ssh-add, scp, sftp>`), where they failed
with `ssh-keygen runs: … NotFound`, so each row below names the cause it actually needs.

### Seatbelt (`nonhermetic_tests`, tag `seatbelt`)

Built by `scripts/bazel-acceptance.sh`, run by it on macOS (`bazel test --config=seatbelt <label>`). CI is
`ubuntu-24.04`, where they hold no test or only ignored ones, so none has been run since it became a Bazel target.

| Test | State |
|---|---|
| `tests/in_jail_conversation_acceptance.rs` | `#![cfg(target_os = "macos")]`; not run under Bazel |
| `tests/sandboxed_codebase_seatbelt_acceptance.rs` | every test is `#[ignore]`d off macOS; not run under Bazel |
| `tests/workspace_tool_sandbox_seatbelt_acceptance.rs` | `#![cfg(target_os = "macos")]`; not run under Bazel |

### Non-hermetic (`nonhermetic_tests`, tag `host-tools`)

Built by `scripts/bazel-acceptance.sh`, run with `bazel test --config=host-tools <label>` (the host's `PATH` forwarded).

| Test | Host tool |
|---|---|
| `tests/async_start_acceptance.rs` | `ssh-keygen`, `ssh` (a remote target's clone path) |
| `tests/settling_git_key_gate_acceptance.rs` | `ssh-keygen`, `ssh-agent`, `ssh-add` |
| `tests/orchestrator_reach_acceptance.rs` | `rg` (its `Grep` call) |

## What would close it

- **Seatbelt suites** — on a Mac, `bazel test --config=seatbelt` each `nonhermetic-test-<stem>` above and fix what it
  reports.
- **OpenSSH suites** — hermetic `ssh-keygen` / `ssh-agent` fixtures delivered by Bazel, then move them back to `test-*`.
