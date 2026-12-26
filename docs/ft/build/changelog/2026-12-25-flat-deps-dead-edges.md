# 2026-12-25 — 22 unused workspace dependencies removed (`#flat-deps` 3/15)

- Nine crates dropped dependencies on workspace crates their sources never name, and two more no longer list sibling crates as test inputs one by one, so a change in one of those rebuilds less. No behaviour change.
- The flat-dependency allowlist is down to 639 rows. Details: [cross-package changeset](../../../dev/changesets/2026-12-25-flat-deps-dead-edges.md).
