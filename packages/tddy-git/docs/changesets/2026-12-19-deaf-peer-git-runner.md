# 2026-12-19 — One bounded runner owns every remote git operation (#deaf-peer 1/5, PR #1257)

- New module `remote_process.rs`: `remote_git_command` (closed stdin,
  `GIT_TERMINAL_PROMPT=0`, batch-mode `GIT_SSH_COMMAND` on the settled and the ambient path),
  `run_bounded_remote_git` / `run_bounded_remote_git_within` (own session via `setsid`, piped
  output drained on reader threads, process-group SIGKILL at the bound, then reap; the error is
  `<what>: no answer within <N> s — killed`), `set_git_network_timeout` /
  `git_network_timeout` over a `OnceLock`, `DEFAULT_GIT_NETWORK_TIMEOUT` (300 s). New `libc`
  dependency for `setsid`/`kill`.
- Every remote op in `remote.rs` (fetches, pushes, `resolve_default_integration_base_ref*`)
  re-routed from `.output()` to the runner; `remote.rs` net −5 lines (630 production lines —
  still over budget, see `../code-issues/oversized-file-remote.md`).

Cross-package: [docs/dev/changesets/2026-12-19-deaf-peer-git-runner.md](../../../../docs/dev/changesets/2026-12-19-deaf-peer-git-runner.md)
