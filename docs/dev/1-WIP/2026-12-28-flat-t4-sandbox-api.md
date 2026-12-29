# Flat dependencies, tranche 4: daemon-sandbox api, the backend choice in wiring (#flat-t4 11)

**Type**: Refactor
**Complexity**: 5/5

## Responsibility
1. **`tddy-daemon-sandbox/api`** (new, `tddy_daemon_sandbox_api`): the three values its light callers need
   (`SessionScopedResource`, `RUNNER_PID_FILE`, `workspace_sandbox_platform_support`) and the new port
   `SandboxBackend`. Values and a trait only; no state, no spawn.
2. **The backend choice moves to wiring.** daemon-sandbox stops naming cgroups, darwin and qemu: it spawns through
   `SandboxBackend`, read from an install slot (the shape of its stdio framing, `src/stdio_framing.rs:6-20`, and
   SB2's host relay). The choice itself (qemu when `TDDY_SANDBOX_BACKEND=qemu`, else Seatbelt / cgroups) moves
   verbatim into a new wiring part `tddy-daemon-sandbox/whole` as `PlatformSandboxBackend`; the programs install it.
   The macOS toolchain probe `detect_allow_read_paths` moves from darwin into daemon-sandbox's `runner_paths.rs`
   beside its own `otool` probe, so plan building never needs a backend.
3. **Tests that spawn a real jail are wiring tests** and move to tests-only parts that install the backend.
4. **T23**: darwin's last recipes test moves to darwin's wiring-tests part.

## Rows cut
P61 cli-sessions>daemon-sandbox; P115 daemon-livekit>daemon-sandbox; P249 session-activity>daemon-sandbox;
P157 daemon-sandbox>sandbox-cgroups; P158 daemon-sandbox>sandbox-darwin; P159 daemon-sandbox>sandbox-qemu;
T23 sandbox-darwin>sandbox-recipes; T34 session-lifecycle>sandbox-cgroups (its only users move, step 9).
**Restored:** P160 daemon-sandbox>sandbox-recipes (see Decisions).

## Boundaries
- Classes: deep `tddy-daemon-sandbox`, `tddy-cli-sessions`, `tddy-daemon-livekit`, `tddy-session-activity`,
  `tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-sandbox-darwin`; wiring `tddy-daemon`, `tddy-sandbox-app`,
  `tddy-tools-cli`; tests-only `tddy-build-whole`, `tddy-daemon-rpc-whole-wiring-tests`,
  `tddy-sandbox-darwin-whole-wiring-tests`. New: interface `//packages/tddy-daemon-sandbox/api`; wiring
  `tddy-daemon-sandbox-whole`; tests-only `tddy-session-lifecycle-whole-jail-tests` (and
  `tddy-daemon-sandbox-whole-wiring-tests` if #1544 has not created it). **Adds no deep→implementation edge and
  no allowlist row.** Adds no `tddy_core::` path.
- Out of scope: P160 and P22 (recipes), P161 (SB2), P132/P14/P290/P322 (daemon-sandbox's deep callers), the
  backend crates' own code (unchanged but for darwin losing `detect_allow_read_paths`).
- Sizes (`lines.py`, prod/tests): daemon-sandbox 4787/4057 → ~4790/~3000; session-lifecycle 19542/53522 →
  19542/~48800 (over already; split is HL's: none); daemon-rpc 25490/47746 → 25490/~46100 (none); new api ~70,
  whole ~70, jail-tests 0/~4800. No target crosses 10k by this change.

## Dependencies
- **#1483** (flat-ports 11, sandbox ports) must be on master first: every signature below is the one it leaves
  (`spawn_sandbox_plan(fs, plan, ports: &SandboxPorts)`, backends take `materializer: &dyn PlanMaterializer`), and
  T23 uses the darwin wiring-tests part it creates.
- **SB2 #1544** plans `packages/tddy-daemon-sandbox/whole/wiring-tests` (step 12) and moves
  `sandbox_stdio_seatbelt_acceptance.rs`, `sandbox_session_stdio_acceptance.rs`, `sandbox_runner_spawn_smoke.rs`,
  `tool_egress_allowlist_acceptance.rs` there, and adds `src/host_relay_slot.rs`. Shared files: daemon-sandbox
  `lib.rs`, `BUILD.bazel`, `Cargo.toml`, those test files, daemon `runtime/build_context.rs:147`, darwin
  `BUILD.bazel`/`Cargo.toml`. If #1544 landed first, reuse its part; otherwise create it as its step 12 says and
  move all six spawning suites (step 8); #1544 then rebases. Whoever lands second adds the other's install line.
- **SE2 #1547** changes `dial_and_bridge*` signatures in `sandbox_session.rs`; this plan does not touch them.

## Plan
Lines: master `d9d2da8b9`, unless marked **#1483** (its head `origin/feature/flat-ports/sandbox-ports`).
Callers outside the crate write `tddy_daemon_sandbox_api::api::X`; daemon-sandbox re-exports each at its old path.

1. **New `packages/tddy-daemon-sandbox/api`**: `BUILD.bazel` `tddy_rust_api(crate_name = "tddy_daemon_sandbox", deps =
   ["//packages/tddy-sandbox/api", "//packages/tddy-fs/contract:tddy-fs-contract"])` like `packages/tddy-sandbox/api`;
   `lib.rs` (`#[path = "mod.rs"] pub mod api;`), `mod.rs` holding, moved verbatim with their docs:
   - `pub trait SessionScopedResource: Send + Sync {}` ← `src/sandbox_session.rs:22-33`.
   - `pub const RUNNER_PID_FILE: &str = "runner.pid";` ← `src/workspace_tool_sandbox.rs:40-41`.
   - both cfg arms of `pub fn workspace_sandbox_platform_support() -> Result<(), SandboxError>` ←
     `src/workspace_tool_sandbox.rs:308-325` (`SandboxError` = `tddy_sandbox_api::api::SandboxError`,
     re-exported at `packages/tddy-sandbox/api/mod.rs:20`).
   - new port `pub trait SandboxBackend: Send + Sync { fn spawn_plan(&self, fs: std::sync::Arc<dyn
     tddy_fs_contract::Fs>, plan: SandboxPlan, materializer: &dyn PlanMaterializer) -> Result<SandboxHandle,
     SandboxError>; }`, replacing the dispatch in `spawn_sandbox_plan` (**#1483** `src/runner_spawn.rs:115-148`) and
     `spawn_confined_plan` (**#1483** `src/sandbox_action.rs:472-506`). `SandboxPlan` (`api/mod.rs:19-21`),
     `PlanMaterializer` (**#1483** `api/mod.rs:26-28`), `SandboxHandle` (via `pub use tddy_sandbox_rules::*`,
     `api/mod.rs:32`; `rules/src/lib.rs:25`).
   - `#[derive(Debug)] pub struct NoSandboxBackend;` and `pub struct SandboxBackendAlreadyInstalled;` (Display:
     "no sandbox backend is installed in this process" / "a sandbox backend is already installed"), and
     `impl From<NoSandboxBackend> for SandboxError` → `SandboxError::Unsupported { platform:
     std::env::consts::OS.to_string(), message: e.to_string() }`.
   daemon-sandbox `BUILD.bazel` `has_api = True`; `src/lib.rs` adds `pub use tddy_daemon_sandbox_api::api;`;
   `sandbox_session.rs:33` becomes `pub use tddy_daemon_sandbox_api::api::SessionScopedResource;`;
   `workspace_tool_sandbox.rs:41,308-325` become `pub use tddy_daemon_sandbox_api::api::{RUNNER_PID_FILE,
   workspace_sandbox_platform_support};`.
2. **Callers (P61, P115, P249)** — BUILD dep `//packages/tddy-daemon-sandbox` → `//packages/tddy-daemon-sandbox/api`
   (Cargo keeps the `tddy-daemon-sandbox` path, as `tddy-sandbox-qemu/Cargo.toml:14-16` does):
   cli-sessions `src/session_toolcall.rs:78`; daemon-livekit `src/livekit_peer_discovery/advertisement.rs:62,71`;
   session-activity `src/session_deletion.rs:144,673` (fix the comments at `Cargo.toml:65,70`).
3. **Slot** `src/sandbox_backend_slot.rs`: `static SANDBOX_BACKEND: std::sync::OnceLock<Arc<dyn SandboxBackend>>`;
   `pub fn install_sandbox_backend(backend: Arc<dyn SandboxBackend>) -> Result<(), SandboxBackendAlreadyInstalled>`;
   `pub fn sandbox_backend() -> Result<Arc<dyn SandboxBackend>, NoSandboxBackend>`; exported from `lib.rs` beside
   `install_stdio_framing` (`lib.rs:18-20`).
4. **Spawn through the port**: the three cfg arms of `spawn_sandbox_plan` (**#1483** `runner_spawn.rs:115-148`) become
   one: `crate::sandbox_backend()?.spawn_plan(fs, plan, ports.materializer.as_ref())`. `spawn_confined_plan`
   (**#1483** `sandbox_action.rs:472-506`) is deleted; its callers (**#1483** `:202`, `:385`) call
   `crate::sandbox_session::spawn_sandbox_plan`. Delete `qemu_backend_requested` (`runner_spawn.rs:99-105`, **#1483** `:101-107`; no
   caller outside the crate). Callers' signatures do not change (agent-launch `jail_launch.rs:250`,
   `tab_jail_launch.rs:321`; sandbox-app `sandboxed_session.rs:479`, `spawn.rs:548`; in-crate
   `build_action_sandbox.rs:305`, `workspace_tool_sandbox.rs:419`).
5. **Probe**: move `detect_allow_read_paths` and `push_allow_path` (darwin `src/spawn.rs:202-250`) into
   `runner_paths.rs` as the `#[cfg(target_os = "macos")]` arm replacing `:83-86`; drop it from darwin
   `src/lib.rs:7`.
6. Remove cgroups, darwin, qemu from daemon-sandbox `BUILD.bazel:15-17` and `Cargo.toml` (`tddy-sandbox-qemu` and the
   two target-cfg tables).
7. **New wiring part `packages/tddy-daemon-sandbox/whole`** (Cargo `tddy-daemon-sandbox-whole`, lib
   `tddy_daemon_sandbox_whole`, class `wiring`; root `Cargo.toml` members, root `BUILD.bazel` lists as
   `tddy-sandbox-runner/whole` is, `crates.json`, README first paragraph, `Cargo.lock` entry): move
   `qemu_backend_requested` (`runner_spawn.rs:99-105`) and the three dispatch arms (**#1483**
   `runner_spawn.rs:115-148`) into `pub struct PlatformSandboxBackend; impl SandboxBackend for
   PlatformSandboxBackend`, the qemu check still per call; `pub fn install_platform_sandbox_backend() ->
   Result<(), SandboxBackendAlreadyInstalled>`. Deps: daemon-sandbox, its api, `tddy-fs/contract`,
   `tddy-sandbox/api`, cgroups, darwin, qemu (as daemon-sandbox lists them today). Installs:
   daemon `src/runtime/build_context.rs:147`; sandbox-app `src/main.rs:362` (after the tasks factory);
   tools-cli `src/main.rs:306`; tests `tddy-build/whole/tests/hermetic_build_action_acceptance.rs` and
   daemon-rpc wiring-tests `in_jail_conversation_acceptance.rs:91`. Each `let _ =` like the framing.
8. **daemon-sandbox jail suites** → `packages/tddy-daemon-sandbox/whole/wiring-tests` (see Dependencies), each
   test calling `install_platform_sandbox_backend()` beside its framing install: `action_sandbox_acceptance.rs`,
   `declared_tools_workspace_jail_acceptance.rs`, `sandbox_runner_inspect.rs` (+ SB2's three spawning suites);
   their `nonhermetic_tests` entries (`BUILD.bazel:47-52`) and test_bins move with them.
9. **session-lifecycle jail suites** → new `packages/tddy-session-lifecycle/whole/jail-tests`
   (`wiring_tests_only`, shaped like `whole/tools-cli-tests`): `claude_cli_jail_from_spec_acceptance`,
   `sandbox_behavior_acceptance`, `sandboxed_claude_launch_baseline`, `sandboxed_session_lifecycle_acceptance`,
   `sandboxed_claude_cli_acceptance`, `sandboxed_cli_harness_acceptance`, `sandboxed_cursor_cli_acceptance`,
   `sandbox_shell_tab_jail_linux`, `sandbox_start_refusal_acceptance`, `sandboxed_codebase_lifecycle_acceptance`,
   `sandboxed_codebase_placement_acceptance`, with `tests/claude_jail_support/` and `tests/sandboxed_claude_support/`
   (used by nothing else). Copy their `nonhermetic_tests` (`BUILD.bazel:113-123`), `per_test_data` and test_bins
   entries; dev deps from their imports. Drop the cgroups `select` (`BUILD.bazel:70-73`) and Cargo dev-dep.
10. **daemon-rpc jail suites** → `packages/tddy-daemon-rpc/whole/wiring-tests/tests/`:
    `sandboxed_codebase_seatbelt_acceptance.rs`, `workspace_tool_sandbox_seatbelt_acceptance.rs` (their
    `BUILD.bazel:78-79` entries), `sandboxed_codebase_lifecycle_exec_tool_acceptance.rs`,
    `sandboxed_codebase_placement_exec_tool_acceptance.rs`.
11. **Any other test that reaches `spawn_sandbox_plan`** fails with "no sandbox backend is installed in this
    process": in a wiring or tests-only package, install; in a deep package, move it as above. Never install a
    double that hides it.
12. **T23**: move `packages/tddy-sandbox-darwin/tests/profile_loopback_validity.rs` to
    `whole/wiring-tests/tests/` (add it to that part's `nonhermetic_tests` as `"seatbelt"`, add
    `//packages/tddy-sandbox/api` to its dev_deps if missing); drop recipes from darwin's dev deps.
13. Contract: row files P61 P115 P157 P158 P159 P249 T23 T34 deleted (commit 2).

## Verification
Bazel only, scoped (node-brief Gates): `-Dwarnings` build of each changed package and its rdeps,
`//tools/flat-dependencies:all`, the hermetic structure tests of touched packages, `scripts/run-ci-script-checks.sh`,
`rustfmt --edition 2021 --check` on changed files. The jail suites themselves run on CI.

## Decisions
- **P160 restored.** Cutting daemon-sandbox→recipes needs a recipes `:api` (requests, grants, `SandboxRecipe`,
  `HomeError`, `BinaryLibraries`) plus an ~8-method port, after C1 #1539 puts `HarnessRoute` in an api; and the
  in-crate unit tests that build plans through recipes (`tool_jail.rs:249`, `sandbox_plan_builder.rs:277`, and the
  plan suites) would all need the real recipes or a move. Its own node: **SR2 — tddy-sandbox-recipes `:api` and a
  `SandboxRecipes` port installed beside `SandboxBackend` (P160), after #1539.** Alternative: fold recipes into
  daemon-sandbox (the guide's "they are one target"), rejected for now: it deletes a crate and grows a deep module.
- **Install slot, not a parameter.** `SandboxPorts` (#1483) is a contract and cannot name `SandboxPlan`; threading a
  second handle would change every caller in agent-launch, session-lifecycle, daemon-rpc, session-split and
  sandbox-app. A slot follows the crate's stdio framing and SB2's host relay. Missing → `SandboxError::Unsupported`
  with a message naming the slot, so a test that forgot it fails loudly, not as a refusal.
- **The port lives in daemon-sandbox's api**, not `tddy-sandbox/api`: daemon-sandbox owns the need, the backend
  crates stay untouched, and #1483's api is not reopened.
- **Behaviour change (other OSes only):** `spawn_confined_plan`'s message "sandbox action execution requires macOS or
  Linux" becomes `spawn_sandbox_plan`'s "platform sandboxes are not available on this OS".
- **T34 cut too**: its four users are among the moved session-lifecycle suites.
- **Found while implementing (SB1 agent):** `tddy-session-lifecycle`'s `pub use tddy_daemon_sandbox::*` made `api`
  ambiguous with `tddy_daemon_kernel::*`; the glob is now a named list. One more suite spawned a real jail from a
  deep package (`a_project_home_main_set_up_in_a_sandbox_is_listed_with_session_role_project_home`, macOS only): it
  moved to `whole/jail-tests/tests/project_home_main_in_a_sandbox_acceptance.rs`, sharing the fixtures by `#[path]`.
  `tddy-daemon-sandbox/whole/wiring-tests` already existed on master, so it was reused; #1544 has not landed.

