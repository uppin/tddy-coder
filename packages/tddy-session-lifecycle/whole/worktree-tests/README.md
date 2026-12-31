# tddy-session-lifecycle-whole-worktree-tests

The suites of `tddy-session-lifecycle` that close, delete, cancel or start sessions whose worktrees are
removed, read or cut for real. A host under test is given `tddy-worktree-service`'s `GitHostWorktrees`, which the
lifecycle crate may not name. Fixtures stay in `../../tests` and are named with `#[path]`.

Tests only: no library, no binary.
