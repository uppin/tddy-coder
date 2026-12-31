# 2026-12-31 — The stack tools reach the GitHub the host attaches

**Type:** Refactor

- `WorkQueueGithubClients` is the only way to GitHub and gains `client_without_credential` and
  `stack_membership`. `RealWorkQueueGithubClients` moved to `tddy-daemon`. With nothing attached, a call
  that needs GitHub is refused.
- `RpcHandlers::attach_stack_github` also reaches the work-queue RPCs (merge, repoint, graph, watchers).
- `is_rejected_credential` lives beside its one caller.
- The stack follower's unit tests use a scripted inbox.
- Rows `P135` and `P136` are cut.

Node n41 of `#flat-t4` (#1629).
