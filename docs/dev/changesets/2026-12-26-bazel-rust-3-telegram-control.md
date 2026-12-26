# 2026-12-26 — Bazel for the Rust crates, streak 3 (8/12): `tddy-telegram-control`

**Type:** Feature (build infrastructure)
**PR:** [#1346](https://github.com/uppin/tddy-coder/pull/1346) · **Branch:** `feature/bazel-rust-3/telegram-control`
**Snapshot mode:** full

## Summary

Moved `tddy-telegram-control` (the daemon's Telegram control plane: 12 workspace dependencies, 7 dev-dependencies,
26 integration suites) onto Bazel (`_OFF_BAZEL` → `_ON_BAZEL`), aligned with the flat-dependency policy (`#1357`). Two
`:api` contracts are split out (`//packages/tddy-telegram/api`, `//packages/tddy-telegram-control/api`), holding only
pure traits, value types and constants. Every suite runs hermetically: no host tool, no exclusion. The last
`waits_for: "#1346"` rows are cleared, so no allowlist row waits on a PR any more.

## Technical changes

- **`packages/tddy-telegram-control/BUILD.bazel`:** `tddy_rust_crate` with `has_api`, the 12 workspace `deps` and 7
  `dev_deps`. No `test_bins`: git goes through `tddy_workspace_bins::git_stub` (`TDDY_GIT_BIN`), and
  `telegram_start_agent_from_spec` gets a stub `tddy-tools` script.
- **`:api` splits:** `tddy-telegram/api` (`TelegramSender`, `BotIdentity`, `InlineKeyboardRows`,
  `TELEGRAM_INTEGRATION_ID`, `RecordedHtmlMessage`, the HTML size limit) and `tddy-telegram-control/api` (the
  start/chain command and outcome value types, session-list and callback types, the multi-select callback prefixes and
  the question-alert grace period). Each implementation re-exports its interface (`#[cfg(tddy_bazel_api)]`,
  `#![allow(unexpected_cfgs)]` at the crate root). The stateful coordinators, `TelegramGithubMappingStore` (disk I/O)
  and `TeloxideSender` stay in `tddy-telegram`.
- **`telegram_start_agent_from_spec`:** the stub-agent `PATH` held a symlink to the real `tddy-tools` only so the
  spec's `deps: [tddy-tools]` check finds it, and nothing runs it. It now holds a `#!/bin/sh` `exit 0` stub, which
  removes a `deep_module` → `wiring` (`tddy-tools-cli`) `test_bins` edge.
- **Relative `include_str!` (lesson 32):** `session_chaining_phase2_acceptance` and
  `telegram_chain_workflow_dispatch_acceptance` read `../src/...` instead of `concat!(env!("CARGO_MANIFEST_DIR"), ...)`.
- **Root `BUILD.bazel`:** `tddy-telegram-control` moves to `_ON_BAZEL`; `tddy-telegram/api` and
  `tddy-telegram-control/api` join `FLAT_DEPENDENCY_PACKAGES`.
- **Flat dependencies:** `waits_for: "#1346"` cleared on `P352`–`P360` and `P556`; no row cut, no row added. `P360`
  (`tddy-telegram-control` → `tddy-telegram`) stays: what it reaches is stateful and cannot move into an interface.

## Metrics (`tools/flat-dependencies/lines.py`, base `#1345` `0e17fe521` → this PR)

| Target | Production lines before / after | Test lines before / after | Treatment |
|---|---|---|---|
| `tddy-telegram-control` | 5,987 / 5,898 (+ `:api` 113) | 7,560 / 7,547 | none |
| `tddy-telegram` | 1,005 / 989 (+ `:api` 27) | 570 / 570 | none |

## Verification

- Linux host, `linux-sandbox`, branch on `#1345` `0e17fe521`:
  - `bazel/acceptance/telegram-control.txt` build and test lines plus `//tools/flat-dependencies:guard_test` and
    `:lines_test`: **29/29 pass**.
  - `kind(rust_test, //packages/tddy-telegram-control:all)` equals the list's 27 test targets.
  - Host tools off `PATH` (`--test_env=PATH=<a copy of /usr/bin and /bin without git, tmux, ssh, ssh-keygen, rg, gh,
    docker, the agent CLIs, node, bun, python3>`): 27/27 targets, 210 tests pass.
  - `--runs_per_test=20 --nocache_test_results`: 540/540 runs, 4,200 tests, 0 failures.
  - fs_port negative control: a `std::fs::read_to_string` added to `src/lib.rs` fails `test-fs_port`
    (`src/lib.rs:43`); reverted, it passes.
  - `rustfmt --edition 2021 --check` on every changed `.rs` file: clean.
- Cargo and the full workspace are CI's (the PR's checks).
