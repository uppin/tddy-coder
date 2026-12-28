# Flat t4: re-point nine callers off the `tddy-core` facade

**Type**: Refactor
**Complexity**: 3/5

## Responsibility

`tddy-core` only re-exports other crates (`packages/tddy-core/src/lib.rs`). Nine callers name the
owner instead, each through an api, library or contract. No behaviour moves or is added, and no
`tddy-core` api is created.

## Rows cut

P165 `tddy-demo-vm-service`, P234 `tddy-screen-sharing`, P272 `tddy-session-files`,
P38 `tddy-app-debug`, P391 `tddy-work-queue`, P106 `tddy-daemon-kernel`,
P337 `tddy-session-tool-client`, P181 `tddy-host-roster`, P228 `tddy-sandbox-recipes` (all `-> tddy-core`).

## Boundaries

`tddy-core` and every caller outside these nine stay as they are. `contain_remote_path`
(`packages/tddy-git/src/ssh_exec.rs:13`) does not move: none of the nine uses it.
No wire, file format or runtime change.

## Dependencies

None.

## Plan

Paths below are under `packages/`. `CF` = `tddy-changeset/format/src`, `CA` = `tddy-changeset/api`
(Rust path `tddy_changeset::api`, which re-exports `CF`'s modules), `SA` = `tddy-session-store/api`
(`tddy_session_store::api`). Signatures are copied from the code; none changes.

### 1. New library part `tddy-agent-backend/spawn-env` (`tddy-agent-backend-spawn-env`)

- Move `tddy-agent-backend/src/spawn_env.rs` whole, with its three tests:
  `pub fn env_non_empty(key: &str) -> Option<String>` (`:15`).
- `tddy-agent-backend/src/lib.rs:18` `pub mod spawn_env;` becomes
  `pub use tddy_agent_backend_spawn_env as spawn_env;` (old paths keep working).
- Register: `crates.json` (class `library`), root `Cargo.toml` members, root `BUILD.bazel`
  package and cargo-file lists, `README.md`, `Cargo.toml` (dev `serial_test`, already in the workspace).

### 2. Provider-route values into `tddy-agent-backend/api` (`api/provider_route.rs`)

From `tddy-agent-backend/src/provider_route.rs`, with their derives and impls:

- `pub struct RouteSecret(String);` (`:23`), `pub fn new(value: impl Into<String>) -> Self` (`:27`),
  `pub fn expose(&self) -> &str` (`:33`), the redacting `Debug` (`:38`).
- `pub struct RouteFile { pub name: String, pub contents: String }` (`:68`).
- `pub struct HarnessRoute { pub env: Vec<(String, String)>, pub secret_env: Vec<(String, RouteSecret)>, pub files: Vec<RouteFile>, pub args: Vec<String> }` (`:76`).

`provider_route.rs` re-exports all three; its submodules and `provider_route_file.rs` are unchanged.
`RouteEndpoints`, `RouteTarget`, `RouteChoice` and `RouteSources` stay.

### 3. Re-point the callers

| Caller | Items used (definition) | New owner |
| --- | --- | --- |
| demo-vm-service | `unified_session_dir_path(session_base: &Path, session_id: &str) -> PathBuf` (`CF/session_lifecycle.rs:39`), `validate_session_id_segment` (`:68`) | `CA` `session_lifecycle` |
| screen-sharing | `read_session_metadata_on(fs: &dyn Fs, session_dir: &Path) -> Result<SessionMetadata, WorkflowError>` (`CA/session_metadata.rs:93`) and the module's other items | `CA` `session_metadata` |
| session-files | the above; `write_session_metadata_on` (`CA/session_metadata.rs:43`), `paired_agent(meta: &SessionMetadata) -> Option<(&str, &str)>` (`CF/session_metadata.rs:230`), `SESSIONS_SUBDIR` (`SA/output.rs:10`) | `CA`, `SA` `output` |
| app-debug | `unified_session_dir_path`, `read_session_metadata_on`, `is_orchestrator_role(role: &str) -> bool` (`CF/session_metadata.rs:199`) | `CA` |
| work-queue | `changeset::*` values (`CF/changeset/`), `read_changeset_on` (`CA/store.rs:25`), `write_changeset_on` (`:48`), `write_changeset_atomic_on` (`:78`), `read_session_stack` (`:101`), `update_stack_atomic` (`:115`), `resolve_stack_node_branch` (`:178`), `WorkQueueGraph` (`:301`), `WorkQueueStore`, `WorkQueueStoreError` (`CF/work_queue_store.rs:82,52`), `unified_session_dir_path`; `WorkflowError`, `BackendError` (`SA/error.rs:22,9`); `WorkflowState` (`tddy-workflow/src/ids.rs:61`) | `CA`, `SA` `error`, `tddy-workflow` |
| daemon-kernel | `AgentActivityRecord`, `STATUS_RUNNING` (`CF/agent_activity.rs:56,41`), `ActivityItemNotice` (`CF/activity_notice.rs:49`), `session_display_label` (`CF/session_label.rs:46`), `default_tddy_data_dir() -> Option<PathBuf>` (`SA/output.rs:28`), `env_non_empty` | `CA`, `SA` `output`, `spawn-env` |
| session-tool-client | `env_non_empty` | `spawn-env` |
| host-roster | `shell_single_quote(s: &str) -> String` (`tddy-ssh-key/login-run/src/lib.rs:5`, already a library); `SessionWorkQueues` (`CF/session_work_queue.rs:90`), `read_changeset_on`, `read_session_metadata_on`, `unified_session_dir_path`, `SessionMetadata`, `SessionTarget` (`CF/session_target.rs:22`), and in tests `Changeset`, `WorkItem`, `LinkedSession`, the two writers | `tddy-ssh-key-login-run`, `CA` |
| sandbox-recipes | `HarnessRoute`, `RouteFile`, `RouteSecret` | `tddy_agent_backend::api::provider_route` |

Each caller drops `tddy-core` from its `BUILD.bazel` and `Cargo.toml` and names the new targets
(an api has no manifest entry); `Cargo.lock` dependency lists are edited by hand.

Edges added: deep -> `//packages/tddy-changeset/api:api`, `//packages/tddy-session-store/api:api`,
`//packages/tddy-agent-backend/api`; libraries `spawn-env`, `tddy-ssh-key-login-run`; contract
`tddy-workflow`. No edge from a deep module to another's implementation, and no allowlist row.

Size: `tddy-agent-backend` 8687 production lines before, lower after; every other target only
changes paths. Treatment: none.

## Verification

Scoped Bazel build of the changed packages and their rdeps with `-Dwarnings`,
`//tools/flat-dependencies:all`, the structure tests of the touched packages,
`scripts/run-ci-script-checks.sh`, `rustfmt --check`, the pre-push master check.

## Decisions

- The orchestrator checked the 27 signatures against master before [G]: all matched.
- `env_non_empty` is in the new library part `spawn-env`; `shell_single_quote` needed no move;
  `contain_remote_path` stays; only three provider-route types moved.
- `is_orchestrator_role` and `paired_agent` were not in `CA` `session_metadata` as the plan assumed:
  that module now re-exports them from the format library.
- Rust names the apis by their Bazel crate names: `tddy_changeset_api`, `tddy_session_store_api`,
  `tddy_agent_backend_api`.
