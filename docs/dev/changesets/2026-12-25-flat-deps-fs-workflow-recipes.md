# 2026-12-25 — Workflow recipes, discovery and coding-subagent take the filesystem port from their caller

**Type:** Architecture (flat dependencies)
**Branch:** `feature/flat-deps/fs-workflow-recipes` (stack `fs-contract`, 6 of 10)
**PR:** `#1381` (`#flat-deps` 11/15)
**Snapshot mode:** full

## Summary

Cuts three deep → deep edges to `tddy-fs` without changing behaviour. `tddy-workflow-recipes`, `tddy-discovery`
and `tddy-coding-subagent` depend on `tddy-fs-contract` (their tests on `tddy-fs-testing`) and build no filesystem:
the caller passes the port. The port is described in
[`filesystem-port.md`](../../../packages/tddy-fs/docs/filesystem-port.md).

## Technical changes

- **The `DiskFs` convenience forms are deleted** and the `_on` forms stay under their names (the artifact writer, the
  planning parser, the interview relays, the headless-conversation files, the agent-definition and harness-profile
  loaders, …). The workflow hooks take the port at construction, so their `with_fs` is gone.
- **The disk-reading recipes hold the port**: `TddRecipe::new(fs)`, and likewise `TddSmallRecipe`, `BugfixRecipe`,
  `GrillMeRecipe` and `MergePrRecipe`; `resolve_workflow_recipe_from_cli_name(name, fs)` takes it.
  `FreePromptingRecipe` and `ReviewRecipe` read nothing and stay unit structs. The `WorkflowRecipe` trait is
  unchanged.
- **Other constructors and functions that take the port**: `PlanTask::new`, `SpecializedAgentBackend::from_def`,
  `ToolExecutor::from_invoke_request`, `CodebaseAccess::local`, `resolve_agent_defs`, `coding_agent_defs_in`,
  `write_accounting_file`, `CodingAgentSession::start`/`start_over`/`start_headless`, `UsageReading` and
  `DeferredTurn`.
- `tddy-demo-vm-service` takes the port it reads `demo-plan.md` through from its host (`DemoVmState::fs`, a contract
  dependency): it had no `tddy-fs` edge and gains none.
- Callers that keep a `tddy-fs` row pass `DiskFs` until their own node. In `tddy-coder` they resolve recipes through
  one helper, `recipe::disk_recipe`.
- **New module**: `tddy-discovery/src/subagent/local_scan.rs` (the local `GREP` scan), so that `subagent.rs`, over
  the length budget, does not grow.
- **Rows deleted:** `P448`, `P469`, `P573`, from `tools/flat-dependencies/allowlist.json` and `MAY_STAY`.

## Numbers

| Metric | Before | After |
| --- | --- | --- |
| `P` rows | 550 | 547 |
| `T` rows | 68 | 68 |
| Deep fan-in of `tddy-fs` | 32 | 29 |

| File (production lines) | Before | With the port | After |
| --- | --- | --- | --- |
| `tddy-discovery/src/subagent.rs` | 2,158 | 2,172 | 2,107 |
| `tddy-coder/src/run.rs` | 2,326 | 2,338 | 2,325 |
| `tddy-discovery/src/subagent_runtime.rs` | 827 | 825 | 825 |
| `tddy-workflow-recipes/src/writer.rs` | 608 | 501 | 501 |

## Left open

- `tddy-workflow-recipes/src/writer.rs` is one line over the length budget
  ([record](../../../packages/tddy-workflow-recipes/docs/code-issues/oversized-file-writer.md)).
- `subagent.rs`, `run.rs` and `subagent_runtime.rs` stay over the budget; their `oversized-file` records carry the
  numbers.
