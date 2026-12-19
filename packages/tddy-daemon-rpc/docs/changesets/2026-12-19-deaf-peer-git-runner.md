# 2026-12-19 — `ResolveWorkItemBase` resolves off the async worker (#deaf-peer 1/5, PR #1257)

- `work_queue/branch_reads.rs` awaits `resolve_chain_base_ref_off_worker` instead of calling
  the blocking resolve inline, so a fetch that waits out the network bound costs a
  blocking-pool thread, not the RPC handler's worker.

Cross-package: [docs/dev/changesets/2026-12-19-deaf-peer-git-runner.md](../../../../docs/dev/changesets/2026-12-19-deaf-peer-git-runner.md)
