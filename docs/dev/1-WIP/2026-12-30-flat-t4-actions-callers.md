# flat-t4 AC: the action and tool callers off tddy-actions' implementation (#flat-t4 27)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- New library part `packages/tddy-actions/tools` (`tddy-actions-tools`): the declared-tool vocabulary (today `tddy-actions/api/tool/`), `ToolRegistry` with its override loading and closure resolution, and the embedded `rg` / `tddy-tools` YAML. It is pure over two ports it is handed: `Fs` and `ToolHost`.
- `tddy-actions/api` gains the `ActionRuntime` port and `apply_result_kind`; its `tool` module leaves for the library.
- `ProcessToolHost`, `ProcessRuntime` and `PipelineRuntime` stay the implementation, and wiring injects the first two.

## Rows cut

P428 `tddy-build` -> `tddy-actions`, P446 `tddy-coding-agent-specs` -> `tddy-actions`, P464 `tddy-daemon-sandbox` -> `tddy-actions`, P537 `tddy-session-store` -> `tddy-actions`.

**Left out:** P417 `tddy-agent-launch` -> `tddy-actions`; its row file stays byte-identical (see Decisions).

## Boundaries

- Classes: `tddy-actions` and the four callers are deep modules. `tddy-actions-tools` is a new `library` row in `crates.json`; the new `tddy-session-actions` tests part is `wiring_tests_only`.
- New edges: callers -> `tddy-actions/tools` (library), `tddy-actions/contract` (`ToolHost`, `TargetBinary`), `tddy-actions/api` (actions and the port); `tddy-actions/api` -> `tddy-task/api` (it has no edge back).
- **No edge from a deep module to another's implementation, and no allowlist row, is added.** No external crate is added. No re-export: `tddy_actions::tool` keeps only `ProcessToolHost`.
- Size (`lines.py`, production): `tddy-actions` 884 and its api 772 before; about 1,100 lines (production and unit tests) move from them into the part. `tddy-daemon-sandbox` 4,878, `tddy-coding-agent-specs` 3,528, `tddy-session-store` 985. `tddy-agent-launch` (35,954, over the limit) gets path changes only. Treatment: none.
- Out of scope: P441 `tddy-coder` -> `tddy-actions` (n54), P468 `tddy-daemon-sandbox` -> `tddy-task` (n32).

## Placement

**Streak:** `#flat-t4` — node 27
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/actions-callers`
**Why standalone:** it needs no other node.

## Dependencies

No behaviour need on an open node. Shared files with open PRs:

| Node | Shared files | Order |
|---|---|---|
| #1583 | `tddy-coding-agent-specs` `src/` and `BUILD.bazel`, `tddy-coding-subagent` | The one real overlap. Whoever lands second repoints the other's `tddy_actions` imports; this node should land second, since its edits there are paths only |
| #1582 | manifests and wiring of `tddy-agent-launch`, `tddy-coder`, `tddy-coder-cli`, `tddy-daemon`, `tddy-session-lifecycle`, `tddy-telegram-control`; root `BUILD.bazel`, `Cargo.toml`, `crates.json` | neighbouring lines; whoever lands second rebases |
| #1587, #1588, #1589, #1590 | hub manifests, per their plans (they carry no code yet) | the same |

Needed by: n55 (the spec holds `ToolDef`), n57 (`ActionRuntime` in session actions).

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the four row files, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. No stub code is published. This PR must not merge before `/green`.

## Green wave

**Wave:** 1
**Greenable independently:** yes
**Blocks:** n55, n57

## Plan

### 1. The library part `tddy-actions/tools`

Moves unchanged: `api/tool/{def,error,extensions,files,home,network,policy,resolve,run,secrets,template}.rs`, `src/tool/registry.rs`, the resolution half of `src/tool/resolve.rs`, and `tools/{rg,tddy-tools}.yaml` (`lib_compile_data`). `tests/tool_registry_acceptance.rs`, `tests/tool_resolve_unit.rs` and `tests/support/` follow. Deps: `tddy-actions/contract`, `tddy-fs/contract`.

```rust
pub const BUILTIN_TOOLS: &[(&str, &str)];
pub const BUILTIN_SUPPORT_TOOLS: &[(&str, &str)];
#[derive(Debug, Clone, Default, PartialEq, Eq)] pub struct ToolRegistry { .. }
pub fn builtin() -> Result<Self, ToolError>;
pub fn load_on(fs: &dyn tddy_fs_contract::Fs, builtin: Self, overrides_dir: &Path) -> Result<Self, ToolError>;
pub fn with_tool(mut self, def: ToolDef, origin: PathBuf) -> Result<Self, ToolError>;
pub fn from_embedded(sources: &[(&str, &str)]) -> Result<Self, ToolError>;
pub fn load_with_owners_on(fs: &dyn tddy_fs_contract::Fs, builtin: Self, overrides_dir: &Path, owners: &[&dyn ExtensionOwner]) -> Result<Self, ToolError>;
pub fn get(&self, id: &str) -> Option<&ToolDef>;
pub fn origin(&self, id: &str) -> Option<&Path>;
pub fn ids(&self) -> impl Iterator<Item = &str>;
pub fn resolve_closure(&self, ids: &[&str], host: &dyn ToolHost) -> Result<Vec<ResolvedTool>, ToolError>;
pub fn resolve_sibling(tool: &str, binary: &ToolBinary, dep: &ResolvedTool, host: &dyn ToolHost) -> Result<PathBuf, ToolError>;
```

The embedded source names (`packages/tddy-actions/tools/rg.yaml`) are text in errors and tests; they stay true because the part sits at that path.

Registration: root `Cargo.toml` members, root `BUILD.bazel` (package list and cargo files), `crates.json`.

### 2. `tddy-actions/api`

```rust
#[async_trait]
pub trait ActionRuntime: Send + Sync {
    /// `ProcessRuntime::spawn`, with `session_id: impl Into<String>` made a `String`.
    async fn spawn(&self, tasks: &dyn Tasks, spec: ActionSpec, session_id: String)
        -> Result<Arc<TaskHandle>, ActionError>;
}
pub fn apply_result_kind(result_kind: Option<&str>, stdout: &str, stderr: &str, exit_code: i32) -> Value;
```

`ProcessRuntime` implements the port. `apply_result_kind` moves from `src/result_kind.rs` with its unit test: a pure conversion, like the ones already in `api/convert.rs`.

### 3. Callers of the four rows

- **P446** (paths only): `src/{headless,lib,registry,session,spec}.rs`, `src/spec/{acp,argv,headless_section}.rs`, `src/slots/mod.rs` and the 20 suites that name `tddy_actions`.
- **P428**: `src/{action_convert,builtin,engine,executor}.rs`, `src/executor/tool_run.rs`. `ExecuteOptions` gains `runtime: Arc<dyn ActionRuntime>` and `host: Arc<dyn ToolHost>`, and `ExecuteOptions::on` and `TddyBuildEngine::plain` take both; `with_tools` takes the runtime (its `BuildTools` holds the host). `execute_target` keeps its six parameters. Constructors to update: `tddy-tools-cli/src/build_engine.rs`, `tddy-coder-cli/src/main.rs`, `tddy-demo/src/main.rs`, `tddy-sandbox-app/src/main.rs`, `tddy-daemon/src/runtime/{mount_host,mount_entries}.rs`, `tddy-vm-build/tests/build_image_acceptance.rs`, four `tddy-bsp/whole` suites. All are wiring.
- **P464**: `src/{action_service,build_action_sandbox,sandbox_action,sandbox_plan_builder,sandbox_runtime,tool_jail,workspace_tool_sandbox}.rs`. `ActionServiceImpl::new` takes the runtime (six parameters). `for_tddy_home` goes; callers use `JailedWorkspaceSandboxProvisioner::new(fs, tools_dir, host, ports)`.
  - `tddy-session-lifecycle` (`svc_host_builders/stores.rs`) builds the provisioner by default today. Its default becomes one that refuses with an error naming `with_workspace_sandbox_provisioner`, a builder that exists. `tddy-daemon` (`mount_host.rs`) installs the real one.
  - `tddy-session-split/tests/split_room_hosting_port.rs` passes an `a_tool_host` fixture (new dev edge to `tddy-actions/testing`).
- **P537**: `src/session_actions/runtime.rs`. `set_action_runtime(Arc<dyn ActionRuntime>)` beside `set_tasks_factory`, and `SessionActionsError::ActionRuntimeNotInjected` when it was skipped. Injectors: `tddy-coder/src/run.rs`, `tddy-daemon/src/runtime/integrations.rs`, `tddy-sandbox-app/src/{main,host_actions}.rs`, `tddy-tools-cli/src/main.rs`.

### 4. Other path changes

`tddy_actions_api::api::tool::*` and `tddy_actions::tool::*` become `tddy_actions_tools::*`, and `ToolHost` / `TargetBinary` become `tddy_actions_contract::*`, in: `tddy-build/api/sandbox.rs`, `tddy-coding-subagent` (1 file), `tddy-daemon-rpc` (1), `tddy-sandbox-recipes` (5), `tddy-session-lifecycle` and its `whole` parts (10), `tddy-telegram-control/whole` (1), `tddy-agent-launch` (31), `tddy-coder` (10), `tddy-sandbox-app` (5), `tddy-session-driver` (1), `tddy-integration-tests` (1).

### 5. Suites that move (they run real processes)

- `tddy-build/tests/{build_acceptance,build_tools_acceptance,example_pipeline,logging}.rs` -> `tddy-build/whole/tests/`. Tests in them that execute nothing stay.
- `tddy-daemon-sandbox/tests/action_service_acceptance.rs` -> its `whole/wiring-tests`.
- `tddy-tools/tests/session_action_jobs_acceptance.rs` -> `tddy-tools/whole/tests/`.
- `tddy-session-actions/tests/toolcall_jobs.rs` and `run_manifest_command_must_return_ok_with_invocation_record` of `session_actions_acceptance.rs` -> new `tddy-session-actions/whole/wiring-tests`.

### 6. Gates

Guard; `-Dwarnings` builds and tests of `tddy-actions` and its parts, `tddy-build`, `tddy-coding-agent-specs`, `tddy-daemon-sandbox`, `tddy-session-store`, `tddy-session-actions`; builds of the edited callers and their test targets.

## Decisions

- **`ToolRegistry` goes to a library part, not to `actions/api`** (the fork in the node map). An api holds no behaviour, and the registry validates, merges overrides and resolves closures; `tddy_rust_api` also has no `compile_data` for the YAML. The registry keeps nothing between calls and does I/O only through the port it is handed, which is what `tddy-daemon-kernel/config` is a library for. Rejected: a registry port, which every suite that loads an agent spec would then need a fake for.
- **The tool vocabulary moves with it**, because a library may not depend on an interface and the registry returns `ToolDef` and `ResolvedTool`.
- **P417 is left out: it is its own cascade.** After this node its only residue is `ProcessToolHost` in `host_coding_agents.rs`. Taking a `ToolHost` there reaches `no_coding_agents` and the fixture `builtin_coding_agents`, about 140 call sites, mostly suites of `tddy-session-lifecycle` and `tddy-daemon-rpc`. Follow-up node **n27b agent-launch-process-host**: `host_coding_agents` and `no_coding_agents` take the base `ToolHost`. No node needs P417 before then.
- **No host parameter on `DaemonSessionHost::new`** for P464: about 120 files call it. Reading the host from `HostCodingAgents::host()` was also rejected: that host adds `~/.local/bin` and drops wrapper-shim directories, so `rg` could resolve differently.
- **`LOCKED_ROWS` in `guard_test.py` is not edited.** The file and `allowlist/README.md` both say a cut deletes only the row's file, and the landed cuts (#1580, #1581) did that.
- **Contract self-review:** the four deleted files are the four rows of `Rows cut`, and P417's is untouched. Every use the four callers make of `tddy-actions` maps to an item in the Plan. The guard result is in the PR.
- **`tddy-build/tests/example_pipeline.rs` moves whole** (with `examples/pipeline`), its non-executing tests included, so the suite stays one file.
- **`service::build_json` takes `&ExecuteOptions`** in place of its separate fs and task arguments: adding runtime and host would have made ten parameters. It has no caller outside the crate.
- **`tddy-coder` injects `ProcessRuntime` itself** in `run.rs`, under P441, which stays.

## Risks

- Suites that rely on the session host's default provisioner will meet the refusal; `/green` finds them by the builder's name and installs one.
- `set_action_runtime` is a process-wide injection like `set_tasks_factory`: a program that runs session actions and skips it gets the named error at run time, not at compile time.

## TODO

- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut`
- [x] `/green`: implement per `## Plan`, guard green, scoped builds and tests quoted in the PR (checked off by the `[G]` agent)
- [ ] `/validate-changes`, then `/pr-wrap`
