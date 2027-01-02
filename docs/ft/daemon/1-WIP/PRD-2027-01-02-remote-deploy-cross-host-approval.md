# PRD: The operator approves a cross-host action in the ui

**Date:** 2027-01-02
**Type:** Feature
**Streak:** `#remote-deploy` — n1 of 9
**Product area:** daemon

## Affected features

- [Screen sharing sessions § iOS Simulator](../../web/screen-sharing-sessions.md)
- [Background tasks](../background-tasks.md)
- [Remote managed worktree](../remote-managed-worktree.md)
- [LiveKit peer discovery](../livekit-peer-discovery.md)

## Summary

When a session on one host asks to set something up on another host, the host whose resources are touched raises an approval prompt to the operator. The operator allows it (for this session, this project, or until revoked) or declines it. Grants are stored on that host, and the Hosts screen lists them with a Revoke action.

## Background

The operator wants a session on one host (e.g. the Linux daemon mantas-udoo-ros) to deploy a custom-native Expo development build to a simulator or emulator on another host (the Mac), while Metro stays on the session's host; later the same machinery deploys server code to a directory on a host. Every cross-host setup is approved by the operator in the UI, every deployment runs as a tddy action and task, and the agent reads and queries those tasks' stdin/stdout/stderr/logs through tools. This node is one slice of that streak.

## Proposed changes

- `HOST_PROMPT_KIND_CROSS_HOST_APPROVAL` in `host.proto`, with its subject fields (requesting session, its host, project, action, target description) and a `CrossHostApprovalAnswer { scope }` answer (`SESSION`, `PROJECT`, `UNTIL_REVOKED`).
- `HostService.ListCrossHostGrants` and `HostService.RevokeCrossHostGrant`.
- A new module `tddy-host-service/src/cross_host_approval.rs`: `CrossHostApprovals::require(request)`. It returns the grant that covers the request, or raises one prompt through the existing host-prompt machinery, waits, and returns `Approved(grant)` / `Declined` / `Expired`. It also owns a grant store persisted per OS user under the tddy home.
- The `CrossHostApproval` port trait in `tddy-host-service`'s interface, so deep modules (n4 onwards) ask through it and never link host-service.
- The web: an approval card for the new prompt kind in the operator's prompt UI (allow with a scope, or decline), and a grants list with Revoke on the host row.

**Staying the same:**

- No deployment concept. The request names an *action* and a *target* as opaque, human-readable strings plus a stable `grant_key`. n4 decides what a deployment asks for.
- Same-host requests are not this node's to filter: `require` is called only for cross-host actions, and callers decide that (n4's test covers it).
- Does not touch `operator_prompt_store.rs` beyond registering the kind. That file is over budget (code issue, not claimed).

## Impact analysis

- **Users:** the operator answers a new kind of prompt and can revoke grants.
- **Technical:** packages `tddy-service-interface`, `tddy-host-service`, `tddy-hosts-web`, `tddy-client-web`.
- **Security:** the target host is the authority: it raises the approval and enforces it.

## Acceptance criteria

- [ ] an unapproved cross host action raises one prompt naming the session its host the action and the target
- [ ] approving with project scope lets the next action of that project through without a prompt
- [ ] a session scoped grant does not cover another session of the same project
- [ ] a declined prompt refuses the action and records no grant
- [ ] an unanswered prompt refuses the action as expired
- [ ] a revoked grant asks again
- [ ] grants survive a daemon restart
- [ ] shows the requesting session, its host, the action and the target
- [ ] allows with the chosen scope
- [ ] declines
- [ ] lists a host's grants and revokes one

## Decisions

- **Streak decomposition** (planner, confirmed by the orchestrator 2027-01-02): 9 nodes — one stack `cross-host-approval` (n1 · n2 · n4 · n5 · n6 · n7 · n8 · n9) and one standalone node (n3). Source: `plans/remote-expo-simulator-investigation.md` Part 3 on branch `investigate/remote-expo-simulator`. A sweep node is reserved at the stack's tail.
- **Interview answers taken as recommended** (non-blocking): approval for cross-host actions only (D2); default grant scope *this project* (D3); iOS binary built by hand on the Mac for now (D4); capabilities opt-in (D5); profiles stored on the target host (D6); deploy pipeline as a built-in daemon action kind (D7); activation argv through `render_argv` (D8); task tools for every session (D9); a chunked staging transfer first, SFTP replacing it at the stack's tail (D10 — so the SFTP contract can be written last while D1 is with the operator).
- **#flat-t4 gate** (orchestrator, 2027-01-02): every node with an agent tool (n3, n4–n9) is designed against the post-#1743 shape and cut only after #1738, 85c-1 and #1743 merge; n6 also waits for #1728; n1 and n2 start now, a rebase over #1740 accepted. **Rejected alternative:** cut every node now and rebase across #flat-t4 later — the streak's tools would add `tddy-daemon-rpc` → `tddy-tool-engine` code and guard rows that #1743 removes, and each tool node would carry a large conflict surface through the chain.
- **Verification** (orchestrator, operator rule): no local Bazel builds on the Mac; contracts are verified on CI (`#forcebuild` once per draft, a CI slot asked first); `[G]`/`[W]`/`[F]` run on the Linux host remote-loop.
- **Stack order n1 before n2** (orchestrator): both wave 1 with the same dependents; n1 (approval) first because neither node's pass 2 waits, and approval is the more general surface.
- **No `1-OVERVIEW.md` edit**: `docs/ft/daemon/` has no overview file; the PRD is linked from the changeset, and the wrap moves it into the feature doc.
