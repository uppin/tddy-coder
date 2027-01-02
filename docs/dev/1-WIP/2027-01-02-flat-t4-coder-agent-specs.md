# flat-t4 n54e: a coder run is handed what reads its coding-agent files (#flat-t4 54e)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- The binary hands a run what loads the coding-agent tool files and renders an agent's launch from them. The coder says which
  agents it offers, which transport it takes and what it refuses, and builds the backend.
- `tddy-coder` stops naming `tddy-coding-agent-specs`, its tests included. It keeps the `api/`.
- A run behaves as before: the same agents, commands, environments, questions and refusal texts.

## Rows cut

| Row | From | To |
|---|---|---|
| P76 | `tddy-coder` | `tddy-coding-agent-specs` |

Left after it: `P77` (core, n54h, last), and `T37` (the spawning change).

## Every use, on `a18e15149`

Under `packages/tddy-coder`:

| Place | Use | After |
|---|---|---|
| `src/headless_from_spec.rs:14-17` | `load_agent_registry`, `coding_agent_spec_of`, `AgentEnvBase`, `SpecHeadlessRenderer`, `routed_agent`, `CodingAgentSpec` | § 2, `AgentFiles::headless` |
| `src/acp_from_spec.rs:14-16` | the first three, `acp_command`, `package_runner` | § 2, `AgentFiles::acp` |
| `src/spec_backend_build.rs:18` | `CodingAgentRegistry::load`, `routed_agent` | § 2, `AgentFiles::load`; the launch carries its `RoutedAgent` |
| `src/agent_registry_cli.rs:10` | `&CodingAgentRegistry` in four signatures, `builtin_cached()` in four functions | § 3, `&dyn CodingAgents` or `&dyn DeclaredAgents` |
| `src/run.rs:188-191` | `CodingAgentRegistry::load`, `sole_session_type_launching(LaunchKind::TddyCoder)` | § 3, `tddy_coder_session_type()` |
| `src/run.rs:3178`, `:3196` | `builtin_cached()` | § 3, `agents.builtin()` |
| six suites of `tests/` | the real agent files, in two of them only through the coder's functions | the suites move (M1 to M6) |
| `src/run.rs:2510`, `:2579`, two unit tests | the real agent files, through `create_workflow_backend` | the tests move (M7) |

Outside the crate: `tddy-daemon/src/runtime/mount_host/open_shared.rs:20` calls `reserved_agent_ids` with a
`&CodingAgentRegistry`, which coerces (Rust 1.94.1), so it does not change. `tddy-integration-tests/tests/common/mod.rs:597`, `:656` call
`headless_backend_from_spec`.

## Boundaries

- No flag, file on disk, RPC or text changes.
- `CodingAgents` does not change: #1717 adds a method to it, and `tddy-session-agents` implements it in a test.
- The edge from `tddy-coder` to `tddy-core` stays. `SpecBackend`, `SpecHeadlessBackend`, `SpecAcpBackend` and `AcpHooksAdapters` are P77's.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`.
- No crate, part, external dependency or allowlist row is added.

Size (`lines.py`, production / tests; "after" is an estimate):

| Package | Before | After, about |
|---|---|---|
| `tddy-coder` | 6,841 / 6,270 | 6,790 / 4,150 |
| `tddy-coder-cli` | 620 / 5,677 | 635 / 7,830 |
| `tddy-coding-agent-specs` | 2,450 / 6,101 | 2,580 / 6,180 |
| `tddy-coding-agent-specs:api` | 1,094 / 62 | 1,150 / 62 |

## Placement

**Streak:** `#flat-t4`, node 54e
**Unit:** standalone, one PR
**Base:** `master`, on the head of #1726 (`a18e15149`), which has not landed: until it does, this PR shows its commits too
**Branch:** `feature/flat-t4/coder-agent-specs`

## Dependencies

**Build after #1726 lands.** It gave `tddy-coder-cli` the `wire_git` / `wire_engines` pair this extends, and moved suites into the
same test directory. If its head changes before it lands, rebase this branch on the new one.

| PR | Overlap |
|---|---|
| #1717 (n84a), and #1718 on it | No API needed. Same lines or neighbours in `run.rs:188-191`, `api/mod.rs`, `src/lib.rs`, `src/registry.rs` and `docs/coding-agent-specs.md`. Any order; the second resolves them by hand: `LaunchKind` is then at `api::session_type` |
| #1706 | `open_shared.rs`, which this does not edit |
| #1687, #1705, #1707, #1708, #1720, #1724, #1728, #1729 | No shared source; `Cargo.lock` at most |

Later: `P77` (n54h) edits the same five files of `tddy-coder/src`.

## Green wave

One builder, no engine state needed between steps: § 1 and § 2 first, which leave the tree building; then § 3 with the moves.

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P76.json` is deleted.
- [x] `//tools/flat-dependencies:all` with the file deleted: `guard_test` fails on exactly this edge (1 of its 65 tests); the other three targets pass.
- No stubs are pushed.

## Plan

### 1. The port, in `tddy-coding-agent-specs/api/agent_files.rs`

`pub mod agent_files;` in `api/mod.rs`. Callers name `tddy_coding_agent_specs_api::api::agent_files::…`; the crate root gets no re-export.

```rust
/// Why a host's agent files do not give what was asked. Carries the implementation's error and its sources.
pub type AgentFilesError = Box<dyn std::error::Error + Send + Sync>;

/// The coding agents and the session types one set of tool files declares.
pub trait DeclaredAgents: CodingAgents {
    /// What the tool file of agent `id` says it is.
    fn summary_of(&self, id: &str) -> Option<&str>;
    /// The one session type declared with the `tddy_coder` launch. `None`: none is, or several are.
    fn tddy_coder_session_type(&self) -> Option<&str>;
}

/// A headless agent as this host resolved it.
pub struct HeadlessLaunch {
    pub spec: CodingAgentSpec,
    pub renderer: Arc<dyn HeadlessRenderer>,
    pub protocol: HeadlessProtocol,
    pub listing: Option<HeadlessModelListing>,
    pub routed: RoutedAgent,
}

/// An agent's ACP launch as this host resolved it.
pub struct AcpLaunch {
    pub command: AcpAgentCommand,
    /// The hooks adapter the spec names. Whether this build has it is the caller's to check.
    pub hooks_adapter: Option<String>,
    /// The agent's resolved deps, by tool id.
    pub deps: BTreeMap<String, PathBuf>,
    pub routed: RoutedAgent,
}

/// Loads coding-agent tool files, and renders an agent's launch from them.
pub trait AgentFiles: Send + Sync {
    /// The built-in agents, without a host's overrides.
    fn builtin(&self) -> &dyn DeclaredAgents;
    /// The built-in agents with `tools_dir` (`<tddyhome>/tools`) applied.
    fn load(&self, fs: &dyn Fs, tools_dir: &Path) -> Result<Box<dyn DeclaredAgents>, AgentFilesError>;
    fn headless(&self, fs: &Arc<dyn Fs>, tools_dir: &Path, agent: &str, host: &dyn ToolHost)
        -> Result<HeadlessLaunch, AgentFilesError>;
    fn acp(&self, fs: &dyn Fs, tools_dir: &Path, agent: &str, host: &dyn ToolHost)
        -> Result<AcpLaunch, AgentFilesError>;
}
```

`Fs` is `tddy_fs_contract`'s, `ToolHost` is `tddy_actions_contract`'s, the other types are `tddy_agent_backend_api`'s (`adapters`, `acp`,
`provider_route`). `api/BUILD.bazel` gains `//packages/tddy-actions/contract:tddy-actions-contract` and
`//packages/tddy-fs/contract:tddy-fs-contract`, both contracts.

### 2. The implementation, in `tddy-coding-agent-specs/src`

`registry.rs`: `impl DeclaredAgents for CodingAgentRegistry`, over `tools().get(id)` and
`sole_session_type_launching(LaunchKind::TddyCoder)`.

New `agent_files.rs`, `pub mod` in `lib.rs`:

```rust
/// [`AgentFiles`] over the embedded specs and the tool files of a host.
pub struct SpecAgentFiles {
    stream_adapters: Arc<dyn StreamAdapterRegistry>,
    launch_adapters: Arc<dyn LaunchAdapterRegistry>,
}

impl SpecAgentFiles {
    pub fn new(stream_adapters: Arc<dyn StreamAdapterRegistry>, launch_adapters: Arc<dyn LaunchAdapterRegistry>) -> Self;
}

#[derive(Debug, thiserror::Error)]
enum AgentFilesRefusal {
    #[error("the coding agent registry")]
    Registry(#[source] ToolError),
    #[error("no `{0}` tool is declared")]
    Undeclared(String),
    #[error("`{0}` resolved to no tool")]
    Unresolved(String),
}
```

- `builtin` is `CodingAgentRegistry::builtin_cached()`: still parsed once, on first use.
- `load` is `CodingAgentRegistry::load`, its `RegistryError` boxed as it is.
- `headless` is the body of `renderer_and_spec_for`, then `protocol()`, then `model_listing()?`, in that order.
- `acp` is the body of `acp_launch` down to `command.env`, then the adapter's name and the deps. The environment of the process is read here,
  at each launch, as today.
- The three texts above are the `anyhow` texts of today. Every other error goes through `?` unchanged.

### 3. The coder

`RunEngines` gains one field, `pub agent_files: Arc<dyn AgentFiles>`. `RunPorts` (private, in `run.rs`) gains
`agents: &'a Arc<dyn AgentFiles>`, and `BackendPorts` gains `pub agents: Arc<dyn AgentFiles>`.

| Function | Change |
|---|---|
| `headless_backend_from_spec` | first parameter `agents: &dyn AgentFiles`; curates the models and builds `SpecHeadlessBackend` from the launch. `renderer_and_spec_for` goes |
| `acp_launch` | goes. `spec_backend_for` calls `agents.acp(..)`, then looks `hooks_adapter` up in `AcpHooksAdapters::builtin()`, with today's refusal |
| `spec_backend_for`, `build_spec_backend` | first parameter `agents: &dyn AgentFiles` (seven parameters, the limit) |
| `create_workflow_backend` | reads `ports.agents`; its signature stays |
| `backend_agent_ids`, `reserved_agent_ids`, `backend_default_models` | take `&dyn CodingAgents` |
| `backend_selection_question_from` | takes `&dyn DeclaredAgents`; `summary_of` replaces `tools().get(..).summary` |
| `builtin_backend_selection_question` | goes; its three callers pass `agents.builtin()` to `backend_selection_question_from` |
| `agent_and_default_model`, `preselected_index_for_agent` | first parameter `agents: &dyn CodingAgents` |
| `default_model_for_agent` | `fn default_model_for_agent<'a>(agents: &'a dyn CodingAgents, agent: &str) -> &'a str` |
| `declared_tool_session_type`, `resolve_agent_for_single_goal_plain`, `resolve_agent_for_full_workflow_plain`, `create_backend_for_args`, `run_acp_agent`, `run_full_workflow_plain`, `build_goal_context` | take the port; none has more than seven parameters after it |
| `run_plan_bootstrap_in_session_dir`, `run_plan_refinement` | have seven parameters today: `git` and `fs` become one `RunPorts`, which also carries the port |

A boxed error becomes an `anyhow` one with `anyhow::anyhow!(error)`, which keeps the sources. So `{e}` and `{e:#}` print what they print today.
`spec_backend_for` keeps its own `.context("the coding agent registry")`, and `declared_tool_session_type` its own sentence.
Every function that reads the built-in agents today still reads the built-in ones and not the host's.

`tddy-coder-cli/src/engines.rs`, for `tddy-coder` and `tddy-demo`; `wire_engines` calls it, so neither `main.rs` changes:

```rust
/// What reads the coding-agent files of a run of this binary.
pub fn wire_agent_files() -> Arc<dyn AgentFiles>
```

It is `SpecAgentFiles::new` over `tddy_core::adapters::{AdapterRegistry, LaunchAdapters}::builtin()`. The registries are built once per process and not
once per launch; they hold no state.

### Moves

Code moves, listed so that they work by engine or by hand:

| # | What | From | To | Tests | Engine |
|---|---|---|---|---|---|
| M1 | `spec_backend_build.rs`, whole | `tddy-coder/tests` | `tddy-coder-cli/tests` | 6 | yes |
| M2 | `agent_registry_cli_acceptance.rs`, whole | same | same | 4 | yes |
| M3 | `acp_backends_from_spec_acceptance.rs`, whole | same | same | 2 | yes |
| M4 | `claude_headless_from_spec_acceptance.rs`, whole | same | same | 3 | yes |
| M5 | `headless_cursor_codex_from_spec_acceptance.rs`, whole | same | same | 3 | yes |
| M6 | `spec_headless_backend.rs`, whole | same | same | 12 | yes |
| M7 | `an_agent_that_is_neither_a_backend_nor_a_resolved_def_is_refused`, `the_default_claude_backend_is_still_selectable_by_name`, and the struct `AHostWithStubAgentTools` with its impls | `tddy-coder/src/run.rs`, `create_workflow_backend_specialized_agent_tests` | `tddy-coder-cli/tests/spec_backend_build.rs` | 2 | no: items across crates |
| M8 | the bodies of `renderer_and_spec_for` and `acp_launch` | `tddy-coder/src/{headless,acp}_from_spec.rs` | `tddy-coding-agent-specs/src/agent_files.rs` | - | no: items across crates |

```json
{"op":"move_test_binary_to_crate","anchor":{"kind":"symbol","file":"packages/tddy-coder/tests/spec_backend_build.rs","path":"spec_backend_build"},"to":"packages/tddy-coder-cli"}
{"op":"move_test_binary_to_crate","anchor":{"kind":"symbol","file":"packages/tddy-coder/tests/agent_registry_cli_acceptance.rs","path":"agent_registry_cli_acceptance"},"to":"packages/tddy-coder-cli"}
{"op":"move_test_binary_to_crate","anchor":{"kind":"symbol","file":"packages/tddy-coder/tests/acp_backends_from_spec_acceptance.rs","path":"acp_backends_from_spec_acceptance"},"to":"packages/tddy-coder-cli"}
{"op":"move_test_binary_to_crate","anchor":{"kind":"symbol","file":"packages/tddy-coder/tests/claude_headless_from_spec_acceptance.rs","path":"claude_headless_from_spec_acceptance"},"to":"packages/tddy-coder-cli"}
{"op":"move_test_binary_to_crate","anchor":{"kind":"symbol","file":"packages/tddy-coder/tests/headless_cursor_codex_from_spec_acceptance.rs","path":"headless_cursor_codex_from_spec_acceptance"},"to":"packages/tddy-coder-cli"}
{"op":"move_test_binary_to_crate","anchor":{"kind":"symbol","file":"packages/tddy-coder/tests/spec_headless_backend.rs","path":"spec_headless_backend"},"to":"packages/tddy-coder-cli"}
```

"Yes" is from reading, the lines were not checked with the engine. The refusal met in #1726 is for one `use tddy_coder::{a::X, b::Y}` over several
modules; each of these files has one `use` per module of `tddy_coder`, and none has a `mod common;`. **Move them before § 3**, while
they still compile unchanged; `tddy-coder-cli` needs its manifest lines of § 5 first.

### 4. Tests

- The 32 moved tests keep their names and assertions. Each call of a changed function gains `&*tddy_coder_cli::wire_agent_files()`.
- M7 needs a `SpecializedBackendFactory` and never calls it: a double that panics, in the destination.
- The three tests that stay in `create_workflow_backend_specialized_agent_tests` build from a resolved def, before any agent file is read. They get a
  double of `AgentFiles` whose methods panic, which also pins that order.
- `tddy-integration-tests/tests/common/mod.rs`: the two calls pass a `SpecAgentFiles`. The package has the three crates it needs.
- The header of `tddy-coder-cli/tests/specialized_agent_backend_acceptance.rs` says that the refusal of an unknown name is tested in `run.rs`: name the new file.
- **Write first, on today's code, and see it pass**: `the_refusals_of_an_agents_files_keep_their_words`, in `spec_headless_backend.rs`. It compares `{e:#}` whole for a tool
  file that does not parse, through `headless_backend_from_spec` and through `build_spec_backend` (one names the registry from the load of the tools, the other from the
  load of the agents), and for an agent that is not declared, through `headless_backend_from_spec`. No test reads these today.
- New, in `tddy-coding-agent-specs/tests/agent_files.rs`: two tools with the `tddy_coder` launch give `tddy_coder_session_type()` `None`; an ACP launch names its hooks adapter.

### 5. Manifests and docs

| Package | Change |
|---|---|
| `tddy-coder` | `//packages/tddy-coding-agent-specs` becomes `/api:api`; `//packages/tddy-actions/tools` goes, and its line in `Cargo.toml`; `test_bins` goes (only M3 uses `tddy-acp-stub`). `Cargo.toml` keeps `tddy-coding-agent-specs`, with the comment the other `:api` edges have |
| `tddy-coder-cli` | dep `tddy-coding-agent-specs`; dev dep `tddy-actions/contract`; `tddy-acp-stub` joins `test_bins` |
| `tddy-coding-agent-specs/api` | the two contracts of § 1 |

`Cargo.lock` follows. Docs at the wrap: `tddy-coding-agent-specs/docs/coding-agent-specs.md`, `tddy-agent-backend/docs/architecture.md` (who builds the backends), the P76 item of
`docs/dev/todo/2026-12-31-flat-t4-coder-rows-left.md`, `code-issues/oversized-file-run.md`.

### 6. Checks for the builder

- `bazel test` on `:all` of `tddy-coder`, `tddy-coder-cli`, `tddy-demo`, `tddy-coding-agent-specs`, its `api` and `whole/wiring-tests`, `tddy-integration-tests`, and
  `//tools/flat-dependencies:all`.
- Compile `//packages/tddy-daemon:tddy-daemon` (the coercion in `open_shared.rs`) and `//packages/tddy-livekit-compat-tests:all`.
- Test names before and after, and each moved test in the Bazel output. `scripts/run-ci-script-checks.sh` before every push.
- `grep -rn 'tddy_coding_agent_specs::' packages/tddy-coder/{src,tests}` finds nothing.

Files: about 30.

## Decisions

- **The port is the specs crate's, and so is what implements it.** Loading, resolving and rendering are its behaviour. Alternative: a port in `tddy-coder`, implemented in `tddy-coder-cli`,
  as `SpecializedBackendFactory` is. That puts the rendering in a wiring crate, which may hold none.
- **The coder still builds the backends.** Which transport, which refusal and the curated models are its decisions. Moving `spec_backend_build` whole to the binary would be less code, and would move them too.
- **The registries of adapters are given by the binary.** The specs crate may not name `tddy-agent-backend`, and the coder then names two fewer types of `tddy-core` (P77).
- **`tddy_coder_session_type()` and not `sole_session_type_launching(LaunchKind)`.** `LaunchKind` reaches the `api/` only with #1717, and this does not wait for it.
- **Errors cross the port boxed.** `anyhow` is no dependency of the specs crate, and its error enums stay out of the `api/`. The texts and the chain of sources stay.
- **One more field in `RunEngines`**, not in `SpecializedAgentPorts`: both binaries build the first in one place, the second twice.
- **Places where the seam could change what is seen**, all kept as they are: the context words of a registry that does not load; the order of the refusals of an ACP launch
  (command, environment, then the hooks adapter); built-in and not host agents in the menus and default models.
- **Suites that run the real agent files move to the wiring**, as #1726 did, rather than being rewritten on doubles.
- **Self-review of the contract:** one row, one edge, no cascade: every name the crate takes from the implementation has an end in the tables above. Signatures were written by reading the code and were not compiled.
