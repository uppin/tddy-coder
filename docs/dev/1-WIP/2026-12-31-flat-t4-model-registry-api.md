# flat-t4 n48: the model registry behind an api (#flat-t4 48)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- `tddy-model-registry` gets an `api/` with one port, `RegistryAssistants`: the registry's assistants, as rows and as
  the agent defs they stand for. The store implements it.
- `tddy-session-agents`, `tddy-session-lifecycle` and `tddy-daemon-rpc` name only that api. `tddy-daemon` still opens the
  store and hands it to the session host.
- The ACP agent that fronts a model provider moves from `tddy-acp` into `tddy-model-registry`, its only user.
- No behaviour changes.

## Rows cut

| Row | From | To |
|---|---|---|
| P141 | `tddy-daemon-rpc` | `tddy-model-registry` |
| P209 | `tddy-model-registry` | `tddy-acp` |
| P265 | `tddy-session-agents` | `tddy-model-registry` |
| P297 | `tddy-session-lifecycle` | `tddy-model-registry` |

None of the node's rows is left out.

## Boundaries

- New edges: the three callers and `tddy-model-registry` -> `tddy-model-registry/api`; that api -> `tddy-discovery/api`,
  `tddy-rpc`, `tddy-service-interface`; `tddy-daemon-rpc/whole/wiring-tests` -> `tddy-model-registry`. `tddy-acp` loses
  `tddy-discovery/api`. No external crate is new.
- This change **adds no edge from a deep module to the implementation of another** and **no allowlist row**.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`; `models.proto` and `acp.proto`; `store.rs`,
  `service.rs` and the provider clients; `ModelRegistryError`; `tddy_acp::mapping`; P4 (`tddy-acp` -> `tddy-core`).
- Size (`lines.py`, production / tests):

| Package | Now | After, about |
|---|---|---|
| `tddy-model-registry` | 2,509 / 3,577 | 2,870 / 4,280 |
| `tddy-model-registry/api` | none | 25 / 0 |
| `tddy-acp` | 407 / 745 | 69 / 108 |
| `tddy-daemon-rpc` | 25,666 / 42,636 (over the limit) | 25,666 / 42,250 |
| `tddy-daemon-rpc/whole/wiring-tests` | 0 / 6,778 | 0 / 7,160 |
| `tddy-session-lifecycle` | 19,911 / 44,982 (over the limit) | the same |
| `tddy-session-agents` | 7,491 / 3,092 | the same |

  Treatment of the two over the limit: none; they get type changes only.

## Placement

**Streak:** `#flat-t4`, node 48
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/model-registry-api`
**Why standalone:** the node map gives it no needs.

## Dependencies

It needs no open PR. Overlaps; whoever lands second rebases:

| PR | Shared files |
|---|---|
| #1617 (n49, ready) | `agent_host_callbacks.rs`, `agent_roster_state.rs`, `handler_state.rs`, `svc_host_groups.rs`, `tddy-daemon/src/runtime/mount_host.rs` (the same builder chain); `BUILD.bazel` of `tddy-session-agents`, `tddy-session-lifecycle` and `tddy-daemon-rpc/whole/wiring-tests`, `Cargo.toml` of the last; root `BUILD.bazel`, `Cargo.lock`; six `bazel/acceptance/` lists |
| #1618 (n55, ready) | `agent_host_callbacks.rs`, `BUILD.bazel` of `tddy-session-agents`, root `BUILD.bazel`, `Cargo.lock`, `daemon-kernel.txt`, `flat-api-fs-entry-points.txt` |
| #1620 (n52, draft; planned edits) | `handler_state.rs`, `svc_host_groups.rs`; `BUILD.bazel` of `tddy-daemon-rpc` and `tddy-session-lifecycle`; `BUILD.bazel`, `Cargo.toml` and `README.md` of `tddy-daemon-rpc/whole/wiring-tests`, where it also moves suites; root `BUILD.bazel`, `Cargo.lock`; the lists |
| #1622 (n45, draft; planned edits) | `handler_state.rs`, `svc_host_groups.rs`, `BUILD.bazel` of `tddy-daemon-rpc` |
| #1623 (n47, ready) | `svc_host_builders.rs`, `BUILD.bazel` of `tddy-session-lifecycle`, `Cargo.lock` |
| #1624 (n66, draft; planned edits) | `handler_state.rs`, `svc_host_builders.rs`, `BUILD.bazel` of `tddy-daemon-rpc`, `Cargo.lock` |

All are neighbouring lines, not the same change.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes `P141.json`, `P209.json`, `P265.json` and `P297.json`, so `guard_test` fails on
exactly those four edges until `/green` cuts them. No stub code. Do not merge before `/green`.

## Green wave

**Wave:** 1. Best after #1617 and #1618, which are ready and edit the same roster structs.
**Greenable independently:** yes.
**Blocks:** no node.

## Plan

### 1. `tddy-model-registry/api`

`BUILD.bazel` (`tddy_rust_api`, `crate_name = "tddy_model_registry"`, `proc_macro_crates = ["async-trait"]`, deps
`//packages/tddy-discovery/api:api`, `//packages/tddy-rpc`, `//packages/tddy-service-interface`), `lib.rs` and `mod.rs`
as the guide has them. `has_api = True` on the parent, whose `lib.rs` gets `pub use tddy_model_registry_api::api;`. A line
`"tddy-model-registry/api"` in the root `BUILD.bazel`. An api has no row in `crates.json`.

`api/assistants.rs`, new:

```rust
/// The assistants of this daemon's model registry, as the agents they stand for.
///
/// A registry that cannot be read is an error, never "there are no assistants".
#[async_trait]
pub trait RegistryAssistants: Send + Sync {
    /// Every assistant's row.
    async fn assistants(&self) -> Result<Vec<AssistantEntry>, Status>;

    /// Every assistant as its agent def, without a credential.
    async fn agent_defs(&self) -> Result<Vec<SpecializedAgentDef>, Status>;

    /// The def of the assistant named `name`, with its provider's credential read on `caller`'s behalf.
    /// `None` when the registry defines no such assistant.
    async fn agent_def_with_credential(
        &self,
        name: &str,
        caller: &str,
    ) -> Result<Option<SpecializedAgentDef>, Status>;
}
```

The types are `tddy_service_interface::proto::models::AssistantEntry`,
`tddy_discovery_api::api::agent_def::SpecializedAgentDef` and `tddy_rpc::Status`.

### 2. The implementation: `tddy-model-registry`

- `src/assistant_def.rs` gains `impl RegistryAssistants for ModelRegistryStore`. Its three methods call what the callers
  call today and convert with `Status::from`, which also logs a storage failure:

  | Method | Calls |
  |---|---|
  | `assistants` | `ModelRegistryStore::list_assistants(&self) -> Result<Vec<AssistantEntry>, ModelRegistryError>` |
  | `agent_defs` | `registry_agent_defs(store: &ModelRegistryStore) -> Result<Vec<SpecializedAgentDef>, ModelRegistryError>` |
  | `agent_def_with_credential` | `registry_agent_def_with_credential(store: &ModelRegistryStore, name: &str, caller: &str) -> Result<Option<SpecializedAgentDef>, ModelRegistryError>` |

  The two functions stay; the store's own suite calls the second.
- `git mv packages/tddy-acp/src/provider_agent.rs packages/tddy-model-registry/src/provider_agent.rs`, declared
  `pub mod provider_agent;`. The code is unchanged. Its module docs, which explain why `tddy-acp` stays free of the tool
  engine, are corrected. `acp_service.rs` and `tool_dispatcher.rs` import from `crate::provider_agent`.
- Every item of the module, all moved as they are: `ProviderAcpAgent`, `ProviderAgentConfig`, `ProviderTool`,
  `ToolOutcome`, `ToolDispatcher`, `SessionUpdateSink`, `DEFAULT_CONNECT_TIMEOUT`, `DEFAULT_REQUEST_TIMEOUT`.
- `BUILD.bazel` and `Cargo.toml` drop `tddy-acp`. The crates that the module needs are already there
  (`agent-client-protocol` at the same version and feature, `async-trait`, `serde_json`, `tokio` with `sync` and `macros`).

### 3. `tddy-acp`

`lib.rs` drops the module and its half of the crate docs. `mapping.rs` stays. `BUILD.bazel` drops
`//packages/tddy-discovery/api:api` and the `dev_deps`; `Cargo.toml` drops `tddy-discovery`, `async-trait`, `serde_json`,
`tokio` and `tddy-testing-commons`, none of which `mapping.rs` names.

### 4. Callers whose row is cut

Every use of the crate, tests included (`git grep tddy_model_registry`, `git grep tddy_acp`):

| Crate | File | Uses | Becomes |
|---|---|---|---|
| `tddy-session-agents` | `src/agent_host_callbacks.rs` | `Option<Arc<ModelRegistryStore>>` | `Option<Arc<dyn RegistryAssistants>>` |
| | `src/agent_roster_state.rs` | `&'a Option<Arc<ModelRegistryStore>>` | `&'a Option<Arc<dyn RegistryAssistants>>` |
| | `src/spawn_agent_def.rs` | the store's type, `registry_agent_def_with_credential` | the port |
| | `src/svc_resolve_listed_worktree.rs` (2 functions) | `Option<&ModelRegistryStore>`, `registry_agent_defs` | `Option<&dyn RegistryAssistants>`, the port |
| `tddy-session-lifecycle` | `connection_service/svc_host_groups.rs` | the field's type | `Option<Arc<dyn RegistryAssistants>>` |
| | `connection_service/svc_host_builders.rs` | `with_model_registry(mut self, registry: Arc<ModelRegistryStore>) -> Self` | `registry: Arc<dyn RegistryAssistants>` |
| | `connection_service/handler_state.rs` | `model_registry(&self) -> Option<Arc<ModelRegistryStore>>` | `Option<Arc<dyn RegistryAssistants>>` |
| `tddy-daemon-rpc` | `src/catalog.rs` | the field's type | `Option<Arc<dyn RegistryAssistants>>` |
| | `src/catalog/agent_rows.rs` | `Option<&ModelRegistryStore>`, `list_assistants` | `Option<&dyn RegistryAssistants>`, `assistants` |
| | `tests/registry_assistant_as_agent_acceptance.rs` | `ModelRegistryStore`, `NewAssistant`, `NewProvider` | the suite moves, step 5 |
| `tddy-model-registry` | `src/acp_service.rs` | `ProviderAcpAgent`, `ProviderAgentConfig` | `crate::provider_agent` |
| | `src/tool_dispatcher.rs` | `ProviderTool`, `ToolDispatcher`, `ToolOutcome` | `crate::provider_agent` |

The `BUILD.bazel` of the three callers name `//packages/tddy-model-registry/api:api` instead of the crate. Their
`Cargo.toml` keep the dependency, since an api has no Cargo package.

Two more users stay as they are: `tddy-daemon` (wiring) keeps the store, the two entry builders, `ChatWorkspaceRoots` and
`ModelRegistryError`; `tddy-coder` uses only `tddy_acp::mapping`. In `tddy-daemon/src/runtime/mount_host.rs` one line
changes, `.with_model_registry(model_registry.clone())`: `Arc::clone(model_registry)` does not coerce to the port.
`tddy-daemon-livekit` names the crate in a doc comment only.

### 5. Suites

| Suite | From | To | Change |
|---|---|---|---|
| `provider_agent_acceptance.rs` (887 lines) | `tddy-acp/tests` | `tddy-model-registry/tests` | import path, and the docs that name `tddy-acp` |
| `registry_assistant_as_agent_acceptance.rs` (519 lines) | `tddy-daemon-rpc/tests` | `tddy-daemon-rpc/whole/wiring-tests/tests` | `with_model_registry(store.clone())` |

- Assertions stay as they are. The wiring part gains `//packages/tddy-model-registry` in `BUILD.bazel` and `Cargo.toml`, and
  a line in its `README.md`; it already has every other crate the suite names.
- New, small, `tddy-model-registry/tests/registry_assistants_port_unit.rs`, through `&dyn RegistryAssistants`: another
  operator's provider answers `Code::PermissionDenied`, and `agent_defs` carries no key where
  `agent_def_with_credential` does. The conversion to `Status` is the one thing that changes place.
- No other suite names the store. The two struct literals of `AgentRoster` in tests (`clone_host_precheck_tests.rs`,
  `tddy-session-split/tests/split_room_hosting_port.rs`) hold `model_registry: None` and compile unchanged.

### 6. Lists, lock and comments

- `bazel/acceptance/`: `registry_assistant_as_agent_acceptance` in `daemon-rpc.txt`, `flat-api-fs-entry-points.txt`,
  `flat-api-remote-shell-api.txt`, `flat-api-ssh-key-api.txt`, `flat-ports-changeset-format.txt`,
  `flat-ports-sandbox-values.txt`; `provider_agent_acceptance` in `daemon-kernel.txt`, `flat-ports-discovery-ports.txt`.
- `Cargo.lock` through `//:crates_repin` (`docs/dev/guides/bazel.md`), never by hand.
- Comments that name `tddy-acp` as the agent's home: `lib.rs`, `tool_dispatcher.rs`, `Cargo.toml` and
  `tests/model_acp_service_acceptance.rs` of `tddy-model-registry`; eight comment lines in the web packages (`git grep
  tddy-acp -- 'packages/*-web'`), the four copies of `acpSession.ts` alike.
- At wrap: `packages/tddy-model-registry/docs/model-registry.md` (module table), `docs/ft/web/models-and-agents.md`
  (product area).

## Decisions

- **The fork: the provider agent moves; it gets no port.** Nothing but `tddy-model-registry` uses
  `tddy_acp::provider_agent`. It implements that module's chat: the registry picks the provider, the credential and the
  tools, and also implements the agent's `ToolDispatcher`. It uses nothing of `tddy-acp`. Rejected:
  - *an acp-agent port*: an api for `tddy-acp` with the config, the tools, the sink, the ACP SDK's `?Send` `Agent` trait
    and a factory, plus an injection in `tddy-daemon`, all for one caller and one implementation;
  - *a library part*: a library may not depend on an interface, and the agent takes the chat-completions port of
    `tddy-discovery/api`.
- **One PR, no split.** The port and its callers are about 100 changed lines; the rest is two suites and one module that move
  nearly unchanged. P209 could stand alone, but a second PR would edit the same manifests and lists.
- **The port answers `tddy_rpc::Status`, not `ModelRegistryError`.** All three production uses convert with `Status::from` at
  once, so the text, the code and the log line stay the same. `ModelRegistryError::Storage` holds a `sqlx::Error`, which
  would bring `sqlx` into the api and all its users.
- **One port with three methods, not the store's surface.** The callers read assistants only. Providers, models and writes
  stay with the service in the module. `NewProvider`, `NewAssistant` and `ChatWorkspaceRoots` are named only by wiring
  and tests, so they stay too.
- **`None` keeps its meaning.** A host without a registry lists the config entries alone, as its docs say today. Making it an
  error would change behaviour, and most suites build such a host. This adds no fallback.
- **The method is `assistants`, not `list_assistants`.** The store has an inherent `list_assistants` with another error type;
  the same name would hide one behind the other.
- **Open code issues of `tddy-model-registry`** (`acp_service.rs` twice, `store.rs`) are not worked on here. `acp_service.rs`
  changes one import, `store.rs` nothing, which is why the `impl` goes to `assistant_def.rs`.
- **Contract self-review:** every use in the callers of the four rows has a line in step 4 and is in the api, moves with
  the module or moves to a wiring part. No row cascades. Nothing was built.

## Follow-up

- **For n54 (or n25b):** after this, `tddy-acp` is `mapping.rs` alone (69 lines) and `tddy-coder` is its only user. Moving
  it there deletes the crate and the rows P68 (`tddy-coder` -> `tddy-acp`) and P4 (`tddy-acp` -> `tddy-core`).

## TODO

- [x] Create changeset
- [x] Contract commit: delete `P141.json`, `P209.json`, `P265.json` and `P297.json`
- [ ] `/green`: implement `## Plan`; guard green; scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
