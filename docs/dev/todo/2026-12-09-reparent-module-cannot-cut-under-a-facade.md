# 2026-12-09 — `reparent_module` cannot cut a module whose parent re-exports it, and its `glob` re-points nothing

**Category:** Tool defect (`tddy-tools restructure`)
**Source:** the `#key-unlock` agent-key-loader restructure (PR #1187, 2026-12-09)

Two findings, hit in sequence while re-parenting a module out of `remote_agent_launch`
(worktree `feature/key-unlock/agent-key-loader` at 05691c95f):

1. `reparent_module` with `reexport: "none"` is refused as `this seam cannot be cut here:` when the
   old parent holds a facade `use` of the module (an earlier `extract_module` with `glob` had left
   `pub(crate) use login_run::*;` in it): the facade names the moved module and "cannot be
   re-pointed". The remedy the refusal gives ("write the path in full") covers a nested use *group*
   member, but here the blocking `use` is the facade line the engine itself had written.
2. With `reexport: "glob"` the same reparent applies — but glob re-points nothing, so callers whose
   **bodies** spell the old path (`crate::remote_agent_launch::target_login_run`) keep routing
   through the staying parent. A later cross-crate move of those callers is then refused
   (`still names tddy-agent-launch … naming tddy-agent-launch from there is a cycle`), and the only
   engine remedy left is `repoint_call` per call site.

Workaround found: `repoint_call` (single form) on each body site before the cross-crate move.

- **Claimed by:** none
