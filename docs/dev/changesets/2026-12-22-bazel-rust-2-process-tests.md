# 2026-12-22 — Bazel: process-tests

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 5/19 (`process-tests`, #1308, standalone on `master`)

- **No macro change.** A `test_tags` option and `no-sandbox` tags were tried and removed: see the next entry.
- **15 tests leave `excluded_tests`:** `tddy-task` cancellation; `tddy-metrics` process_tree; `tddy-metrics-store` session_process_metrics;
  `tddy-process-capture` capture_budget, linux_capture, macos_capture, tree_capture; `tddy-remote-shell` coder_shell_acceptance, shell_contract,
  ssh_shell_acceptance; `tddy-agent-backend` spec_headless_turn_deadline, conversation_id_adapter_unit; `tddy-sandbox-cgroups` cgroups_spawn,
  jail_smoke, stdio_piping_acceptance. Fourteen pass as they were.
- **The flake:** `conversation_id_adapter_unit` failed 15 of 60 parallel sandboxed runs (`TimedOut` after 5 s) and none outside the sandbox; the cause is
  macOS's slow first exec of a freshly written script. Its `a_stub_agent` helper (Rust, test only) now execs the stub once, untimed; 2 x 60 parallel
  sandboxed runs: 0 failures. No sandbox exception.
- **`tddy-sandbox-cgroups`:** three `#![cfg(target_os = "linux")]` files; on macOS they compile to zero tests, so re-enabling them proves only that they compile.
  Whether a Linux host needs `no-sandbox` is open and recorded in lesson 44.
- **List:** `bazel/acceptance/process-tests.txt` (15 targets); fifteen `excluded` lines left `agent-backend.txt`, `process-libs.txt`, `runtime-libs.txt`;
  `--all` passes (13 lists). Five TODOs deleted (task, metrics, metrics-store, process-capture, sandbox-cgroups); `remote-shell` keeps only
  `one_ssh_spawn_site` (sibling-sources), `agent-backend` loses two rows.
- **Stressed:** all 15 targets 5x uncached; the flaky one 2 x 60x.
- **Rust:** the test helper only (cargo: `a_stub_agent`). Skill lesson 44.
