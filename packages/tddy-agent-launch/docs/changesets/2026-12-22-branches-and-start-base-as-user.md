# 2026-12-22 — Supervised start base-ref and primary-checkout reuse checks run as the session user

- Added `src/supervised_start_checks.rs`: `resolve_chain_base_ref_via_shell`,
  `the_primary_checkout_via_shell`, `primary_checkout_holder_via_shell`, and
  `resolved_spawned_branch`.
- Wired `svc_pr_status_for_caller.rs` (`resolve_chain_base_ref_status`,
  `refuse_a_held_primary_checkout`) and `cli_session_worktree.rs` to route git and canonicalization
  probes through `supervised_shell_for_user(os_user)` on supervised hosts (reducing both files'
  production line counts).
- Threaded `os_user` through `WorkItemBaseLookup` and `SpawnWorkQueueParent::chain_base_ref`.
- Added 4 integration tests in `tests/supervised_start_checks.rs`.
