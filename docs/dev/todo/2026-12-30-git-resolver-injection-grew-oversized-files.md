# 2026-12-30 — Passing the git resolver grew two over-budget files

**Category:** Deferred from `#flat-t4` 39
**Source:** PR #1611, `/pr-wrap` file-length gate

- `packages/tddy-daemon-rpc/src/exec_tool/work_item_git_tools/git_work.rs`: 554 → 562 production lines
- `packages/tddy-daemon-rpc/src/project/coordinate_handlers.rs`: 512 → 513 production lines

Both budgets are 500. The growth is the resolver field and parameters. Not split here: the RPC stack
(`#flat-t4` n83 to n86) edits the same files, and a split now would turn each of those into a
conflict. Each file's measurement is in `packages/tddy-daemon-rpc/docs/code-issues/`.
