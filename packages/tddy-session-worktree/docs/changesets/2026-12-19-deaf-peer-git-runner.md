# 2026-12-19 — Chain-base resolution runs off the async worker (#deaf-peer 1/5, PR #1257)

- New module `chain_base_off_worker.rs`: `resolve_chain_base_ref_off_worker` wraps
  `session_chain::resolve_chain_base_ref` in `tokio::task::spawn_blocking` — same answers,
  same refusals; a `JoinError` becomes `"the chain-base resolution failed to finish: {e}"`.

Cross-package: [docs/dev/changesets/2026-12-19-deaf-peer-git-runner.md](../../../../docs/dev/changesets/2026-12-19-deaf-peer-git-runner.md)
