# flat-t4 n61: a host opens its model loops through a port (#flat-t4 61)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- `tddy-session-agents` stops naming `tddy-discovery`: it names the interface, and opens a model loop through a new port,
  `ModelLoops`. The program that builds a host installs the implementation.
- `tddy-discovery` stops naming the facade `tddy-core`: it names the owner of each item.
- `tddy-tools` is **not** in this node (P374, see _Decisions_).
- No behaviour of the daemon changes, and no RPC.

## Rows cut

| Row | From | To |
|---|---|---|
| P172 | `tddy-discovery` | `tddy-core` |
| P262 | `tddy-session-agents` | `tddy-discovery` |

## How large it is

By grep on `20d785b36`:

- P172: 22 lines in 8 files of `src/` and one example. Each is an import path. No test of the crate names `tddy_core`.
- P262: 21 files of `tddy-session-agents` name `tddy_discovery` (14 in `src/`, 7 in `tests/`). All but five names are in the
  interface already, at the same path below `api`:

| Name | Files | What becomes of it |
|---|---|---|
| `SpecializedSubagentSession::new`, `syncing_worktree_through` | 1, in two places | the port |
| `refuse_blank_system_prompt` | 2 | moves to the interface |
| `resolve_agent_defs` | 2 | `DirectoryAgentDefs.resolve_defs_on`, in the interface |
| `load_harness_profiles_on` | 1 | `DirectoryHarnessProfiles::profiles_in`, in the interface |

  The fifth is `tddy_discovery::roster::conversation`, in a comment of `service.rs`.
- `DaemonSessionHost::new` is called in about 140 files. **Its signature does not change, and four files that build a host do**: the
  daemon's `mount_host.rs` is a fifth. They are the suites that open a conversation with a model agent:

| Suite | Package |
|---|---|
| `tests/session_agent_conversation_acceptance.rs` | `tddy-daemon-rpc` |
| `tests/coding_subagent_acceptance.rs` (`cancelling_the_turn_of_a_model_agent_closes_its_conversation_as_before`) | `tddy-daemon-rpc` |
| `tests/in_jail_conversation_acceptance.rs` | `tddy-daemon-rpc/whole/wiring-tests` |
| `tests/session_agent_remote_acceptance.rs` (two hosts; needs LiveKit) | `tddy-daemon` |

- `AgentRoster` is built in 3 files, and the compiler names them: `handler_state.rs`, `clone_host_precheck_tests.rs` and
  `tddy-session-split/tests/split_room_hosting_port.rs`.
- **A compile-only implementer can do it.** What the compiler does not show is the table of suites: a host in one of them without the
  port refuses the open by name.

## Boundaries

- Classes touched: `tddy-discovery/api` (interface); `tddy-discovery`, `tddy-session-agents`, `tddy-session-lifecycle` (deep modules);
  `tddy-daemon` (wiring). Tests only: `tddy-session-split`, `tddy-daemon-rpc` and its wiring part.
- Edges gained, all to libraries, contracts or interfaces:
  - `tddy-session-agents` → `tddy-discovery/api`, in place of `tddy-discovery`.
  - `tddy-discovery` → `tddy-agent-backend/api`, `tddy-agent-backend/spawn-env`, `tddy-changeset/format`, `tddy-session-store/api`,
    `tddy-workflow`, in place of `tddy-core`.
- No new package, no external crate new to the workspace, no new allowlist row.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto.
- Size (`lines.py`, production / tests; "after" is an estimate):

| Package | Now | After, about |
|---|---|---|
| `tddy-discovery` | 4,475 / 8,600 | 4,475 / 8,600 |
| `tddy-discovery:api` | 1,958 / 486 | 2,000 / 486 |
| `tddy-session-agents` | 7,158 / 3,114 | 7,170 / 3,150 |
| `tddy-session-lifecycle` | 20,508 / 39,308 (over the limit) | 20,525 / 39,308 |

`tddy-session-lifecycle` is over the limit already and gains one builder and one field. Its treatment is the split order of the guide.

## Placement

**Streak:** `#flat-t4`, node 61
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/discovery-callers`
**Why standalone:** its need, n26 (`tddy-usage/api`), is on `master`; `ConversationRecord` is named from there today.

## Dependencies

It needs no open PR to compile. It should start after #1651, which edits the same host files:

| PR | Files expected to overlap |
|---|---|
| #1651 (n43, in progress) | `handler_state.rs`, `svc_host_groups.rs`, `svc_host_builders.rs`; `tddy-daemon/src/runtime/mount_host.rs`; `tddy-daemon/tests/session_agent_remote_acceptance.rs`; `tddy-daemon-rpc/whole/wiring-tests/BUILD.bazel`; `Cargo.lock` |
| #1655 (n37b), #1661 (n34c), #1664 (n64b), planned | `handler_state.rs`, `svc_host_groups.rs`, `mount_host.rs`: each adds or replaces a line beside this one. #1664 also edits `session_agent_remote_acceptance.rs` |
| #1663 (n47c, in progress) | `Cargo.lock` |
| #1665 (n44, planned) | `handler_state.rs`, one line; `Cargo.lock` |

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P172.json` and `P262.json` are deleted. `guard_test` was run and fails on exactly those edges.
- No stubs are pushed.

## Green wave

After #1651. One lane. It can run beside n44 if the second to land rebases `handler_state.rs`.

## Plan

### 1. `tddy-discovery` names the owners (P172)

| Named today | Owner |
|---|---|
| `tddy_core::backend::{CodingBackend, InvokeRequest, InvokeResponse, RemoteToolEnv, ProgressSink, AgentOutputSink}` | `tddy_agent_backend_api::api::backend` |
| `tddy_core::BackendError` | `tddy_session_store_api::api::error` |
| `tddy_core::ProgressEvent` | `tddy_workflow` |
| `tddy_core::changeset::{DiscoveryData, RelevantCode}` | `tddy_changeset_format::changeset` |
| `tddy_core::session_agent::AgentId` | `tddy_changeset_format::session_agent` |
| `tddy_core::spawn_env::env_non_empty` | `tddy_agent_backend_spawn_env` |

Files: `backend.rs`, `discovery.rs`, `tools.rs`, `subagent_runtime.rs`, `roster/{registry,roster_seed,seed,stream}.rs`,
`examples/discover.rs`. The types are the same ones, so no caller of the crate changes.

### 2. The port

`tddy-discovery/api/subagent/model_loop.rs`:

```rust
/// What one conversation with a model agent is opened with.
pub struct ModelLoop {
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
    pub max_turns: u32,
    pub access: CodebaseAccess,
    pub system_prompt: Option<String>,
    pub tools: Vec<SubagentTool>,
    /// Where a turn asks for the caller's files before it runs; `None` syncs nothing.
    pub worktree_sync: Option<Arc<dyn WorktreeSyncPort>>,
}

/// Opens the turn loop that runs a model agent's conversation.
pub trait ModelLoops: Send + Sync {
    fn open(&self, conversation: ModelLoop) -> Box<dyn SubagentSession>;
}
```

- The fields are the arguments of `SpecializedSubagentSession::new`, and the port `syncing_worktree_through` takes.
- `api_key` is a credential: the struct derives no `Debug`.
- `pub fn refuse_blank_system_prompt(prompt: Option<&str>) -> Result<(), SubagentError>` moves from `src/subagent.rs` to
  `api/subagent.rs`, unchanged. `src/subagent.rs` takes it from there, as it does its other names, so `tddy-tools` does not change.
- `impl DirectoryHarnessProfiles { pub fn profiles_in(&self, fs: &dyn Fs, dir: &Path) -> Vec<HarnessProfile> }`: the private
  `directory_harness_profiles` that is there. `load_harness_profiles_on` calls it, and loses its `expect`.

The implementation, in `tddy-discovery/src/subagent/model_loops.rs`:

```rust
/// Each conversation a [`SpecializedSubagentSession`] of its own.
pub struct SpecializedModelLoops;
```

### 3. The roster and the host

- `AgentRoster` gains `pub model_loops: Option<Arc<dyn ModelLoops>>`, beside `conversation_worktrees`, and a private `model_loops()` that
  refuses in the same form: `FAILED_PRECONDITION`, "this host has no model loops installed, so a conversation with a model agent
  cannot be opened".
- `open_local_agent_session` asks for it after the agent's def is found and before the conversation's worktree is cut, so a refused
  open leaves nothing behind. `open_owned_agent_session` asks after its def is found. Coding agents never ask.
- `svc_host_groups.rs`: `HostInstalls` gains the field. `svc_host_builders.rs`: `pub fn with_model_loops(self, loops: Arc<dyn ModelLoops>) -> Self`,
  beside `with_agent_warmup`. `handler_state.rs`: `agent_roster()` hands it on.
- `mount_host.rs`: `.with_model_loops(Arc::new(tddy_discovery::subagent::SpecializedModelLoops))`, below `.with_agent_warmup(…)`.
- The four suites install the same. The two of `tddy-daemon-rpc/tests` build with `TestDaemon::from_host(test_host(…).with_model_loops(…))`
  and `install_sandbox_rpc_bridge()`, which is what `test_service` does. `test_service` itself stays without the port.

### 4. `tddy-session-agents`

- Every `tddy_discovery::` becomes `tddy_discovery_api::api::`, in `src/` and `tests/`. `whole/wiring-tests` keeps the implementation.
- `BUILD.bazel`: `//packages/tddy-discovery/api:api`. `Cargo.toml` keeps `tddy-discovery`, which stands in for the interface there.

### 5. New tests

- `tddy-session-agents`: an open of a model agent on a roster with no model loops is refused by name, and no worktree was asked for.
- `tddy-discovery`: `SpecializedModelLoops` opens a session with the model, the prompt and the tools it was given. One unit, over the
  stub server the crate's suites use.

### 6. Docs

`packages/tddy-session-agents/docs/session-agent-service.md`, `packages/tddy-discovery/docs/roster-and-subagent-runtime.md`.

### Tests to run before a push

`bazel test` on `:all` of each package whose files change: `tddy-discovery` (with `test-fs_port`) and `tddy-discovery/api`,
`tddy-session-agents` (with `test-fs_port`) and its `whole/wiring-tests`, `tddy-session-lifecycle`, `tddy-session-split`,
`tddy-daemon-rpc` and `tddy-daemon` (each with its `test-fs_port`), and `tddy-daemon-rpc/whole/wiring-tests`. By name, too:
`//tools/flat-dependencies:all`, `//packages/tddy-daemon:test-test_placement`, `//packages/tddy-daemon:test-unbundle_endpoint`, and
`//packages/tddy-daemon:test-session_agent_remote_acceptance` with a LiveKit server. The large packages go in batches of about 10
targets.

## Decisions

- **P374 (`tddy-tools` → `tddy-discovery`) is left out.** It is its own cascade. `tddy-tools` keeps its conversations in the process-wide
  tables of `subagent_runtime` and `roster` (1,963 production lines), in 15 files of `src/` and 7 suites. Two ways are open: move both
  modules into `tddy-tools`, which takes it from 7,164 to about 8,900 lines, near the limit, while the provider queue stays with the
  loop that waits on it; or a part of `tddy-discovery` with ports. **Follow-up node: n61b, tools-discovery, P374, about 4/5; it needs
  this node.**
- **P172 stays with P262.** It is a list of import paths in a crate this node edits already; alone it would take a CI run of its own.
- **A port and a refusal, not a default.** A host with no model loops must not answer as if the agent had ended. It is how
  `conversation_worktrees` and `session_mirrors` of the same roster behave.
- **An option of the host, not an argument of `DaemonSessionHost::new`.** The argument would change about 140 files; four need it.
- **The model loop is one value, not seven arguments.** The lint allows seven parameters, and the sync port is the eighth.
- **The reads of `<tddyhome>/agents` are not ports.** `DirectoryAgentDefs` and `DirectoryHarnessProfiles` are in the interface so that
  a caller holds the canonical read; other callers use them in this way.
- **Two suites of `tddy-daemon-rpc` name the implementation.** That edge is P133, which stands and which n83 cuts. The wiring part they
  would move to is over the limit for tests, so they stay until n83.
- **Self-review of the contract (2026-12-31):** commit 2 deletes two files. `guard_test` then names `tddy-discovery` to `tddy-core` and
  `tddy-session-agents` to `tddy-discovery`, and no other edge; the three other targets of `//tools/flat-dependencies` pass. Each name
  `tddy-session-agents` takes from the implementation has an end in steps 2 to 4. The table of suites was made by reading, not by a
  run: `/green` confirms it by running the packages listed above.

## TODO

- [ ] Rebase onto `master` after #1651; repeat the greps of _How large it is_.
- [ ] Step 1, a commit of its own.
- [ ] Steps 2 to 4.
- [ ] New tests, manifests, docs; `lines.py`, and the numbers corrected here.
- [ ] Guard green with both rows gone.
