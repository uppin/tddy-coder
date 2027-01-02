# flat-t4 n85b: the session tool families are a library part of the tool engine (#flat-t4 85b)

**Type**: Refactor
**Complexity**: 4/5 (many files, one idea; no new port)
**Snapshot mode:** full

## Responsibility

- The tool families that are only names, definitions, arguments, offering rules and a call to a port trait move out of `tddy-tool-engine` into the
  library part `tddy-tool-engine/session-tools`.
- The two values every tool family answers with, `ToolDef` and `ToolOutcome`, move from `tddy-tool-engine/api` to the contract part
  `tddy-tool-engine/contract`, because a library may not use an interface.
- Behaviour is identical: every tool name, schema, description, refusal text and offered list.

## Rows cut

None. **P151** (`tddy-daemon-rpc` → `tddy-tool-engine`) stays and is cut by 85c, the one PR after this; see _How P151 is cut_.

It is worth a PR alone because it does four things 85c would otherwise have to do at once:

- 20 of the 69 `tddy-daemon-rpc` files that name the engine stop doing so; most of the other 49 lose a part of it.
- the engine goes from 11,447 production lines to about 6,950, under the limit of 10,000 (`tools/flat-dependencies/lines.py`);
- 4,503 production lines move as whole modules, which needs no port. In 85c they would need one;
- with them gone 85c is about 4/5. Without this PR it is 5/5.

## Every use, on `0277b1015`

### Modules that move, under `packages/tddy-tool-engine/src`

| Family | Modules |
|---|---|
| Work queue | `work_group_session_tools`, `work_group_tools` (+ `tests.rs`), `work_item_annotation_tools`, `work_item_commit_flow_tools`, `work_item_decision_tools`, `work_item_file_tools`, `work_item_git_tools` (+ `tests.rs`), `work_item_link_tools`, `work_item_open_pr_tools`, `work_queue_access`, `work_queue_land_tools`, `work_queue_limits_tools`, `work_queue_lineage_tools`, `work_queue_schedule_tools`, `work_queue_tools` (+ `args.rs`, `caller_records.rs`, `defs.rs`, `tests.rs`), `work_queue_waves_tools` |
| Others | `app_debug_tools`, `base_freshness_tools`, `host_tools`, `path_access_tools`, `session_file_tools`, `session_message_tools`, `task_tools` |
| On `master` only | `work_item_report_tools` (#1707). **Moves too**: the builder rebases onto a base with `19e5e08a8` first |

They use `tddy_changeset_format`, `tddy_worktree_service_rules`, `tddy_git_contract` and `tddy_fs_contract`, all leaves, and two interfaces, removed in § 3.

### Callers in the engine

`agent_tool_defs.rs`, `offered_tools.rs`, `project_home_catalogue.rs`, `read_only.rs` name the families. About 30 more files name one of the items of § 1.

### Callers in `packages/tddy-daemon-rpc`

- **No longer name the engine** (20): `src/exec_tool/`: `app_debug.rs`, `app_debug_eval.rs`, `app_debug_inspect.rs`, `base_freshness.rs`, `host_tools.rs`, `session_files.rs`,
  `session_messages/remote_recipient.rs`, `work_item_git_tools/{git_work, group_legs/mod}.rs`,
  `work_queue_tools/{decision_ops, group_ops, item_file_ops, ops, queue_legs, stack_tools, tests}.rs`, `work_queue_tools/ops/{delete_cleanup_unit_tests, item_edits, limits_ops}.rs`;
  `src/work_queue/session_file_source.rs`.
- **Name it less**: `src/exec_tool/`: `lsp_roots.rs`, `path_access.rs`, `project_home.rs`, `project_home/{automations, daemon_home}.rs`, `project_home_remote.rs`, `session_messages.rs`,
  `session_messages/inbox_watch.rs`, `task_tools.rs`, `work_item_git_tools.rs`, `work_item_git_tools/{item_git_legs, group_legs/spawn_leg, group_legs/member_worktree_leg}.rs`, `work_queue_tools.rs`.
- **Suites**: `tests/task_tools_acceptance.rs`; `whole/wiring-tests/tests/stack_plan_tools_acceptance.rs`; `whole/worktree-tests/tests/{host_tools, project_home_session_tools}_acceptance.rs`.
- On `master` also `work_queue_tools/report_ops.rs` (#1707).

### Other callers

| Place | Use |
|---|---|
| `tddy-tools/whole/tests/pr_stack_tool_dispatch_acceptance.rs:27-35` | nine lists of tool names |
| `tddy-tool-engine/whole/wiring-tests/tests/work_item_link_access.rs:6` | `work_queue_access` |
| `tddy-daemon-sandbox/src/{conversation_tool, sandbox_session}.rs` | `ToolOutcome` |
| `tddy-model-registry/src/lib.rs`, `tests/model_acp_service_acceptance.rs` | `ToolOutcome` |
| `tddy-session-lifecycle/src/connection_service/{local_exec_tools, session_tools_double}.rs`, `tests/session_tools/fixture.rs` | `ToolOutcome`, `ToolDef` |
| `tddy-tools/src/{exec_tool_admission, server}.rs` | `ToolDef` |
| `tddy-subagent-worktree/whole/wiring-tests/tests/run_in_conversation_acceptance.rs` | `ToolOutcome` |

`tddy-coder`, `tddy-discovery` and `tddy-livekit-compat-tests` use `tool_catalog()` only, which stays in the interface. They do not change.

## Boundaries

- Two new parts, no external crate new to the workspace, no allowlist row added, no stub, no re-export left behind.

| Part | Class | Depends on |
|---|---|---|
| `packages/tddy-tool-engine/contract`, crate `tddy_tool_engine_contract` | `contract` | `serde_json` |
| `packages/tddy-tool-engine/session-tools`, crate `tddy_tool_engine_session_tools` | `library` | `tddy-tool-engine/contract`, `tddy-changeset/format`, `tddy-worktree-service/rules`, `tddy-fs/contract`, `tddy-git/contract`, `async-trait`, `serde`, `serde_json`; for tests `tddy-changeset/fixtures`, `tddy-fs-testing`, `pretty_assertions`, `tokio` |

- Each needs `README.md`, `Cargo.toml`, `BUILD.bazel` and `tests/fs_port.rs`, as `tddy-tool-engine/call-log` has; a row in `tools/flat-dependencies/crates.json`; a member in the root
  `Cargo.toml`; and both lists of the root `BUILD.bazel` (the cargo-files labels and the packages).
- `tddy-tool-engine/api` gains the contract. The four packages that name only `ToolOutcome` or `ToolDef` gain the contract, not the library, so a change to a work tool does not rebuild them.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`.

**Stays in the engine:** all `project_home_*` families, `automation_tools`, `metrics_tools`, `session_follow`, `start_options` and `start_ledger` (they need interfaces or `ProjectHomePort`), `reach`,
`lsp_root_tools`, `terminal_keys` (timers; `tddy-session-driver` uses it too), `delivery_route`, `offered_tools`, and every `execute_*`.

## Placement

**Streak:** `#flat-t4`, node 85, slice b
**Unit:** standalone, one PR
**Base:** `master`, once #1732 has landed. Until then this branch sits on #1732's head, `0277b1015`, which sits on #1724
**Branch:** `feature/flat-t4/session-tool-families`

## Dependencies

**Needs #1732 (n85a)** and, through it, #1724: the start ledger values and `OfferedTools` in the interface are theirs.
**Needs `19e5e08a8` (#1707) and `8a2ba677a` (#1708) in its base.** Both are on `master`; `0277b1015` has neither. Together they edit eleven engine files, ten in the modules that move or their tests.

| PR | Overlap |
|---|---|
| #1718 (n84b) | **Land it first.** About 25 of the same `tddy-daemon-rpc/src/exec_tool` files, `BUILD.bazel`, `Cargo.toml`. Its edits are `use` lines beside these |
| n24e (`feature/flat-t4/daemon-rpc-host-service`) | `exec_tool/{host_tools, project_home_remote, task_tools, work_item_git_tools, work_queue_tools}.rs`, `remote_recipient.rs`, `stack_tools.rs`. Other lines. Any order |
| #1733 (n24d) | `work_item_git_tools.rs`, `git_work.rs`, `work_queue_tools/{github, stack_tools}.rs`. Any order |
| #1728 (n45b) | none in these two packages |
| a queue-truth PR that adds or edits a work tool | the moved modules. Git follows a rename; a **new** module must go to the part |

## Draft PR contract

- [x] Commit 1: this changeset.
- No commit 2: no row is cut, so no row file is deleted.
- [x] `//tools/flat-dependencies:all` passes on this plan (4 of 4 targets).
- [ ] It passes after the work.

## Plan

### 1. Items, by hand

| Item | From | To |
|---|---|---|
| `struct ToolDef` | `api/catalog.rs` | `contract/src/lib.rs`. `tool_catalog()` stays and returns it |
| `struct ToolOutcome`, `ok`, `err`, `err_json` | `api/outcome.rs`, deleted | `contract/src/outcome.rs` |
| `tool_def(name: &str, description: &str, schema: Value) -> ToolDef` | `src/project_home_catalogue.rs`, `pub(crate)` | `session-tools/src/tool_def.rs`, `pub`: the engine's other families use it |
| `TARGET_DAEMON_INSTANCE_ID`, `target_daemon_instance_id(args_json: &str) -> Option<String>` | `src/project_home_target_host.rs` | `session-tools/src/target_host.rs` |
| `REQUEST_PATH_ACCESS_TOOL` | `src/reach.rs` | `session-tools/src/path_access_tools.rs`; `reach` uses it from there |

The crate-root paths `tddy_tool_engine::{ToolOutcome, catalog, outcome}` name the interface today. Callers go to the contract.

### 2. Modules

In this order, each step compiling:

1. **Engine-able, one `move_module_to_crate` each**, once § 1 is in place. Their tests are inside them, and they name no other engine module:
   `work_item_{annotation, commit_flow, decision, file, link, open_pr, report}_tools`, `work_queue_{land, limits, lineage, schedule, waves}_tools`, `work_group_session_tools`, `app_debug_tools`,
   `base_freshness_tools`, `host_tools`, `task_tools`, `path_access_tools`, `session_message_tools`; `session_file_tools` after § 3.
2. **By hand, together**: `work_queue_tools`, `work_queue_access`, `work_item_git_tools`, `work_group_tools`. They name each other, so no one of them can move first without a cycle between the two crates.

For a builder that is not the engine lane all of it is a hand move (operator, 2027-01-02).

### 3. The two interface uses

`work_queue_tools/caller_records.rs:13` uses `tddy_changeset_api::api::session_metadata::read_session_metadata_on`. The reader becomes a parameter:

```rust
/// Reads the record of the session kept in a directory, or says why it cannot be read.
pub type SessionRecordReader<'a> = &'a dyn Fn(&dyn Fs, &Path) -> Result<SessionMetadata, String>;

pub fn work_queue_caller_from_records(
    fs: &Arc<dyn Fs>, read_record: SessionRecordReader<'_>, sessions_base: &Path, session_id: &str,
) -> Result<Option<(WorkQueueCaller, WorkQueueAccess)>, WorkQueueCallerUnreadable>;
pub fn with_work_and_group_session_tools_offered_to(
    fs: &Arc<dyn Fs>, read_record: SessionRecordReader<'_>, catalogue: Vec<ToolDef>, sessions_base: &Path, session_id: &str,
) -> Result<Vec<ToolDef>, WorkQueueCallerUnreadable>;
```

- Callers: `tddy-tool-engine/src/offered_tools.rs:26`; `tddy-daemon-rpc/src/exec_tool/{project_home.rs:321, work_queue_tools.rs:325}`. Each passes
  `&|fs, dir| read_session_metadata_on(fs, dir).map_err(|e| e.to_string())`, which is the conversion made inside today. So the text in `WorkQueueCallerUnreadable::why` is the same.
- The four unit tests of the module call it at `:231`, `:256`, `:275`, `:289`. They need the real reader, and a library's tests may not name
  an interface either, so these four move, by name, to the engine's `tests/work_queue_caller_records.rs`. They use public functions and `tddy-changeset/fixtures` only.

`session_file_tools.rs:204`, the unit test `the_attachment_parses_as_a_start_session_attachment`, parses into an interface type. It moves, by name, to the engine's `tests/session_file_attachment.rs`;
`attachment_for` is public.

### 4. Suites that move to `session-tools/tests/`

26 tests on this base. None has a `mod` fixture, so each is **engine-able** (`move_test_binary_to_crate`):

| Suite | Tests | Suite | Tests |
|---|---|---|---|
| `work_group_session_access` | 5 | `work_queue_access` | 6 |
| `work_group_tools` | 3 | `work_queue_land_tools` | 1 |
| `work_item_annotation_tools` | 2 | `work_queue_lineage_tools` | 1 |
| `work_item_commit_flow_tools` | 1 | `work_queue_schedule_tools` | 1 |
| `work_item_file_tools_session_sources` | 2 | `work_queue_tools_catalogue` | 1 |
| `work_item_link_tools` | 2 | `work_queue_waves_tools` | 1 |

- `agent_tool_defs`, `work_queue_vocabulary` and `session_message_tools` stay: they read the project-home catalogue. Two of them change a path.
- Nine lists under `bazel/acceptance/` name these targets: `daemon-kernel`, `flat-api-service-interface`, `flat-deps-fs-worktree-service`, `flat-deps-git-program-callers`,
  `flat-deps-metrics-automations-contract`, `flat-ports-{changeset-format, discovery-vocabulary, kernel-config, task-terminals}`.

Check before the push: the names of all tests, before and after, are the same set.

## Where a seam changes behaviour

None. The one new seam is the record reader, and each caller passes the function that was called before, with the same conversion of its error.

## How P151 is cut (85c, after this)

| What `tddy-daemon-rpc` still names | How it goes |
|---|---|
| The port traits and values of the project-home families, `automation_tools`, `metrics_tools`, `session_follow`, `start_options` | items to `tddy-tool-engine/api` |
| `delivery_route` | whole module to the interface, **engine-able**; the engine session tried it |
| `reach`, `lsp_root_tools` | `ReadReach` as a value of the interface; running a tool in it through the port below |
| `execute_*`, `terminal_keys` | one port, `ProjectHomeTools`, injected by the daemon |
| `read_only`, the role guard's lists, `project_home_offered_catalog` | `OfferedTools`, which the host already holds |
| `ExecToolServiceImpl`, `build_exec_tool_entry` in `families.rs` | the trait `ExecToolHandler` to the interface; the daemon builds the service |
| `test_util.rs` and about eleven suites that use the real engine | a double, or `whole/` |

About 4/5. It deletes `P151.json`.

## Decisions

Taken by the planning agent, 2027-01-02.

1. **A library, not more types in the interface.** The alternative was to put the values and nine port traits of these families in `api/` and inject their functions: about 20 more methods on a
   port, and no module moved. These families do no I/O of their own and hold no state.
2. **The class `library` can be questioned**: `work_queue_access` says who may use a queue. `tddy-worktree-service/rules` is the precedent, with rules of the same kind. If the orchestrator
   disagrees, the other choice is a deep module of its own, which does not help P151, so this should be settled before the build.
3. **A contract part for two small types.** The alternative was to keep them in `session-tools`, one part fewer, but then `tddy-model-registry` and three others rebuild on every edit of a work tool.
4. **Small families beside the work queue are included.** They are in the same state, and leaving seven behind would leave 85c seven more things to port.
5. **Self-review of the contract:** no row is claimed and none is deleted.

## Green wave

After #1732 and #1718. 85c follows it.
