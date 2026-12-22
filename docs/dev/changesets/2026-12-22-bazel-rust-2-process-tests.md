# 2026-12-22 — Bazel: process-tests

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 5/19 (`process-tests`, #1308, standalone on `master`)

- **No macro change.** A `test_tags` option and `no-sandbox` tags were tried and removed: see the next entry.
- **15 tests leave `excluded_tests`:** `tddy-task` cancellation; `tddy-metrics` process_tree; `tddy-metrics-store` session_process_metrics;
  `tddy-process-capture` capture_budget, linux_capture, macos_capture, tree_capture; `tddy-remote-shell` coder_shell_acceptance, shell_contract,
  ssh_shell_acceptance; `tddy-agent-backend` spec_headless_turn_deadline, conversation_id_adapter_unit; `tddy-sandbox-cgroups` cgroups_spawn,
  jail_smoke, stdio_piping_acceptance. Fourteen pass as they were.
- **The flake:** `conversation_id_adapter_unit` failed 15 of 60 parallel sandboxed runs (`TimedOut` after 5 s) and none outside the sandbox; the cause is
  macOS's slow first exec of a freshly written script, made worse by host load. `headless_driver_acceptance` and `headless_renderer_port` failed
  5 of 5 sandboxed on plain `master` under a load average near 80 for the same reason.
- **The fix, once (Rust, test support):** `tddy_sandbox_fixtures::executable_script::write_executable_script` (moved from `tddy-testing-commons`, which
  re-exports it, together with the warm-up that `remote_target::write_executable` carried): a `#!/bin/sh` script gets a first-line guard and is exec'd once,
  untimed, before the writer returns. Six agent-backend suites use it (`headless_driver_acceptance`, `headless_renderer_port`, `conversation_id_adapter_unit`,
  `agent_env_allow_list`, `spec_backend_integration`, `spec_headless_turn_deadline`, which carried its own copy); `tddy-sandbox-fixtures` is a dev-dependency
  of `tddy-agent-backend` (`tddy-testing-commons` cannot be: it depends on `tddy-core`, which depends on `tddy-agent-backend`). No sandbox exception.
  The six targets: 20 parallel sandboxed runs each, then the two former failures 30 each, under load: 0 failures.
- **`tddy-sandbox-cgroups`:** three `#![cfg(target_os = "linux")]` files; on macOS they compile to zero tests, so re-enabling them proves only that they compile.
  Whether a Linux host needs `no-sandbox` is open and recorded in lesson 44.
- **List:** `bazel/acceptance/process-tests.txt` (15 targets); fifteen `excluded` lines left `agent-backend.txt`, `process-libs.txt`, `runtime-libs.txt`;
  `--all` passes (13 lists). Five TODOs deleted (task, metrics, metrics-store, process-capture, sandbox-cgroups); `remote-shell` keeps only
  `one_ssh_spawn_site` (sibling-sources), `agent-backend` loses two rows.
- **Stressed:** all 15 targets 5x uncached; the flaky one 20x (the six stub-writing targets) and 30x (the two former failures).
- **Rust:** test support and tests only; `cargo test -p tddy-testing-commons -p tddy-sandbox-fixtures -p tddy-agent-backend` pass apart from the three suites that need `tddy-acp-stub` built first. Skill lesson 44.
