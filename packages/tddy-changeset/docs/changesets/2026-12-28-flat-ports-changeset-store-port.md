# 2026-12-28 — The changeset store moves behind the `:api` (`#flat-ports` 13/16)

**Type:** Architecture Change

- The `:api` gains a `store` module: the `changeset.yaml` reads and writes
  (`read_changeset_on`, `write_changeset_on`, `write_changeset_atomic_on`,
  `ensure_changeset_recipe_on`), the stack a session owns (`read_session_stack`,
  `update_stack_atomic`, `link_work_item_to_session`, `resolve_stack_node_branch`,
  `read_stack_with_resolved_branches`, `sync_stack_node_from_child`), the session-directory
  creators, the `WorkQueueGraph` trait and the `SessionLifecycleBootstrap` trait — every disk
  reach through the `Fs` port, every error the store interface's `WorkflowError`. This crate
  re-exports every moved item at the old module path, so no caller path changed.
- `get_session_for_tag` and `update_state` become the format library's model functions (pure
  over the record values, error-free); `validate_workflow_branch_intent` moves to the format
  library's `branch_worktree_intent`, re-exported here. The plan resolution and the
  graph-context merge, which name the graph, stay in the implementation.
- `WorkQueueGraph`'s implementation moved with the trait into the `:api`'s store (a crate owning
  neither trait nor type cannot implement one for the other); this crate implements it over the
  format library's type.
- `SessionLifecycleBootstrap` moves as a trait into the `:api`'s store; the production default
  `UnifiedSessionTreeBootstrap` stays here for wiring to construct.
- The deep callers (`tddy-presenter`, `tddy-session-actions`, `tddy-session-worktree`,
  `tddy-workflow-engine`) reach the store through the `:api`; the rows P216, P244, P340 and
  P398 are gone from `tools/flat-dependencies/allowlist.json` and `MAY_STAY`, and the guard is
  green.
- The three tests whose subject is `merge_persisted_workflow_into_context`
  (`branch_worktree_intent_red`, `changeset_demo_workflow_acceptance`,
  `post_workflow_pr_elicitation_merge_red`) moved here from `tddy-workflow-engine`'s suite —
  they exercise only that function, the store and the graph `Context`, never the engine.
