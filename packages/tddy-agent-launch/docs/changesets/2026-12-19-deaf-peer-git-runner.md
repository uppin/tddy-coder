# 2026-12-19 — Start-path stack-parent resolution runs off the worker (#deaf-peer 1/5, PR #1257)

- The local route of `resolve_chain_base_ref_status` in `svc_pr_status_for_caller.rs` awaits
  `resolve_chain_base_ref_off_worker` instead of the blocking resolve.

Cross-package: [docs/dev/changesets/2026-12-19-deaf-peer-git-runner.md](../../../../docs/dev/changesets/2026-12-19-deaf-peer-git-runner.md)
