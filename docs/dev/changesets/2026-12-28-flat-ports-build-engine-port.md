# 2026-12-28 — The build engine went behind a port

**Type:** Refactor

`#flat-ports 12/16` ([#1484](https://github.com/uppin/tddy-coder/pull/1484)).

- **Before**, five deep modules held a direct edge to the build engine (`tddy-bsp`, `tddy-coder`,
  `tddy-daemon-sandbox`, `tddy-lsp-executor`, `tddy-vm`): the BSP build server and the coder
  constructed engine behaviour in place, the coder registered the relayed `build`/`build-list`
  executor itself, the sandbox reached for the executor's `ActionSandbox` type, the lsp executor
  called the engine's `build_list_json`, and the VM image build drove discovery, graph and
  executor directly.
- **Now** the engine is a port. The build's `:api` gained the hermetic-action port
  (`ActionSandbox` / `ActionOutcome`, moved there from the engine's `src/action_sandbox.rs` and
  naming the actions `:api`'s `ActionSpec` and `ResolvedTool`) and the engine port
  (`BuildEngine { list, discover, lower, build }`, `BuildTargetLister` — the read half — and
  `BuildRequest`/`BuildListQuery`). The implementation is `TddyBuildEngine` (`src/engine.rs`):
  `plain` for the unconfined built-in-tools default, `with_tools` for the `<tddyhome>/tools`
  overrides and the hermetic sandbox; `lower` and `BuildRequest.registry` keep the plugin
  registry a per-call argument, so each caller lowers through its own (`tddy-bsp`'s five plugins,
  the VM's `QemuPlugin`). Both constructors also take the `TasksFactory` each action's task
  registry comes from; the wiring hands in `TaskRegistryFactory`.
- The five callers depend only on the `:api` and are handed the engine:
  `tddy-coder`'s registration sites take it as a parameter (`run_main`, `run_with_args`,
  `run_daemon`, `run_full_workflow_tui` gain one); the lsp executor takes a `BuildTargetLister`;
  the VM's `build_vm_image` keeps its flow — discover → find the target → lower for the output
  path → build — through the port, so a duplicate-id or unknown-target repo still fails before
  anything executes (the graph is built inside `BuildEngine::build`, where the duplicate check
  always lived).
- The wiring constructs and injects: `tddy-coder-cli` registers the relayed executor over a
  `plain` engine (`tddy-demo` does the same for its relayed toolcalls), `tddy-tools-cli`'s local
  build engine is the `with_tools` one, and `tddy-daemon` / `tddy-sandbox-app` serve the BSP
  surface and the lsp executor over `plain` engines.
- The tests that need the real engine moved to wiring packages:
  `hermetic_build_action_acceptance.rs` → `tddy-build/whole`; `bsp_service_acceptance.rs`, the
  two catalog-provider tests, the daemon BSP service tests and the session-catalog populate test
  → the new `tddy-bsp/whole` (`wiring_tests_only`, crates.json row + workspace-cargo-files +
  FLAT_DEPENDENCY_PACKAGES); `build_image_acceptance.rs` → `tddy-vm-build/tests`. The stale
  labels in the other acceptance lists point at the new labels. No assertion changed; a test
  changed only its `use` paths, the targets it depends on, the fake it is given, or the package
  it lives in.
- The allowlist rows of the cut edges are deleted (named by id in
  [the flat-dependencies guide](../guides/flat-dependencies.md)); `guard_test` passes without
  them.

See [tddy-build architecture](../../packages/tddy-build/docs/architecture.md).
