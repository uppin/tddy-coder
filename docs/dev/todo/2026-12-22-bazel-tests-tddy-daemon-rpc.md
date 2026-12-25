# 2026-12-22 — Bazel: `tddy-daemon-rpc` tests left out of the hermetic Bazel run

**Category:** Future enhancement
**Source:** `#bazel-rust-3` 7/12 (`feature/bazel-rust-3/daemon-rpc`, PR #1345) — build tddy-daemon-rpc with Bazel

## Why it was deferred

Every file was run under Bazel once (Lesson 34); the host-tool suites were run once more with the OpenSSH tools taken off
the test's `PATH` (`--test_env=PATH=<a copy of /usr/bin without ssh, ssh-keygen, ssh-agent, ssh-add, scp, sftp>`), where
they failed with `ssh-keygen runs: … NotFound`, so each row below names the cause it actually needs. cargo still runs every
test (`./test -p tddy-daemon-rpc`, CI).

### Excluded (`excluded_tests`)

| Test | Why it is left out |
|---|---|
| `packages/tddy-daemon-rpc/tests/in_jail_conversation_acceptance.rs` | `#![cfg(target_os = "macos")]`: applies a real macOS Seatbelt profile, which is refused nested inside Bazel's own `sandbox-exec` (Lesson 51); empty on Linux |
| `packages/tddy-daemon-rpc/tests/sandboxed_codebase_seatbelt_acceptance.rs` | every test is `#[ignore]`d off macOS and applies a real Seatbelt profile on it, refused nested inside Bazel's sandbox (Lesson 51) |
| `packages/tddy-daemon-rpc/tests/workspace_tool_sandbox_seatbelt_acceptance.rs` | `#![cfg(target_os = "macos")]`: as above (Lesson 51) |

The crate's one `nonhermetic_tag` is `host-tools` (below), so these three cannot also be `seatbelt` non-hermetic targets
without a second tag per crate in `tddy_rust_crate`.

### Non-hermetic (`nonhermetic_tests`, tag `host-tools`)

Built by `scripts/bazel-acceptance.sh`, run with `bazel test --config=host-tools <label>` (the host's `PATH` forwarded).

| Test | Host tool |
|---|---|
| `packages/tddy-daemon-rpc/tests/async_start_acceptance.rs` | `ssh-keygen`, `ssh` (a remote target's clone path) |
| `packages/tddy-daemon-rpc/tests/settling_git_key_gate_acceptance.rs` | `ssh-keygen`, `ssh-agent`, `ssh-add` |

## What would close it

- **Seatbelt suites** — let `tddy_rust_crate` take a tag per non-hermetic test (or a second list), so they run as
  `nonhermetic-test-*` under `--config=seatbelt` on macOS like `tddy-daemon-sandbox`'s.
- **OpenSSH suites** — hermetic `ssh-keygen` / `ssh-agent` fixtures delivered by Bazel, then move them back to `test-*`.
