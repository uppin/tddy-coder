# Flat dependencies, tranche 4: sandbox-runner, build plugins and VM behind apis (#flat-t4 5)

**Type**: Refactor
**Complexity**: 4/5

## Responsibility
Four independent cuts, one PR. Nothing deep moves into an api; behaviour stays where it is and the program's
wiring hands it in.
1. **Build plugins**: `tddy-bsp` stops choosing the five plugin crates. The registry is assembled by a new wiring
   part `tddy-build-plugins` (`packages/tddy-build/plugins`, class `wiring`) and passed to bsp, beside the engine
   it already takes. `tddy-vm::build_vm_image` takes its registry the same way.
2. **VM**: `tddy-vm` gets an `:api` (`tddy_vm_api`) holding the `Vm` port and its values. `tddy-demo-vm-service`
   holds `Option<Arc<dyn Vm>>` in `DemoVmState`; the daemon installs `QemuVm` through session-lifecycle's
   `with_demo_vm`.
3. **Sandbox runner**: `tddy-sandbox-runner` gets an `:api` (`tddy_sandbox_runner_api`): the relay traits and
   values, plus a `HostRelay` port whose impl `RunnerHostRelay` stays in the runner. daemon-sandbox reads it
   from an install slot (as its stdio framing, `daemon-sandbox/src/stdio_framing.rs:13`); sandbox-qemu takes it
   as a parameter from its `whole/`. sandbox-darwin drops a re-export. tddy-tools restates the 15-line UDS
   connector (precedent `tddy-index-daemon/whole/src/ping.rs:52-67`).

## Rows cut
P45 P46 P47 P48 P49 bsp→build-{buildroot,docker,qemu,rust,typescript}; P387 vm→build-qemu; P169
demo-vm-service→vm; P161 daemon-sandbox→sandbox-runner; P225 sandbox-darwin→sandbox-runner; P227
sandbox-qemu→sandbox-runner; P377 tools→sandbox-runner.

## Boundaries
- Classes touched: deep `tddy-bsp`, `tddy-vm`, `tddy-demo-vm-service`, `tddy-sandbox-runner`, `tddy-daemon-sandbox`,
  `tddy-sandbox-qemu`, `tddy-sandbox-darwin`, `tddy-tools`, `tddy-session-lifecycle`, `tddy-coder`; wiring `tddy-daemon`,
  `tddy-coder-cli`, `tddy-demo`, `tddy-tools-cli`, `tddy-sandbox-qemu-whole`, `tddy-vm-build` (tests); tests-only
  `tddy-bsp/whole`, `tddy-sandbox-testkit`, `tddy-daemon-rpc-whole-wiring-tests`. New: interfaces
  `//packages/tddy-vm/api`, `//packages/tddy-sandbox-runner/api`; wiring `tddy-build-plugins`; tests-only
  `tddy-daemon-sandbox-whole-wiring-tests`. **Adds no deep→implementation edge and no allowlist row.**
- Out of scope: `ExecPlan`/`ExecPlanFile` (P23, P300: HA2/HL2 add them to this api; `ExecPlan::child_env` at
  `exec_plan.rs:60` does I/O and stays a runner function), P233 runner→tool-engine (TE1), P506-P509, P230, P50,
  P53, P69, P165 (C1), P388, P568, daemon-sandbox's other rows.
- Sizes (`lines.py`, prod): bsp 727, vm 5567, runner 2801, daemon-sandbox 4787, demo-vm-service 264, sandbox-qemu
  417, darwin 408, tools 7155, coder 6591: each moves under ±150, none nears 10k. session-lifecycle 19550 is already
  over; this adds ~15 lines (treatment: none, its split is HL's).

## Dependencies
None. T1 (#1540) and TE1 also edit `runner.rs:1970` / `whole/src/main.rs:44`; whoever lands second rebases.

## Plan
All lines at master `3a74e1348`. "api path" = `tddy_<crate>_api::api::X`, re-exported by the implementation at its old
path (`pub use tddy_<crate>_api::api; pub use api::{…};`) so unlisted callers don't change.

### A. Build plugins (P45-P49, P387)
1. New `packages/tddy-build/plugins` (Cargo `tddy-build-plugins`, lib `tddy_build_plugins`): move
   `pub fn plugin_registry() -> PluginRegistry` and its test verbatim from `tddy-bsp/src/plugins.rs:9-44`.
   `PluginRegistry` is `tddy_build_api::api::PluginRegistry` (`tddy-build/api/mod.rs:36`). Deps: `//packages/tddy-build/api:api`
   + the five plugin crates. Register in root `Cargo.toml` members, root `BUILD.bazel` (cargo-files list and
   package list, as `tddy-build/whole` is), `crates.json` (`wiring`), README first paragraph, `Cargo.lock` package entry.
2. bsp: delete `src/plugins.rs`, `lib.rs:20` and `:24`. Add `registry: Arc<PluginRegistry>` after `engine` to
   `build_catalog_provider` (`provider.rs:106`), `register_catalog_provider` (`:114`), struct `TddyBuildCatalogProvider`
   (`:19`, used at `:27`,`:41`), `BspServiceImpl::new` + field (`service.rs:70`, used at `:144`), `DaemonBspService::new`
   + field (`bsp_service.rs:46`, passed at `:65`), `build_bsp_service_entry` (`lib.rs:37`; its test at `:117` passes
   `Arc::new(PluginRegistry::new())`), `run_build(build_engine, registry, args)` (`build_cli.rs:102`, used at `:122`).
   Drop the five plugin deps from bsp's BUILD/Cargo.
3. Callers pass `Arc::new(tddy_build_plugins::plugin_registry())`: daemon `mount_entries.rs:276`, `mount_host.rs:520`;
   tools-cli `main.rs:356`; coder-cli `build_executor.rs:50` (replaces `tddy_bsp::plugin_registry()`); bsp/whole tests
   `daemon_bsp_service_acceptance.rs:39,51`, `bsp_service_acceptance.rs:66,76`, `session_catalog_populate.rs:27`,
   `build_catalog_provider_acceptance.rs:15`.
4. tddy-coder threads `plugins: Arc<PluginRegistry>` after `build_engine` through `run_main` (`run.rs:329`),
   `run_with_args` (`:1184`), `run_daemon` (`:1567`), `run_full_workflow_tui` (`:3054`) to `:1650`, `:2046`, `:3072`.
   Wiring: coder-cli `main.rs:76`, demo `main.rs:63` build it.
5. vm: `build_vm_image(engine, registry: Arc<PluginRegistry>, repo_root, build_target)` (`build.rs:1253`); delete
   `build.rs:7` and `:1269-1271`. Only caller `tddy-vm-build/tests/build_image_acceptance.rs:43` builds a
   registry holding `QemuPlugin` (dev dep `tddy-build-qemu`).

### B. VM api (P169)
6. New `packages/tddy-vm/api` (`tddy_rust_api(crate_name = "tddy_vm")`, crates `serde`, `thiserror-1.0.69`,
   proc `async-trait`): move `vm.rs:7-48`, `:92-264` (PortForward, VmArch + `host()`, VmAccel, UefiFirmware, VmLogin,
   VmConfig, RunningVm, ForwardHandle, VerifyResult, VmError, `trait Vm`, `impl Vm for Arc<T>`) and `NinePShare`
   (`cloud_init.rs:597-606`, re-exported there). `VmAccel::host_default` (`vm.rs:60`) opens `/dev/kvm`: it stays as
   `pub fn host_default_accel() -> VmAccel` in `tddy-vm/src/vm.rs` with `kvm_is_usable`; repoint its 22 callers
   (`grep -rn 'VmAccel::host_default'`, incl. the serde default at `vm_manifest.rs:46`). `has_api = True`.
7. `DemoVmState` (`activity_hub.rs:28`) gains `pub vm: Option<Arc<dyn tddy_vm_api::api::Vm>>`; handlers replace
   `tddy_vm::QemuVm` (`demo_vm_coordinate_handlers.rs:119-120`, `:168-169`) with it, refusing
   `Status::failed_precondition("no VM backend is installed on this host")` when `None`; the rest of `tddy_vm::`
   becomes `tddy_vm_api::api::`. BUILD dep `//packages/tddy-vm/api` (Cargo keeps `tddy-vm` path).
8. session-lifecycle: `HostPorts` (`svc_host_groups.rs:12`) gets `demo_vm: Option<Arc<dyn Vm>>`, `None` in `unwired()`
   (`:65`); `pub fn with_demo_vm(mut self, vm: Arc<dyn Vm>) -> Self` in `svc_demo_vm_ports.rs`, shaped like
   `with_terminal_exposure` (`terminal_bridge_impl.rs:14-18`); `demo_vm_service_state` (`handler_state.rs:162`) sets
   `vm`. Daemon `mount_host.rs:312` chain adds `.with_demo_vm(Arc::new(tddy_vm::QemuVm))`.

### C. Sandbox-runner api (P161, P225, P227, P377)
9. New `packages/tddy-sandbox-runner/api` (crates `bytes`, `futures-util`, `tokio`, `tokio-stream`, `tonic-0.12.3`;
   proc `async-trait`; deps `//packages/tddy-service-interface`, `//packages/tddy-rpc`, `//packages/tddy-sandbox/api`,
   `//packages/tddy-stdio/contract:tddy-stdio-contract`). Moves, with their impls: `host_relay.rs:35` (made `pub type
   SessionFrameStream`), `:44-66` `SessionChannelClient` + its impl for `SandboxClient` (orphan rule keeps it with the
   trait), `:186-246` `HostToolHandler`, `HostRpcHandler`, `NullRpcHandler`, `:248-275` `HostRelayConfig`,
   `HostTerminalEvent`, `:311-347`, `:353` `IN_JAIL_TOOL_TIMEOUT`, `:1044-1063` `NullToolHandler`; all of
   `egress_policy.rs` (`EgressPolicy` = `tddy_sandbox_api::api::EgressPolicy`, `tddy-sandbox/api/mod.rs:21`);
   `conversation_root.rs:15`; `runner.rs:2229` `SandboxClient`. `RpcResult` = `tddy_rpc::RpcResult` (`tddy-rpc/src/lib.rs:17`);
   `StdioClient` = `tddy_stdio_contract::StdioClient` (`contract/src/lib.rs:40`). Add blanket
   `impl<T: SessionChannelClient + ?Sized> SessionChannelClient for Box<T>` and
   `impl<T: HostToolHandler + ?Sized> HostToolHandler for Arc<T>`. Runner `lib.rs:9-32` re-exports every moved name
   at its old path; `has_api = True`.
10. Port in the api, `#[async_trait] pub trait HostRelay: Send + Sync`, each method replacing:
    `connect_uds(&self, uds_path: &Path) -> Result<SandboxClient, String>` ← `connect_sandbox_client_uds(uds_path: &Path)
    -> Result<SandboxClient>` (`runner.rs:2257`); `connect_tcp(&self, fs: &dyn Fs, ready_marker: &Path) ->
    Result<SandboxClient, String>` ← `connect_sandbox_client(fs: &dyn Fs, ready_marker: &Path)` (`runner.rs:2267`);
    `stdio_client(&self, client: Arc<dyn StdioClient>) -> Box<dyn SessionChannelClient>` ← `StdioSandboxClient::new`
    (`host_relay.rs:76`); `run_host_relay_with_rpc(&self, client: Box<dyn SessionChannelClient>, tool_handler:
    Arc<dyn HostToolHandler>, rpc_handler: Arc<dyn HostRpcHandler>, config: HostRelayConfig, stdin_rx:
    mpsc::UnboundedReceiver<Bytes>) -> Result<JoinHandle<()>, String>` ← `run_host_relay_with_rpc<H, C>` (`host_relay.rs:581`).
    Impl `pub struct RunnerHostRelay;` in new `runner/src/host_relay_port.rs`, delegating (errors `format!("{e:#}")`).
11. daemon-sandbox: new `src/host_relay_slot.rs`: `static` `OnceLock<Arc<dyn HostRelay>>`, `pub fn install_host_relay(
    relay) -> Result<(), HostRelayAlreadyInstalled>`, `pub fn host_relay() -> Result<Arc<dyn HostRelay>, NoHostRelay>`,
    exported from `lib.rs` like `install_stdio_framing`. Repoint: `sandbox_action.rs:14,218,251` (uds/tcp connect +
    `run_host_relay_with_rpc(Box::new(client), Arc::new(NullToolHandler), Arc::new(NullRpcHandler), …)`),
    `jail_host_bridge.rs:235` (`connect_uds`), `:337,356` (`stdio_client`, `run_host_relay_with_rpc`, handler in `Arc`),
    `workspace_tool_sandbox.rs:492` (`stdio_client(client).open_session_channel(…)`); types to api paths
    (`lib.rs:74`, `workspace_tool_sandbox.rs:30`, `jail_host_bridge.rs:109,290,306,328,329,360,376-389`, `sandbox_session.rs:526-668`).
    Installs: daemon `runtime/build_context.rs:147` and session-lifecycle `svc_host_builders/stores.rs:11` (beside the
    framing; rides P300, which HL2 then moves), `let _ = install_host_relay(Arc::new(tddy_sandbox_runner::RunnerHostRelay));`.
12. daemon-sandbox tests that drive a real relay move to new `packages/tddy-daemon-sandbox/whole/wiring-tests`
    (`wiring_tests_only`, shaped like `tddy-daemon-rpc/whole/wiring-tests`, same BUILD attributes/tags they had) and
    install the relay: `tool_egress_allowlist_acceptance.rs`, `sandbox_stdio_seatbelt_acceptance.rs`,
    `sandbox_session_stdio_acceptance.rs`, `sandbox_runner_spawn_smoke.rs`, and the unit test
    `sandbox_session.rs:446-530`. `jail_terminal_snapshot_acceptance.rs` stays (type only). daemon-rpc wiring-tests'
    `in_jail_conversation_acceptance.rs:346` installs it too (dev dep runner).
13. sandbox-qemu: `run_sandbox_qemu(fs, relay: Arc<dyn HostRelay>, args)` (`lib.rs:44`) uses `connect_tcp` and
    `run_host_relay_with_rpc` (`:101`, `:111-114`); whole `main.rs:10` passes `Arc::new(RunnerHostRelay)`. BUILD/Cargo:
    lib → runner api, whole adds runner.
14. sandbox-darwin: delete `lib.rs:9-15`; repoint to `tddy_sandbox_runner::`: sandbox-app `sandboxed_session.rs:595`,
    `bridge.rs:160`; sandbox-testkit `src/lib.rs:46`, `tests/sandbox_runner_behavior_acceptance.rs:7`. Move
    `darwin/tests/sandbox_runner_acceptance.rs` to `tddy-sandbox-testkit/tests/` with its dev deps. Drop the runner dep.
15. tools: `index_client.rs:178` uses a local `connect_uds_channel` copied from `runner.rs:2238-2253`; Cargo adds
    `hyper-util = { version = "0.1", features = ["tokio"] }`, `tower = "0.4"` (both locked already), drops the runner
    (and its comment, `Cargo.toml:31-37`).

### D. Contract
16. Delete the 11 row files and their `LOCKED_ROWS` lines (as #1488 and #1540 did).

## Risk: tool engine in the jail
**Yes: `whole/` may depend on `tddy-tool-engine`, and nothing stops it.** `tddy-sandbox-runner-whole` is class `wiring`
(`tools/flat-dependencies/crates.json:627-631`), and a wiring node "may depend on anything"
(`docs/dev/guides/flat-dependencies.md`, § The classes, row _Wiring node_); the guard refuses edges only out of the other
classes. Today `whole/BUILD.bazel:7-11` lists `tddy-fs`, `tddy-fs/contract`, `tddy-sandbox-runner`; adding
`//packages/tddy-tool-engine` changes nothing the jail binary links, since the runner already links it
(`tddy-sandbox-runner/BUILD.bazel:16`). Precedent: `tddy-sandbox-app` (wiring) depends on both (`BUILD.bazel:19,24`).
What the runner uses: constants `IN_JAIL_RELAYABLE_EXEC_TOOLS` / `EXEC_TOOL_SERVICE` (`conversation_root.rs:54`,
`runner.rs:80,115,3208`; defined `tool-engine/src/exec_tool_entry.rs:9,17`) belong in TE1's api; the one behaviour call
is `execute_tool_with_env` (`runner.rs:1854` → `tool-engine/src/lib.rs:212`) in `InJailToolExecutor` (`runner.rs:1823`),
built at `:1799` in `run_workspace_tool_runner_inner` (`:1765`), reached only from `run_workspace_tool_runner`
(`:1970`) ← `whole/src/main.rs:44`. So TE1 adds an `Arc<dyn …>` exec-tools parameter there beside T1's
`Arc<dyn TasksFactory>` (#1540 plan § 6), built by `main.rs`. The only cost is a textual conflict with T1 on those two lines.

## Verification
Bazel only, scoped (node-brief Gates): `-Dwarnings` build of each changed package and its rdeps,
`//tools/flat-dependencies:all`, the hermetic structure tests of touched packages, `scripts/run-ci-script-checks.sh`,
`rustfmt --edition 2021 --check` on changed files.

## Decisions
