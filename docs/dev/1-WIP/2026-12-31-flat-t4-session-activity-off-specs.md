# flat-t4 n55b: session activity asks its coding agents through the specs api (#flat-t4 55b)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- `tddy-session-activity` stops naming `tddy-coding-agent-specs`, tests included. It names the api #1618 gave that crate:
  the lookup port `CodingAgents` in place of `CodingAgentRegistry`, and the values of a spec.
- Its callers hand in the registry they hold today, as the port. No behaviour changes.
- It decides where the spec parse and render functions go for n74, n76, n80 and n84 (_Parse and render functions_ below).
  This PR moves none of them: `tddy-session-activity` uses none.

## Rows cut

| Row | From | To |
|---|---|---|
| P246 | `tddy-session-activity` | `tddy-coding-agent-specs` |

## Boundaries

- Classes touched: `tddy-session-activity`, `tddy-session-lifecycle`, `tddy-agent-launch`, `tddy-session-split` (deep
  modules, the last three at call sites only); `tddy-daemon` (wiring);
  `tddy-session-activity/whole/wiring-tests` and `tddy-telegram-control/whole/wiring-tests` (tests-only wiring).
- New edges of `tddy-session-activity`: `//packages/tddy-coding-agent-specs/api:api` (interface) and `tddy-workflow`
  (contract), which moves from `dev_deps` to `deps`. No new package, no new external crate, no new allowlist row.
- The specs api gets nothing new: every item needed is in it, or in `tddy-workflow`.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`; the edges P26 and P331 (n70); the rows P318, P9, P284
  and P126, whose crates keep naming `tddy-coding-agent-specs`.
- Size (`lines.py`, production / tests; "after" is an estimate and counts what #1635 moves first):

| Package | Now | After, about |
|---|---|---|
| `tddy-session-activity` | 11,315 / 11,692 (over the limit) | 11,320 / 10,000 |
| `tddy-session-activity/whole/wiring-tests` | 0 / 4,378 | 0 / 6,050 |

  Treatment: the PR adds no production code to the package over the limit and moves about 1,600 test lines out of it.
  Splitting its production code is not this node's work.

## Placement

**Streak:** `#flat-t4`, node 55b
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/session-activity-off-specs`

## Dependencies

- **#1618 (n55)**: landed. It gives the api and the port.
- **#1635 (n23b, draft) lands first.** It edits `service.rs`, `session_deletion.rs`, `session_list_enrichment.rs`, both
  BUILD files and the signature of `delete_session_directory_on`, and moves `bazel_cache_release_acceptance.rs`. It
  needs #1629, #1633 and #1634.
- **n70 (P26, P331; being planned)** cuts the edges of `tddy-agent-launch` and `tddy-session-split` to this crate. Overlap:
  `resolve_session_label`, `delete_session_directory_on` and `worktree_removal_applies_to`, whose `agents` parameter
  changes type here, and their callers `session_coordinate_handlers.rs`, `svc_signal_delete_session.rs`,
  `as_user_session_deletion.rs` and `split_ports.rs`. If n70 puts one of them behind its api, the parameter there is
  `Option<&dyn CodingAgents>`; an interface may name another. Whichever lands second takes the other's form; n55b is the
  smaller one and is better first.

## Draft PR contract

- [ ] Commit 1: this changeset.
- [ ] Commit 2: `P246.json` is deleted. `guard_test` then fails on exactly that edge.
- No stubs are pushed.

## Green wave

After #1635. One lane.

## Plan

### 1. What the crate uses, and what takes its place

Every use, from a grep of `src/`, `tests/`, `rules/` and the manifests:

| Used today | Where | Becomes |
|---|---|---|
| `CodingAgentRegistry`, borrowed | `answer_wait.rs`, `session_deletion.rs`, `session_list_enrichment.rs`, `session_notification_publishing.rs` | `&dyn CodingAgents` |
| `Arc<CodingAgentRegistry>` | `service.rs`, `SessionLabelRule` | `Arc<dyn CodingAgents>` |
| `CodingAgentRegistry::empty()` | `ActivityServiceImpl::new` | `NoCodingAgents` |
| `CodingAgentRegistry::builtin_cached()` | unit tests of `session_list_enrichment.rs`; `tests/stack_plan_json_from_store.rs` | the tests move (step 4) |
| `CodingAgentRegistry::{builtin, load}`, `builtin_specs` | `tests/worktree_removal_eligibility.rs`, `tests/answer_wait_unit.rs` | the tests move (step 4) |
| `is_no_agent_session_type` | `session_deletion.rs` | `tddy_workflow::is_no_agent_session_type`, which owns it |
| `Capability` | `service.rs`, `session_deletion.rs`, `service/{hook_reports,operator_notifications,own_session_name,question_answers}.rs` | the same item of the api |
| `DEFAULT_ANSWER_WAIT_SECS` | `answer_wait.rs` (code and doc links) | the same item of the api |
| `ActivitySlot`, `SpokenRole`, `TranscriptEntry` | `service/transcript_lines.rs`, `service/transcript_messages.rs` | the same items of the api |
| `ModelReportSource` | `service/model_report.rs` | the same item of the api |
| `slots::conversation::{ConversationSlot, RotationState, RotationStep}` | `service/conversation_rotation.rs` | `api::conversation::…` |
| `:tddy-coding-agent-specs-cargo-files` | `test_data` in `BUILD.bazel` | deleted: no test of the package reads it |

The service calls one method of the registry, `for_session_type`, which the port has with the same signature.
The guard reads a `-cargo-files` label as an edge, so the row would stand with the `test_data` line alone.

### 2. Signatures

```rust
// answer_wait
pub fn session_answer_wait(fs: &dyn Fs, session_dir: &Path, session_type: &str, agents: &dyn CodingAgents) -> Duration;
// session_deletion; `delete_session_directory_on` changes its `agents` parameter alone, on top of #1635
pub fn worktree_removal_applies_to(agents: Option<&dyn CodingAgents>, session_type: &str) -> bool;
// session_list_enrichment; `runs_no_workflow` (private) too
pub fn session_list_status_from_session_dir(fs: &Arc<dyn Fs>, agents: Option<&dyn CodingAgents>, session_dir: &Path)
    -> anyhow::Result<SessionListStatusDisplay>;
pub fn holds_worktree(fs: &Arc<dyn Fs>, agents: Option<&dyn CodingAgents>, session_dir: &Path) -> bool;
pub fn apply_session_list_status_to_proto(context_docs: &dyn SessionContextDocs, fs: &Arc<dyn Fs>,
    agents: Option<&dyn CodingAgents>, session_dir: &Path, entry: &mut ProtoSessionEntry) -> anyhow::Result<()>;
// session_notification_publishing
pub fn resolve_session_label(fs: &Arc<dyn Fs>, agents: Option<&dyn CodingAgents>, sessions_base: &Path, session_id: &str) -> String;
impl SessionLabelRule { pub fn new(fs: Arc<dyn Fs>, agents: Option<Arc<dyn CodingAgents>>) -> Self; }
// service
impl ActivityServiceImpl { pub fn with_agents(self, agents: Arc<dyn CodingAgents>) -> Self; }
```

`None` keeps its meaning at each site, and a service without `with_agents` refuses every hook report, as today.

### 3. Callers

The argument is coerced where the caller writes `Some(<&CodingAgentRegistry>)` or passes the `Arc`. These sites need
another form, `Some(&*agents)` for an `Arc` and `.map(|a| a as &dyn CodingAgents)` for an `Option`:

| File | Call |
|---|---|
| `tddy-agent-launch/src/session_coordinate_handlers.rs` | `apply_session_list_status_to_proto` |
| `tddy-session-lifecycle/src/passphrase_notices.rs`, `src/session_notifications.rs` | `resolve_session_label` |
| `tddy-session-lifecycle/src/connection_service/svc_activity_ports.rs`, `…/orchestrator_message.rs` | `resolve_session_label` |
| `tddy-session-split/src/as_user_session_deletion.rs` | `worktree_removal_applies_to`, `delete_session_directory_on` |
| `tddy-session-split/src/split_ports.rs` | `resolve_session_label` |
| `tddy-daemon/src/runtime/telegram_ports.rs`, `tddy-telegram-control/whole/wiring-tests/tests/support/telegram_ports.rs` | `session_list_status_from_session_dir`, `delete_session_directory_on` |
| `tddy-session-activity/src/service/question_answers.rs` | `session_answer_wait` |

Read and expected to need no edit; `/green` still builds them, because the signature changes under them:

- `tddy-agent-launch/src/svc_signal_delete_session.rs`;
- `tddy-session-lifecycle`: `svc_close_session/close_plan.rs`, `svc_freeze_watchdog.rs`, `with_agents` in
  `svc_activity_ports.rs`, `tests/session_notification_label_unit.rs`;
- `tddy-desktop/src-tauri/src/quit_flow.rs`, `tddy-session-files/whole/wiring-tests`, and the suites of
  `tddy-session-activity/whole/wiring-tests`;
- callers that pass `None`: `tddy-daemon-rpc/src/exec_tool/{automation_runner,path_access,session_messages}.rs`,
  `tddy-daemon/src/host_roster_wiring.rs`, `tddy-host-roster/whole/wiring-tests`.

### 4. Suites

To `tddy-session-activity/whole/wiring-tests`, which already runs suites over the real registry. Assertions and fixtures
stay as they are; only imports change.

- `tests/answer_wait_unit.rs`, `tests/worktree_removal_eligibility.rs`, `tests/stack_plan_json_from_store.rs`.
- 24 of the 27 unit tests of `session_list_enrichment.rs`, with their helpers `NoContextDocs`, `a_cli_session_listed`,
  `a_queue_owned_by` and `a_session_naming_a_stack`. They call only public functions. About 1,300 lines, so three
  suites: `session_list_cli_rows.rs` (sessions of a declared CLI type), `session_list_workflow_rows.rs` (status, recipe,
  branch) and `session_list_queue_and_orchestrator.rs`.
- These three take no registry and stay: `elapsed_display_for_changeset_matches_fixture_history`,
  `resolve_model_label_maps_models_section_for_tag`, `pending_elicitation_for_session_dir_reads_metadata_flag`.
- Dev-dependencies: the wiring part gains `tddy-changeset/api`, `tddy-changeset/fixtures` and `tddy-session-files/api`;
  `tddy-session-activity` loses `tddy-changeset/fixtures`, which only the moved suite used.

### 5. Manifests and docs

- `tddy-session-activity/{BUILD.bazel,Cargo.toml}`: the api label for the crate's; in `Cargo.toml` the package stands in
  for the `:api`, with a comment, as in `tddy-session-agents`.
- `tddy-session-activity/docs/activity-service.md`: what gates the hook RPCs is the `CodingAgents` port.

## Parse and render functions (for n74, n76, n80, n84)

**Decision: a library part, not ports.** The functions that read a tool file into a spec and render a spec into a launch
go to a new library, `tddy-coding-agent-specs/launch`. A new node, **n55c specs-launch-library**, moves them. It cuts no
row, and lands before n74, n76, n80 and n84. n55b does not need it.

Why they fit a library: they keep nothing between calls and turn one value into another; the few files they read come
through the `&dyn Fs` they are handed. `tddy-actions/tools` (the tool registry and `render_argv`) and
`tddy-agent-backend/hooks` have this form already.

**What stands in the way:** a library may not name an interface, and a `CodingAgentSpec` is a value of one. So n55c also
moves values down, as contracts that the present apis go on offering:

| New part | Class | Takes |
|---|---|---|
| `tddy-usage/contract` | contract | all of `tddy-usage/api` except the port `UsageAccounting` |
| `tddy-agent-backend/contract` | contract | `ProviderKind`, `RouteShape`, `RouteSupport`, `RoutedAgent`, `AcpAgentCommand`, `McpServerSpec`, the five adapter name lists |
| `tddy-coding-agent-specs/contract` | contract | the spec values of the api, and `LaunchKind`, `DeclaredSessionType`, `SessionSection` |
| `tddy-coding-agent-specs/launch` | library | `slots`, `coding_agent_spec_of`, `embedded_spec`, `load_agent_registry` (it returns the library's `ToolRegistry`), `render_run_argv`, `model_listing_argv`, `acp_command`, `package_runner`, `variant_args`, `variant_hooks_args`, `passed_env`, `routed_agent`, `claude_tools`, `AgentEnvBase` |

`tddy-coding-agent-specs/api` keeps the two items that are no values, `CodingAgents` and `NoCodingAgents`. The module
keeps `CodingAgentRegistry` and `SpecHeadlessRenderer`. `AgentEnvBase::builtin` caches in a static today; n55c has to
settle that, since a library keeps no state.

| Node | What it changes |
|---|---|
| n74 (P318) | The slot rendering port of its fork is dropped: `slots`, `variant_*`, `render_run_argv`, `claude_tools` and `AgentEnvBase` are path edits. The registry in `split_ports.rs` and `as_user_session_deletion.rs` becomes `CodingAgents`. |
| n76 (P9) | The same path edits. Its suites that build one spec through `coding_agent_spec_of`, `embedded_spec` or `load_agent_registry` can stay in the crate. The holder of the registry (`spec_launch.rs`, `host_coding_agents.rs`) takes the port, which grows by what it asks: `agent_env_base`, `session_type`, the undeclared-type refusal. The `-cargo-files` label in its `test_data` has to go too. |
| n80 (P284) | `acp_command`, `package_runner`, `acp_withdrawal`, `acp_mcp_servers` and `mcp_written_paths` are path edits. `SpecHeadlessRenderer` is the one real port: the wiring makes the renderer. |
| n84 (P126) | `acp_withdrawal` and the `claude_tools` lists are path edits; the registry becomes the port. |

In all four, a suite that needs `CodingAgentRegistry` itself moves to a wiring part, as here.

Alternatives: **a render port in the api** would have to be injected into every launch path, and each unit test that
renders a shipped spec would move or get a double, for code with one implementation. **The functions in the api** is
ruled out, since an api holds no behaviour. **The registry in the library too** would turn the rest into path edits; it
is possible (`ToolRegistry` is in one), and n55c may choose it, but `builtin_cached` is a static.

## Decisions

- **The port, not a wait for n55c.** The service asks one question, "which agent runs this session type", and the port
  has it already. Waiting would put two crates' values between the user's priority and its result.
- **`Option<&dyn CodingAgents>` stays an `Option`.** `NoCodingAgents` would say the same, but every caller that passes
  `None` would change for nothing.
- **Suites move; no double of the registry.** They assert on session types the shipped files declare. A double would
  repeat the registry's reading of those files.
- **All 24 enrichment tests move, not only those of a CLI type.** Handing the others `NoCodingAgents` would weaken them:
  they also show that a declared agent does not capture a `tool` session.
- **Callers change the argument's form only.** `tddy-session-split` and `tddy-session-lifecycle` keep their own
  registry parameters for n74 and n80.
- **Self-review of the contract (2026-12-31):** commit 2 deletes one file, and every use found by the grep has a line in
  step 1. Not proven until `/green` compiles it: the "no edit" list in step 3.

## TODO

- [ ] Rebase onto `master` after #1635; repeat the grep of step 1.
- [ ] Port and values in `tddy-session-activity`; callers.
- [ ] Suites moved; `lines.py` numbers corrected here.
- [ ] Manifests, `activity-service.md`; guard green with P246 gone.
