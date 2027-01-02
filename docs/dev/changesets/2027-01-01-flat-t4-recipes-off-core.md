# 2027-01-01 — The workflow recipes leave `tddy-core`

**Type:** Refactor (#1694, `#flat-t4` 68)

- `tddy-workflow-recipes` names the contracts, interfaces and library that own what it uses, and no longer depends on
  `tddy-core`. Row P400 is cut.
- Three ports give the recipes what they had from implementations: `GoalTasks` (the engine's interface; `build_graph`
  takes it), `SessionWorktreeSetup` (the session-worktree interface; recipes are constructed with it) and
  `RunnerHooks::on_enter_task`, which returns the task's output sinks for the runner to install.
- `AgentOutputSink` and `ProgressSink` are `tddy-workflow`'s. Helpers only the recipes used are in the recipes crate,
  and `append_session_and_update_state` is in `tddy-changeset/format`.
- No behaviour changes.
