# 2026-12-22 — Bazel: git-stub-diff

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 13/19 (`git-stub-diff`, #1323, on `git-stub-remotes`)

- **`tddy-git-stub` grows the diff, patch, ignore-rule and history-query contract:** `diff` in every format
  (unified hunks, `--stat`/`--shortstat`/`--numstat`/`--name-only`/`--name-status`, two-tree, `--cached`,
  `--relative`, `--no-renames`, rename detection, `--binary` GIT binary patches, function context,
  pathspecs, status pathspecs, subdirectory `ls-tree`, bare `read-tree`), `apply` (text, binary and rename
  patches, `--check`, `--3way` unchanged, and repo-less directories), `check-ignore`, `merge-base`,
  `rev-list`/`log` (`--left-right`/`--count`, `--not`/`--remotes`/`--all`, `--topo-order`, `--reverse`,
  `--follow`, pathspecs), `show --name-only`/`--name-status`, `rev-parse --abbrev-ref --symbolic-full-name`,
  `pack-refs --all` with packed-refs reads, `count-objects -v`, `update-index --index-info`, and binary
  shortstat for binary files. Refusals still exit 2 for everything else.
- **The index is git's binary v2 format** (legacy stub text indexes still read), and `packed-refs` is read
  and written, so cargo/libgit2 can read a stub-made repository and the stub can read a packed one.
- **Conformance:** new scenarios (`diffs`, `diff_relative`, `diff_rename`, `log_follow`, `packed_refs`,
  extended `log_forms`, `plumbing_objects`, `rev_parse_forms`, `status_porcelain`) recorded from real git by
  `record-goldens.sh`; cross-application probes applied a stub patch with real git and a git patch with the
  stub. The stub's hunk-placement for repeated lines can differ from git's (both valid patches) —
  `docs/dev/todo/2026-12-23-git-stub-diff-placement-fuzz.md`, seed 1087.
- **Markers:** every `host_git_until("git-stub-diff")` is gone (248 at the node's base: 198 tests now run on
  the stub, 50 moved to `git-stub-merge` with a one-line merge-verb reason — `merge-tree --write-tree`,
  `merge --ff-only`, rebase). Skill lesson 59.
