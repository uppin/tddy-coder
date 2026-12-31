# 2026-12-31 — Session `Lsp*` tools never get the host's extension languages

**Category:** Future enhancement
**Source:** PR #1632 (`#flat-t4` 42), found by reading

`tddy-daemon` hands the `Lsp*` executor `HostIndexedWorkspaces::rust_only`
(`packages/tddy-daemon/src/runtime/mount_host.rs`), so those tools answer "no index" on an
extension-only worktree that the code pane does serve. The code pane gets the same host's
`indexed_workspaces`, built over the installed extensions.

Handing the executor that shared `indexed_workspaces` would close the gap. It was deferred because it
changes what a session is offered, and #1632 is a dependency cut that changes no behaviour.
