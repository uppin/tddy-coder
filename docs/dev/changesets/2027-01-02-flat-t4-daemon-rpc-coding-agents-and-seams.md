# 2027-01-02 — the daemon's RPC handlers off the coding-agent specs (#flat-t4 84a)

`tddy-daemon-rpc` reads coding agents through `tddy-coding-agent-specs/api` (row P126 cut). The seams row P128 needs are in place:
`repo_root_for_session` and `session_github_source` are in `tddy-changeset/api`, `session_work_queue_files` in its format library, and
`DaemonSessionHost` hands out `SessionWorktreeGit` (new, `tddy-session-worktree/api`), `SessionNames`, `LspExecutorLookup` and
`SessionRecords`. No behaviour change.
