# 2026-12-22 — Bazel: process-tests

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 5/19 (`process-tests`, #1308, standalone on `master`)

- **Macro (own commit):** `tddy_rust_crate(test_tags = {"<stem>": [tags]})`, Bazel tags per integration test; default empty.
- **15 tests leave `excluded_tests`:** `tddy-task` cancellation; `tddy-metrics` process_tree; `tddy-metrics-store` session_process_metrics;
  `tddy-process-capture` capture_budget, linux_capture, macos_capture, tree_capture; `tddy-remote-shell` coder_shell_acceptance, shell_contract,
  ssh_shell_acceptance; `tddy-agent-backend` spec_headless_turn_deadline, conversation_id_adapter_unit; `tddy-sandbox-cgroups` cgroups_spawn,
  jail_smoke, stdio_piping_acceptance. Fourteen pass as they were.
- **Sandbox:** `conversation_id_adapter_unit` gets `no-sandbox` (15 of 60 parallel runs failed inside the darwin sandbox, 0 of 120 outside).
  The three cgroups files carry it for Linux; on macOS they compile to zero tests, so it is untried here.
- **List:** `bazel/acceptance/process-tests.txt` (15 targets); fifteen `excluded` lines left `agent-backend.txt`, `process-libs.txt`, `runtime-libs.txt`;
  `--all` passes (13 lists). Five TODOs deleted (task, metrics, metrics-store, process-capture, sandbox-cgroups); `remote-shell` keeps only
  `one_ssh_spawn_site` (sibling-sources), `agent-backend` loses two rows.
- **Stressed:** all 15 targets 5x uncached; the flaky one 60x with and without the tag.
- **No Rust changed.** Skill lesson 44.
