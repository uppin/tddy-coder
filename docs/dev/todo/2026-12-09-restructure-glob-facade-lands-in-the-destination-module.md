# 2026-12-09 — `move_item` writes its glob facade into the destination module's own file

**Category:** Tool defect (`tddy-tools restructure`)
**Source:** the `#key-unlock` agent-key-loader restructure (PR #1187, 2026-12-09)

`move_item` with `reexport: "glob"` is documented to leave `pub use <destination>::*;` **where the
items were** (the source module's file). When the items move into a module the same plan created
(one `move_item` carrying `name`, then further `move_item`s into it), the later operations' facades
are written into the **destination module's own file** instead, as `use crate::<name>::*;` — which
is `error[E0432]: unresolved import ... cannot glob-import a module into itself` and fails the
apply's compile gate with the edits left on disk.

Reproduced twice on 2026-12-09 (plans `tmp/key-loader-move-a.jsonl` and
`tmp/key-loader-move-a2.jsonl`, worktree `feature/key-unlock/agent-key-loader` at 05691c95f): the
facade for the op that *creates* the module lands correctly in the source file, and the facades of
the ops that move further items into the created module land in the created file.

Workaround found: move the items in a single `move_item` op (one contiguous run), or use
`reexport: "none"` when no outside caller needs the old path.

- **Claimed by:** none
