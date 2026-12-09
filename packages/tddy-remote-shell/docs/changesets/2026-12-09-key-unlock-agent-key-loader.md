# 2026-12-09 — The local-child machinery is pub, for the OS-user shell

**Type:** Feature

`#key-unlock` node 1 (PR #1187). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-agent-key-loader.md).

`run_to_end`, `stream` and `ChildOutput` are exported, so `tddy-spawn`'s `OsUserShell`
reuses the deadline-, kill-on-drop- and observer-handling of every local-client transport instead
of duplicating it.
