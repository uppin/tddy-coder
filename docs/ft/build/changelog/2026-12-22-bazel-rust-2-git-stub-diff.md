# 2026-12-22 — The stub git does diffs

`tddy-git-stub` now answers the diff, patch, ignore-rule and history-query contract: `diff` in every
format (unified hunks, `--stat`/`--shortstat`/`--numstat`/`--name-only`/`--name-status`, `--cached`,
`--relative`, rename detection, binary patches, function context, pathspecs), `apply` (binary and rename
patches included, and in directories that are not repositories), `check-ignore`, `merge-base`, `rev-list`,
`log`/`show` growth (`--not`/`--remotes`/`--all`, `--topo-order`, `--follow`, `--name-only`), `pack-refs`,
`count-objects`, and bare `read-tree`. Its index is git's binary v2 format and it reads `packed-refs`, so
cargo and libgit2 read a stub-made repository. Every `git-stub-diff` test marker is gone; tests that need
a merge verb moved to the `git-stub-merge` node, named at the marker.
