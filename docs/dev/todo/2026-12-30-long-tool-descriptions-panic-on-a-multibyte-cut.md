# 2026-12-30 — A long tool description panics when the cut falls inside a character

**Category:** Known defect
**Source:** `#flat-t4` node 35 (#1600)

`truncate_description` in `tddy_changeset_format::agent_activity` slices at a byte offset
(`&s[..max_len.saturating_sub(1)]`), so a long `Bash` command or task description with a non-ASCII
character at the cut panics. `cut_on_a_char_boundary`, in the same crate, is the safe cut.

**Why deferred:** #1600 moves the function as part of a refactor and changes no behaviour. The fix
needs its own failing test.
