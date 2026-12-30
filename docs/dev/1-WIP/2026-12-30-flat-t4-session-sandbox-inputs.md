# flat-t4 n47: the exec plan in the runner's api, its relay injected (#flat-t4 47)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- `tddy-sandbox-runner`'s existing `:api` gains the exec plan: the values a launcher writes and the runner reads.
- `tddy-agent-launch` and `tddy-session-lifecycle` name that `:api` and no longer the runner.
- `tddy-session-lifecycle` stops installing the runner's host relay. Programs and jailed suites install it.
- No behaviour changes in any program. The exec plan's JSON stays the same.

## Rows cut

| Row | Edge |
|---|---|
| P23 | `tddy-agent-launch` -> `tddy-sandbox-runner` |
| P300 | `tddy-session-lifecycle` -> `tddy-sandbox-runner` |

Left out, for follow-up node **n47b sandbox-recipes-port** (see _Decisions_):

| Row | Edge | Why |
|---|---|---|
| P22 | `tddy-agent-launch` -> `tddy-sandbox-recipes` | its one use, `persistent_home_on` with `HomeError`, creates and moves directories; it needs the port |
| P160 | `tddy-daemon-sandbox` -> `tddy-sandbox-recipes` | needs a new api, a port, and four suites moved to wiring: a PR of its own |

## Boundaries

- Classes: `tddy-sandbox-runner`, `tddy-agent-launch` and `tddy-session-lifecycle` are deep modules; `tddy-daemon` and
  `tddy-sandbox-app` are wiring; the `whole/jail-tests` and `whole/wiring-tests` parts are tests-only wiring.
- New edges: both callers -> `//packages/tddy-sandbox-runner/api`; `tddy-session-lifecycle` ->
  `//packages/tddy-service-interface`, an interface. It adds no edge from a deep module to the implementation of
  another, and no allowlist row. No package, part or class changes.
- Not touched: how the runner runs a plan, the relay, the `HostRelay` slot in `tddy-daemon-sandbox`, the other installs
  of `default_agent_tool_sockets`, `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, and the SSH/Coder protocol.
- Size (production lines, `lines.py`): `tddy-sandbox-runner` 2,716 and its api 258; `tddy-agent-launch` 36,040 and
  `tddy-session-lifecycle` 19,876, both over the limit before this node and not grown by it. Treatment: none.

## Prerequisites

- [oversized-file: runner](../../../packages/tddy-sandbox-runner/docs/code-issues/oversized-file-runner.md): one type path
  changes.
- [complexity: launch_jailed](../../../packages/tddy-agent-launch/docs/code-issues/complexity-jail-launch-launch-jailed.md):
  only the file's imports change.

Both are unclaimed, and neither measurement moves.

## Placement

**Streak:** `#flat-t4`, node 47
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/session-sandbox-inputs`
**Why standalone:** it needs no other node.

## Dependencies

No PR has to land first. Overlap with open PRs; whoever lands second rebases:

| PR | Shared files |
|---|---|
| #1615 (n40, ready) | `tddy-agent-launch`: `BUILD.bazel`, `src/launch_ports.rs`; `tddy-session-lifecycle/BUILD.bazel`; `Cargo.lock` |
| #1617 (n49, draft; planned edits) | `launch_ports.rs`, `jail_launch.rs`, `tab_jail_launch.rs`, `local_exec_tools.rs`; the manifests of both callers; the fixtures of `tddy-session-lifecycle/whole/jail-tests`, where it adds an install beside this node's |
| #1618 (n55, draft; planned edits) | `svc_host_builders/stores.rs`, `tddy-sandbox-app/src/agent_spec.rs`, the manifests |
| #1620 (n52, draft; planned edits) | `launch_ports.rs`, the manifests |

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the two row files, so `guard_test` fails on exactly those edges until `/green`
cuts them. No stub code. Do not merge before `/green`.

## Green wave

**Wave:** 1. **Greenable independently:** yes. **Blocks:** n47b, which edits the same fixtures. n66 is listed as needing
n47, but neither of its rows names the runner.

## Plan

### 1. `tddy-sandbox-runner/api/exec_plan.rs` (new; `serde` joins the api's `crates`)

Moved from `src/exec_plan.rs` with their derives, serde attributes and field docs, and exported from `api/mod.rs`:

```rust
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExecPlan {
    pub argv: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub files: Vec<ExecPlanFile>,
    pub egress_shim: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExecPlanFile {
    pub path: PathBuf,
    pub contents: Vec<u8>,
}
```

### 2. `tddy-sandbox-runner/src`

- `exec_plan.rs`: the three methods touch the disk, so they stay, as private functions with the same bodies. Only
  `spawn_exec_plan_pty`, `run_exec_plan` and the module's own tests call them:

```rust
fn child_env(plan: &ExecPlan, fs: &dyn Fs, jail_env: &BTreeMap<String, String>, shim_port: u16) -> BTreeMap<String, String>
fn write_files(plan: &ExecPlan) -> Result<()>
fn read_plan(path: &Path) -> Result<ExecPlan>
```

- `runner.rs`: `run_sandbox_runner_inner` takes `Option<crate::api::ExecPlan>`.
- `lib.rs` exports `run_exec_plan` alone from the module. The root names `ExecPlan` and `ExecPlanFile` go.

### 3. The callers

`api` below is `tddy_sandbox_runner_api::api`.

| Caller | Item | Becomes |
|---|---|---|
| `tddy-agent-launch` `src/jail_launch.rs` | `EgressGuard`, `ExecPlan`, `ExecPlanFile`, one doc link | `api` |
| `src/tab_jail_launch.rs` | `EgressGuard`, `ExecPlan` | `api` |
| `src/tab_jail_agent.rs` and its `tests.rs` | `ExecPlan` | `api` |
| `src/launch_ports.rs` | `HostRpcHandler` | `api` |
| `tddy-session-lifecycle` `svc_host_builders.rs`, `svc_agent_host_ports.rs`, `daemon_rpc_handler.rs` | `HostRpcHandler` | `api` |
| `svc_agent_host_ports.rs`, `local_exec_tools.rs`, `local_exec_tools/local_exec_tool_dispatch.rs`, `local_exec_tools_user_shell_unit_tests.rs` | `ExecuteToolResponse` | `tddy_service_interface::proto::exec_tools` |
| `svc_host_builders/stores.rs` | `RunnerHostRelay` | removed, step 4 |
| `tests/cursor_cli_from_spec_acceptance.rs` (its macOS module) | `ExecPlan` | `api` |
| `whole/jail-tests/tests/claude_cli_jail_from_spec_acceptance.rs` | `ExecPlan` | `tddy_sandbox_runner::api` |
| `tddy-sandbox-app` `src/agent_spec.rs`, `src/spawn.rs`, `tests/agent_from_spec_acceptance.rs` | `ExecPlan`, `ExecPlanFile` | `tddy_sandbox_runner::api` |

Two comments name `tddy_sandbox_runner::ExecPlan`, in `tddy-sandbox-fixtures/src/lib.rs` and the runner's
`whole/src/main.rs`; they are corrected.

### 4. The relay

`default_agent_tool_sockets` drops its `install_host_relay(RunnerHostRelay)`. The daemon already installs the same relay
in `BuildContext::new`, before it builds the session host, and the first install stands. So the removed line did
nothing in production.

The suites that start a real jail relied on it. Each already calls `install_platform_sandbox_backend`, and gains this
beside it:

```rust
let _ = tddy_daemon_sandbox::install_host_relay(Arc::new(tddy_sandbox_runner::RunnerHostRelay));
```

| Part | Files |
|---|---|
| `tddy-session-lifecycle/whole/jail-tests/tests` (10) | `claude_jail_support/mod.rs`, `sandboxed_claude_support/mod.rs`, `project_home_main_in_a_sandbox_acceptance.rs`, `sandbox_behavior_acceptance.rs`, `sandbox_shell_tab_jail_linux.rs`, `sandboxed_cli_harness_acceptance.rs`, `sandboxed_codebase_lifecycle_acceptance.rs`, `sandboxed_codebase_placement_acceptance.rs`, `sandboxed_cursor_cli_acceptance.rs`, `sandboxed_session_lifecycle_acceptance.rs` |
| `tddy-daemon-rpc/whole/wiring-tests/tests` (4) | `sandboxed_codebase_lifecycle_exec_tool_acceptance.rs`, `sandboxed_codebase_placement_exec_tool_acceptance.rs`, `sandboxed_codebase_seatbelt_acceptance.rs`, `workspace_tool_sandbox_seatbelt_acceptance.rs` |

Both parts already depend on the runner. `in_jail_conversation_acceptance` installs its own relay. No suite moves.

### 5. Manifests and docs

- `BUILD.bazel` of both callers: `//packages/tddy-sandbox-runner` becomes `//packages/tddy-sandbox-runner/api`;
  `tddy-session-lifecycle` gains `//packages/tddy-service-interface`, in `Cargo.toml` and `Cargo.lock` too. Both keep
  `tddy-sandbox-runner` in `Cargo.toml`, because an api has no Cargo package.
- `crates.json`, the root `BUILD.bazel` and `bazel/acceptance/` do not change.
- At wrap: `tddy-sandbox/docs/architecture.md` (the `--exec-plan` section names the old paths),
  `tddy-sandbox-runner/docs/architecture.md`, and the README of `jail-tests` (it installs the relay too).

## Decisions

- **The node is split.** The runner half is path changes and one install. The recipes half is a new api, a port and
  moved suites. They share only `jail_launch.rs`, a manifest and the install sites.
- **The fork, for the recipes: an api and an installed port** (n47b). `tddy-sandbox-recipes/api` holds the request and
  grant values, `HomeError` and a `SandboxRecipes` trait. `tddy-daemon-sandbox` gets an install slot for it beside
  `SandboxBackend`, as its `docs/architecture.md` already records. Rejected:
  - Folding the crate into `tddy-daemon-sandbox`: n11 (#1550) rejected it, because it deletes a crate and grows a deep module.
  - Making it a library: it runs `otool` and depends on two interfaces, which a library may not.
  - Moving `jail_home` to `tddy-daemon-sandbox` now, to cut P22 alone: it would only widen P14.
- **n47b also has these suites**, which lower a jail with the real recipes from a deep module:
  `tddy-daemon-sandbox/tests/workspace_tool_sandbox_plan_unit.rs`, the two tests in `sandbox_plan_builder.rs`,
  `tddy-agent-launch/src/tab_jail_agent/tests.rs` and `tests/per_user_tab_jail_resolve.rs`. Its programs are
  `tddy-daemon`, `tddy-sandbox-app` and `tddy-tools-cli`.
- **`ExecPlan`'s methods do not go to the api.** They read secret files, unlink them and write files.
- **`ExecuteToolResponse` comes from its owner,** not from `tddy-service`'s re-export. The `ExecuteToolRequest` imports
  beside it are P302, which n79 cuts.
- **A host that nobody gave a relay now says so.** A jailed start on it fails with the existing `NoHostRelay`. Only a
  test can build such a host.
- **Existing gap, not fixed here:** the macOS module of `cursor_cli_from_spec_acceptance.rs` starts a real jail but
  installs no sandbox backend, so its four tests should fail with `NoSandboxBackend`. No CI job builds it. It belongs in
  `whole/jail-tests`.
- **Contract self-review:** every `tddy_sandbox_runner` use in both crates, tests included, was listed by grep, and each
  is in step 3. The api gains two structs and no function. Every suite that installs a sandbox backend and builds a
  session host is in step 4. Neither row cascades.

## TODO

- [x] Create changeset
- [ ] Contract commit: delete `P23` and `P300`
- [ ] `/green`: implement `## Plan`; guard green; scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
