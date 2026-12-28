# The allowlist

One file per row: `P440.json` holds the row `P440`, and nothing else in this directory is data — this README is prose.

The file's JSON object is the row: `"row"` (its number), `"from"` and `"to"` (the edge it permits), and `"waits_for"`
when the row waits. `P` rows are edges of a program or library; `T` rows are edges that only tests have (`rust_test`
targets and `testonly` targets). Only deep module → deep module edges may stand here. The policy is
[docs/dev/guides/flat-dependencies.md](../../../docs/dev/guides/flat-dependencies.md) § Allowlist.

**The list may only shrink. A new row is forbidden.** The change that cuts an edge deletes the row's file,
`tools/flat-dependencies/allowlist/<row>.json`, in the same commit — the one file, and nothing else. Nobody edits
another file to cut a row, and `LOCKED_ROWS` in [`../guard_test.py`](../guard_test.py), the frozen lock of every row,
is never edited.

**The number of a deleted row is never used again.** The lock holds each row number with its edge, so a number given
to another edge fails the guard.

**`waits_for`** names the pull request that brings a crate of the row onto Bazel; until then the guard cannot see the
edge, and the row stands. When the crate arrives, the row is checked like any other.

The rows were `tools/flat-dependencies/allowlist.json` (with `schema_version` 2 and this README's second and fourth
paragraphs as its `description`) until the allowlist became one file per row.
