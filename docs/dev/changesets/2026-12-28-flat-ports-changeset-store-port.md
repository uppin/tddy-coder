# 2026-12-28 — Flat ports: the changeset store behind its `:api` (`#flat-ports` 13/16)

**Type:** Architecture Change

`#flat-ports` node p13, on top of p5 (`#1475`). Puts the changeset's file storage — the
`changeset.yaml` reads and writes, the stack a session owns, the session-directory creators, the
work-queue graph decisions and the lifecycle bootstrap — behind the changeset `:api`'s `store`
module, and moves the four deep callers onto it. Cuts the allowlist rows P216, P244, P340 and
P398 — behaviour unchanged, no new row, the guard green.

## What changed

- `packages/tddy-changeset/api` — the `:api` gains a `store` module: the changeset reads and
  writes (`read_changeset_on`, `write_changeset_on`, `write_changeset_atomic_on`,
  `ensure_changeset_recipe_on`), the stack a session owns (`read_session_stack`,
  `update_stack_atomic`, `link_work_item_to_session`, `resolve_stack_node_branch`,
  `read_stack_with_resolved_branches`, `sync_stack_node_from_child`), the session-directory
  creators, the `WorkQueueGraph` trait and the `SessionLifecycleBootstrap` trait. Every disk
  reach goes through the `Fs` port and every error is the store interface's `WorkflowError`.
  The implementation re-exports every moved item at the old module path, so `tddy-core` and the
  wiring crates are unchanged.
- `packages/tddy-changeset/format` — `get_session_for_tag` and `update_state` become the format
  library's model functions (pure over the record values, error-free), and
  `validate_workflow_branch_intent` moves to a `branch_worktree_intent` module of the format
  library; the plan resolution and the graph-context merge, which name the graph, stay in the
  implementation.
- `WorkQueueGraph`'s implementation moved with the trait into the `:api`'s store: a crate owning
  neither trait nor type cannot implement one for the other (E0117).
- `SessionLifecycleBootstrap` moves as a trait into the `:api`'s store; its production default
  `UnifiedSessionTreeBootstrap` stays in the implementation for wiring to construct.
- The callers moved onto the `:api` — production and tests both: `tddy-presenter` (P216),
  `tddy-session-actions` (P244), `tddy-session-worktree` (P340) and `tddy-workflow-engine`
  (P398). Their BUILD and Cargo deps switched; no signature changed anywhere, because the free
  functions travel the `Fs` port wiring already injects.
- The three tests whose subject is `merge_persisted_workflow_into_context`
  (`branch_worktree_intent_red`, `changeset_demo_workflow_acceptance`,
  `post_workflow_pr_elicitation_merge_red`) moved from `tddy-workflow-engine`'s suite to
  `tddy-changeset`'s: they exercise only that function, the store and the graph `Context`, never
  the engine. `use` lines only; no assertion changed.
- The rows are deleted from `tools/flat-dependencies/allowlist.json` and their `MAY_STAY` lines
  from `tools/flat-dependencies/guard_test.py`; `//tools/flat-dependencies:guard_test` is the
  acceptance test that turned green.

## Decisions

- The store is the `:api`'s `store` module of free functions over the `Fs` port, not a
  `SessionStore` trait implemented by `tddy-changeset` and injected by wiring: the four callers'
  tests would need a fake of the trait, and no row may hold that edge — a `library_for_tests`
  may not name an interface, a `contract` may not depend on one, and only wiring-class packages
  may implement the trait — while the contract's acceptance list keeps every test in its crate.
  The free functions travel the `Fs` port wiring already injects, so no new injection point
  anywhere. Alternatives considered: trait + moved test packages (redraws the contract's
  acceptance list), trait + fixtures fake (forbidden edge), trait wired only by callers that
  also hold the `Fs` for other uses (no cut).
- No `crates.json` row: the store is a new module of the existing `:api`, not a new part.
