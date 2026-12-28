# 2026-12-28 — The flat-dependency allowlist is one file per row

**Type:** Refactor

## What changed

`tools/flat-dependencies/allowlist.json` is gone. Its rows are one file each under
`tools/flat-dependencies/allowlist/` — `P440.json` holds the row `P440` — byte-equal to the row once parsed; the
file's `description` and `schema_version` moved into [`allowlist/README.md`](../../tools/flat-dependencies/allowlist/README.md).
The guard (`guard.py`) reads every `*.json` of that directory, sorted by row, ignores the README, and a file whose
name is not its row's is an error.

`MAY_STAY` in `tools/flat-dependencies/guard_test.py` is renamed `LOCKED_ROWS`, content unchanged, and is now the
frozen lock: it is never edited again. The lock test checks that every row file's `(row, from, to)` is locked instead
of set equality, so cutting a row — deleting its file — passes the lock. `guard.py` no longer reports a locked row
that has no row file; a new row, a renamed row or a changed edge still fails.

`tools/flat-dependencies/BUILD.bazel` ships the row files as data of `guard_test` (`ALLOWLIST` names the directory
through its README), and the procedures of [`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md)
now say: cutting a row is deleting `tools/flat-dependencies/allowlist/<row>.json`.

## Why

About 20 open flat-dependency PRs each delete a row, and adjacent deletions in `allowlist.json` and `MAY_STAY`
conflicted, so every landing turned other ready PRs DIRTY and cost a full CI rerun. Measured over the 119 unrelated
pairs of open PRs: 71 conflict on these two files, and for 27 they are the only conflict. One file per row removes
the shared edit point: two PRs cutting different rows can no longer conflict on the allowlist, and no PR edits a
shared lock to cut a row.
