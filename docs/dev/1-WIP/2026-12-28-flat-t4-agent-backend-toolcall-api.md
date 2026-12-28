# Flat t4: the toolcall and coding-backend interfaces, the facilitating-daemon port, two jail suites to wiring

**Type**: Refactor
**Complexity**: 4/5

## Responsibility

- **New `tddy-toolcall/api`** (`tddy_toolcall_api::api`): the relay's values and ports. That covers the submit
  channel, the transition port and its process slot, `ToolCallRequest`/`ToolCallResponse`, and the `ssh-key` values.
  The listener, the client, the executors' slots and every dispatch function stay in `tddy-toolcall`, which
  re-exports the api at the old paths.
- **`tddy-agent-backend/api` grows a `backend` module**: the `CodingBackend` port and its request/response values.
  The backends, drivers, adapters, hooks and stream parsers stay in the crate, which re-exports the module at
  `tddy_agent_backend::backend::*` and at its crate root.
- **New port `FacilitatingDaemon` in `tddy-session-tool-client/api`**: how discovery's roster reaches its daemon.
  The implementation is `roster/link.rs`, moved unchanged into session-tool-client. `tddy-tools-cli` installs it.
- **The two tests that drive a real client through a real jail** move to new `whole/wiring-tests` packages.
- None of this is deep behaviour. The apis hold values, port traits, the wire serialisation of their own response
  type, and two process-wide rendezvous slots (see Decisions). Every choice, every I/O call and every spawn stays
  behind a port.

## Rows cut

P6 agent-backend>toolcall, P218 presenter>toolcall, P399 workflow-engine>toolcall,
P214 presenter>agent-backend, P397 workflow-engine>agent-backend, P171 discovery>agent-backend,
P174 discovery>session-tool-client, T15 daemon-sandbox>session-tool-client, T24 sandbox-darwin>session-tool-client.

## Boundaries

- **Restored, not cut here** (row files byte-identical; reasons under Decisions):
  - P86 and P87: they need the stream-adapter/headless/ACP-driver surface. Proposed for SP1.
  - P89: it needs an edit to `permission_frames_acceptance.rs`.
  - P374 and P380: tools to discovery's runtime and roster, and to session-tool-client's 11-function surface.
- No wire change, no file-format change, no runtime change.
- For C3, the `tddy-core` callers: `tddy_core::toolcall::*` and `tddy_core::{backend, SharedBackend, …}` keep
  resolving (core glob re-exports both crates). C3 repoints its callers onto two places:
  - `tddy_toolcall_api::api` (submit, transition, request, ssh_key) and `tddy_agent_backend_api::api::backend`.
  - C3 adds to `tddy-toolcall/api`: the remaining ports/values its callers name, all pure:
    - `ConversationSpawnHandler` (listener.rs:37) and `GithubCredentialHandler` (listener.rs:91).
    - `LspExecutor` and `LspQuery` (lsp.rs:31,14).
    - `RestructureExecutor`, `RESTRUCTURE_TOOLS_ENV`, `RESTRUCTURE_TOOL_NAMES` and `is_restructure_tool`
      (restructure.rs:49,20,23,39).
    - `BuildExecutor`, `BuildListQuery` and `BuildOptions` (build.rs:31,14,22).
    - `HOST_SESSION_SERVICE`, `GITHUB_TOKEN_METHOD`, `SSH_KEY_METHOD` (mod.rs:414,427,432) and `GITHUB_SOURCE_ENV`
      (github_token_client.rs:22).
  - Their `register_*`/`*_executor()` slots and `install_stdio_framing` follow this PR's slot decision.
- For SP1: `SessionMode`, `BackendModel` and `BackendModels` land in the api here.

## Dependencies

None to land first. Textual overlap with C1 (#1539): both edit `tddy-agent-backend/api/{mod.rs,BUILD.bazel}`, and
C1 adds `api/provider_route.rs`. Whichever lands second rebases; neither changes the other's items.

## Plan

Paths are under `packages/`; `T` = `tddy-toolcall/src/toolcall`, `B` = `tddy-agent-backend/src/backend`.
Moved code is moved verbatim, with its docs, derives and `#[cfg(test)]` tests. Every moved item is re-exported at its
old path. Where a target becomes an `:api`, `Cargo.toml` keeps the package entry with a "stands in for cargo, where
the `:api` has no package" comment (precedent `tddy-session-split/Cargo.toml:33-36`), so `Cargo.lock` changes only
where a package entry is added or removed.

### 0. What callers import from apis, libraries and contracts that already exist

Each path below was checked against the `pub` line that makes it reachable (paths under `packages/`):

| Path the caller writes | Made reachable by |
| --- | --- |
| `tddy_workflow::questions::{ClarificationQuestion, QuestionOption}` | `tddy-workflow/src/lib.rs:14` `pub mod questions;` (defined at questions.rs:9,22) |
| `tddy_workflow::ClarificationQuestion` (used by toolcall api) | `tddy-workflow/src/lib.rs:31` `pub use questions::{ClarificationQuestion, QuestionOption};` |
| `tddy_workflow::progress::ProgressEvent` | `tddy-workflow/src/lib.rs:13` `pub mod progress;` (defined at progress.rs:8) |
| `tddy_workflow::{GoalHints, PermissionHint, GoalId}` | `tddy-workflow/src/lib.rs:28` and `:29` |
| `tddy_session_store_api::api::error::BackendError` | `tddy-session-store/api/mod.rs:8` `pub mod error;` (defined at error.rs:9) |
| `tddy_sandbox_api::api::session_id_from` | `tddy-sandbox/api/mod.rs:24` `pub use tddy_sandbox_rules::*;`, which takes in `tddy-sandbox/rules/src/lib.rs:37` `pub use session::session_id_from;` (session-tool-client `src/lib.rs:53` already imports it this way) |
| `tddy_session_tool_client_api::api::{SessionToolTransport, SessionToolEnvelope}` | `tddy-session-tool-client/api/lib.rs:8` `pub mod api;` (defined at api/mod.rs:37,97) |
| `tddy_rpc::RpcClientTransport` | `tddy-rpc/src/lib.rs:23` `pub use transport::RpcClientTransport;` |

New apis are named by their Rust crate name: `tddy_toolcall_api`, `tddy_agent_backend_api` and
`tddy_session_tool_client_api`, each with its module at `::api`.

### 1. `tddy-toolcall/api` (new; P6, P218, P399)

- Create `api/{BUILD.bazel,lib.rs,mod.rs}` as `tddy-agent-backend/api` has them:
  `tddy_rust_api(crate_name = "tddy_toolcall", crates = ["log","serde","serde_json","tokio"],
  proc_macro_crates = ["async-trait"], deps = ["//packages/tddy-workflow"])`.
- In `tddy-toolcall/BUILD.bazel`, set `has_api = True`. Add `pub use tddy_toolcall_api::api;` to `src/lib.rs`.
- `api/submit.rs`: `pub struct SubmitResultChannel` with `new`, `store(&self, goal: &str, json_str: &str)`,
  `take_for_goal(&self, goal: &str) -> Option<String>` (T/mod.rs:54-102). Also `static TOOL_CALL_SUBMIT_RESULT`,
  `pub fn store_submit_result(goal: &str, json_str: &str)` and
  `pub fn take_submit_result_for_goal(goal: &str) -> Option<String>` (T/mod.rs:103-141).
- `api/transition.rs`: all of T/transition.rs:
  - `TransitionRelayOutcome` (:17)
  - `trait TransitionHandler { fn handle_transition(&self, to: &str, provisional: bool) -> TransitionRelayOutcome; }`
    (:28)
  - `REGISTERED` (:33)
  - `register_transition_handler(handler: Arc<dyn TransitionHandler>)` (:37)
  - `clear_transition_handler()` (:44)
  - `transition_handler() -> Option<Arc<dyn TransitionHandler>>` (:51)

  T/transition.rs becomes `pub use crate::api::transition::*;`.
- `api/request.rs`: `ToolCallRequest` (T/mod.rs:149), `ToolCallResponse` (:171), `RedactedToken` and its impls
  (:243-268), and `impl ToolCallResponse { pub fn to_json_line(&self) -> String }` (:281).
  - `pub(crate) fn loggable_line(&self) -> String` (:272) stays in T/mod.rs as
    `pub(crate) fn loggable_line(response: &ToolCallResponse) -> String`, with the same body.
  - Its one caller, T/listener.rs:805, becomes `loggable_line(&response)`.
- `api/ssh_key.rs`: `SshKeyRequest` (T/ssh_key.rs:16), `SshKeyResponse` with `ready`/`ready_with_agent` (:24-56), and
  `trait SshKeyHandler { async fn ssh_key(&self, request: SshKeyRequest) -> SshKeyResponse; }` (:59).
  `request_ssh_key` (:68) stays, and T/ssh_key.rs re-exports the three.
- `api/mod.rs` re-exports every item above at its root, and T/mod.rs re-exports them at their old names.
- Callers:
  - agent-backend `src/lib.rs:29`, presenter `src/lib.rs:30` and workflow-engine `src/lib.rs:15` each change
    `use tddy_toolcall::toolcall;` to `use tddy_toolcall_api::api as toolcall;`, so every `crate::toolcall::X`
    stays as it is.
  - In each BUILD.bazel, replace `//packages/tddy-toolcall` with `//packages/tddy-toolcall/api`.

### 2. `tddy-agent-backend/api::backend` (P214, P397)

- `api/backend.rs` gets these items from B/mod.rs:
  - `SharedBackend` with its `Debug`, `impl CodingBackend`, `from_arc` and `as_arc` (:34-75)
  - `AgentOutputSink` (:114, :147) and `ProgressSink` (:124-145); `ProgressSink`'s closure names
    `tddy_workflow::progress::ProgressEvent`
  - `SessionMode` (:164-182), `RemoteToolEnv` (:190-247), `InvokeRequest` and its `Default` (:250-321)
  - `workflow_recipe_selection_question() -> ClarificationQuestion` (:344) and
    `recipe_cli_name_from_selection_label(label: &str) -> Option<&'static str>` (:373). Both are fixed values.
  - `BackendModel` (:385-400), `BackendModels` (:404), `InvokeResponse` (:434)
  - `trait CodingBackend` (:447-474); `submit_channel` returns `Option<&tddy_toolcall_api::api::SubmitResultChannel>`
  - `pub use tddy_workflow::questions::{ClarificationQuestion, QuestionOption};`
  - `CODEX_THREAD_ID_FILENAME`, from `B/codex.rs:25`
- What stays in B/mod.rs: `format_command_for_log` (:81), `path_with_exe_dir` (:325),
  `acp_models_from_session_state` (:411), and `pub use tddy_agent_backend_api::api::backend::*;`.
- `api/BUILD.bazel` gains `proc_macro_crates = ["async-trait"]` and these deps: `//packages/tddy-workflow`,
  `//packages/tddy-session-store/api:api` (for `BackendError`), `//packages/tddy-toolcall/api`.
- `impl SharedBackend { pub fn stub() -> Self }` (B/spec_backend.rs:389) cannot stay as an inherent impl, because the
  type now belongs to the api crate. It becomes `pub fn stub_shared_backend() -> SharedBackend`, re-exported from
  `backend` and from the crate root. The callers change from `SharedBackend::stub()` to `stub_shared_backend()`
  through their current route (`tddy_core::` or `tddy_agent_backend::`):
  - agent-backend `tests/spec_backend_unit.rs:167`
  - `tddy-coder/src/spec_backend_build.rs:103`
  - `tddy-integration-tests/tests/acceptance_tdd_graph_engine.rs:269,330`
  - `tddy-livekit-compat-tests/examples/rpc_demo.rs:88` and `tests/acp_session_livekit.rs:107`
  - `tddy-tui-testkit/tests/support/mod.rs:54`
  - `tddy-service/src/integration_tests.rs:570`
- `write_codex_thread_id_file(fs: &dyn Fs, session_dir: &Path, thread_id: &str)` (B/codex/login_text.rs:42) moves to
  its only caller, workflow-engine `src/workflow/backend_invoke_task.rs`, as a private fn. Its call at :266 then names
  the local fn. The re-exports at B/codex.rs:19 and B/mod.rs:19 go.
- presenter `src/lib.rs:14,18` becomes:
  - `use tddy_agent_backend_api::api::backend;` and `use backend::SharedBackend;`
  - `use tddy_workflow::questions::ClarificationQuestion;`
  - `use tddy_workflow::progress::ProgressEvent;`
  - `#[cfg(test)] use tddy_workflow::questions::QuestionOption;`

  workflow-engine `src/lib.rs:11` gets the same backend imports. In both BUILD.bazel files, replace
  `//packages/tddy-agent-backend` with `//packages/tddy-agent-backend/api`.
- Unit tests that named a real backend get in-crate fakes of the api trait, with the same assertions:
  - workflow-engine `controller.rs:294,309`: `StubBackend::new()` becomes a test-local `struct UnusedBackend`.
    `TestRecipe::build_graph` ignores its backend (:236).
  - presenter `agent_session_runner.rs:139-260` and `presenter_impl.rs:1128` get a `ScriptedBackend` in
    `src/test_support.rs`.
    - Its `invoke` does what `MockBackend::push_ok_driving_transitions` does (B/mock.rs:60-80, :179-185): it calls
      `crate::toolcall::transition_handler()` for each scripted `(to, provisional)`, then returns
      `Ok(InvokeResponse{output, exit_code: 0, session_id: None, questions: vec![], raw_stream: None, stderr: None})`.
    - `name()` is `"mock"` or `"stub"`, as each test had.

### 3. P171

Drop `//packages/tddy-agent-backend` from `tddy-discovery/BUILD.bazel`. src/ names nothing of it, and
`api/subagent.rs:250` already uses the `:api` through `api/BUILD.bazel`.

### 4. `FacilitatingDaemon` (P174)

- New `tddy-session-tool-client/api/facilitating_daemon.rs`. `api/BUILD.bazel` gains
  `deps = ["//packages/tddy-rpc"]` (a library) and `proc_macro_crates = ["async-trait"]`.
  ```rust
  #[async_trait] pub trait FacilitatingDaemon: Send + Sync {
      fn detect_transport(&self) -> Option<SessionToolTransport>;
      async fn connect(&self, transport: &SessionToolTransport)
          -> Result<(Arc<dyn tddy_rpc::RpcClientTransport>, SessionToolEnvelope), String>;
  }
  ```
  - `detect_transport` replaces `pub fn detect_session_tool_transport() -> Option<SessionToolTransport>`
    (session-tool-client `src/lib.rs:176`).
  - `connect` replaces `pub(crate) async fn connect_facilitating_daemon(transport: &SessionToolTransport)`
    (discovery `src/roster/link.rs:23`), which has the same result type.
- The body of discovery `roster/link.rs:13-106` moves to session-tool-client `src/facilitating_daemon.rs` as
  `pub struct SessionToolFacilitatingDaemon;` implementing the port. `tddy_session_tool_client::` becomes `crate::`.
- Discovery `roster/link.rs` becomes the slot:
  - `install_facilitating_daemon(Arc<dyn FacilitatingDaemon>) -> Result<(), FacilitatingDaemonAlreadyInstalled>`
    (first wins), re-exported from `roster`. It follows `install_room_connector` (session-tool-client
    `room_transport.rs:137`).
  - `installed_facilitating_daemon() -> Arc<dyn FacilitatingDaemon>`, which returns a refusing
    `NoFacilitatingDaemon` when nothing is installed: no transport, and `connect` fails naming
    `install_facilitating_daemon`.
  - Readers: seed.rs:79, stream.rs:313 and :546, conversation.rs:66-68.
  - `seed.rs:95` `session_id_from` comes from `tddy_sandbox_api::api::session_id_from`. Add
    `//packages/tddy-sandbox/api` to BUILD, plus a stand-in `tddy-sandbox` entry in Cargo.toml and Cargo.lock.
  - Value imports (seed.rs:16, conversation.rs:40, stream.rs:22, tests/subagent_runtime_answer_bypass_acceptance.rs:28)
    come from `tddy_session_tool_client_api::api`.
  - BUILD swaps `//packages/tddy-session-tool-client` for `/api:api`.
- Wiring: `tddy-tools-cli/src/main.rs`, after :311, calls
  `tddy_discovery::roster::install_facilitating_daemon(Arc::new(tddy_session_tool_client::SessionToolFacilitatingDaemon))`.
  Add `//packages/tddy-session-tool-client` to its BUILD and Cargo.toml. It must run before :439
  (`follow_session_agent_roster`).
- Tests that reach the transport install the impl first. Repeated installs in one test binary ignore
  `AlreadyInstalled`.
  - `tddy-tools/tests/relay_conversation_link_acceptance.rs`, plus any other tddy-tools test that fails for want of
    it. It works through `tddy_session_tool_client` while P380 stands.
  - `tddy-daemon-rpc/tests/roster_stream_over_daemon_http_integration.rs` moves to
    `tddy-daemon-rpc/whole/wiring-tests/tests/`, which already has both crates.

### 5. Jail suites to wiring (T15, T24)

New `tddy-daemon-sandbox/whole/wiring-tests` and `tddy-sandbox-darwin/whole/wiring-tests`.

- Both are class `wiring_tests_only`, `testonly`, `lib = False`, shaped like `tddy-daemon-rpc/whole/wiring-tests`.
  Register each in crates.json, in the root `Cargo.toml` members, in the root `BUILD.bazel` package and cargo-file
  lists, and with a README.
- T15: move `tests/sandbox_session_stdio_acceptance.rs` and `tests/sandbox_stdio_seatbelt_acceptance.rs` whole.
  Carry over the parent's `test_bins` (tddy-coder, sandbox-runner whole, tddy-tools-cli), `stage_test_bins`, the
  `seatbelt` nonhermetic entry and `test_compile_data`.
- T24: move `tests/sandbox_runner_acceptance.rs` whole (its helpers are shared) with `test_bins` sandbox-runner.
  The trap: `tests/unbundle_tools_dependency_dropped.rs` refuses the string `tddy-tools` anywhere in sandbox-darwin's
  `Cargo.toml`.
- Remove `//packages/tddy-session-tool-client` from both crates' `dev_deps` and from their `Cargo.toml` (daemon-sandbox
  :79, sandbox-darwin :42), and edit `Cargo.lock` to match.

Edges added, all to an interface, a library, or from a wiring package:
- deep -> `tddy-toolcall/api`, `tddy-agent-backend/api`, `tddy-session-tool-client/api`, `tddy-sandbox/api`
- interface -> `tddy-workflow` (contract), `tddy-session-store/api`, `tddy-toolcall/api`, `tddy-rpc` (library)
- `tddy-tools-cli` (wiring) -> `tddy-session-tool-client`

No edge from a deep module to another's implementation, and no allowlist row.

Size, production lines (`lines.py`):
- `tddy-toolcall` 1602 goes down by about 300; its new api is about 330.
- `tddy-agent-backend` 8687 goes down by about 300; its api goes from 36 to about 340.
- `tddy-discovery` 4530 goes down by about 80, `tddy-session-tool-client` 1844 goes up by about 100.
- Presenter, workflow-engine and the two jail crates change only paths and tests.
- Treatment: none.

## Verification

- Scoped Bazel builds, with `-Dwarnings`, of every changed package and the rdeps of `tddy-toolcall`,
  `tddy-agent-backend`, `tddy-discovery` and `tddy-session-tool-client`.
- `//tools/flat-dependencies:all`, the structure tests of the touched packages, `scripts/run-ci-script-checks.sh`,
  `rustfmt --check`, and the pre-push master check.

## Decisions

Taken at pass 2 by the planner (orchestrator's model); the orchestrator may overrule.

- **P86 restored, proposed for SP1.** coding-agent-specs uses about 40 agent-backend items:
  - the stream-adapter port family, the headless renderer and its protocol values, launch/conversation-id adapters
  - a hooks codec family, which would become a new library part `tddy-agent-backend/hooks`
  - `agent_env`, which would go into C1's `spawn-env`
  - registry name lists, a `SpecHeadlessRenderer::new` signature change, and four golden tests moved to a `whole/`
    package

  That is a node of its own. It needs only `SessionMode`/`BackendModel(s)` from this node, which land here.
- **P87 and P89 restored, proposed for SP1.**
  - P87: `OpenSession.usage_tap` holds `tddy_usage::FieldEq`, and tddy-usage has no api. `HeadlessCommand` carries
    P86's renderer surface. The driver tests, including `permission_frames_acceptance`, would have to move to
    `whole/`.
  - P89: every item is already in discovery's api, but the cut edits the `use` line of
    `tests/permission_frames_acceptance.rs:12`, and the node rules forbid touching that target.
  - If the edit is allowed, P89 is these steps: swap the BUILD dep for `//packages/tddy-discovery/api:api`, repoint
    every `tddy_discovery::{subagent,openai,harness_profile}` to `tddy_discovery_api::api::…`, and move
    `coding_agent_defs_in` (catalog.rs:96) to its only caller, `tddy-session-agents/src/coding_agent.rs:41`, as
    `coding_agent_defs_from(…, &load_harness_profiles_on(fs, &dir.join("agents")), …)`.
- **P374 and P380 restored, proposed for a "tools session-client" node.**
  - P374 needs a port over discovery's subagent runtime and roster singleton: about 20 functions over about 3.8k lines.
  - P380 needs an 11-method `SessionToolClient` port, about 20 call sites, and three test moves.
  - Both share the tddy-tools-cli install point this PR adds.
- **Two process-wide slots move into `tddy-toolcall/api`.** `register_transition_handler` and the global submit
  result are rendezvous points between the relay listener and the workflow that a deep caller writes or reads.
  - The api holds only the slot and its trait, with no decision and no I/O. Precedent: the `OnceLock` in
    `tddy-daemon-kernel/api/daemon_identity.rs:89`.
  - Rejected alternative: inject a slot value from tddy-coder through `Presenter` to `run_agent_session`, and through
    `WorkflowEngine` to `BackendInvokeTask`. That re-plumbs constructors beyond a dependency cut.
  - The other relay slots (build, lsp, restructure, framing) stay in the crate, which only wiring writes; C3 follows
    this decision for them.
- **The `FacilitatingDaemon` slot is first-wins**, and an empty slot refuses with a named error. This follows
  `install_room_connector`, never a silent default.
- **`Cargo.toml` keeps the package entry where a dependency became an `:api`.** The node brief says to remove it, but
  precedent (`tddy-session-split`) keeps a stand-in comment; outright removal happens only for T15/T24.
