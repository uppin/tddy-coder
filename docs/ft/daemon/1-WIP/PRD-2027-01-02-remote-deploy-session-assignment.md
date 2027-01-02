# PRD: The operator assigns deployment profiles to a session

**Date:** 2027-01-02
**Type:** Feature
**Streak:** `#remote-deploy` — n4 of 8
**Product area:** daemon

## Affected features

- [Screen sharing sessions § iOS Simulator](../../web/screen-sharing-sessions.md)
- [Background tasks](../background-tasks.md)
- [Remote managed worktree](../remote-managed-worktree.md)
- [LiveKit peer discovery](../livekit-peer-discovery.md)

## Summary

In the session inspector's new **Deployments** tab — and in the new-session dialog — the operator picks profiles from any connected host for this session. So a session on mantas-udoo-ros can be given the Mac's iOS-simulator profile. Assigning writes a grant on the profile's host (n1) and records the assignment on the session's host. Unassigning revokes the grant.

## Background

The operator wants a session on one host (e.g. the Linux daemon mantas-udoo-ros) to deploy a custom-native Expo development build to a simulator or emulator on another host (the Mac), while Metro stays on the session's host; later the same machinery deploys server code to a directory on a host. Each daemon owns its deployment profiles — a command with a JSON Schema for its inputs and one for the output it reports on startup — and the operator assigns profiles from any connected host to a session. Every run is a tddy action and task, and the agent reads and queries those tasks' stdin/stdout/stderr/logs through tools. This node is one slice of that streak.

## Proposed changes

- `tddy-deploy`: `AssignmentStore` (`:api` port + file store under `<tddy data dir>/deploy-assignments/<session_id>.yaml`): the session's `{daemon_instance_id, profile_id}` list.
- `HostService.ListSessionDeployProfiles` and `SetSessionDeployProfiles` on the session's host.
- The web: the `deployments` inspector tab (`InspectorTabName` in `tddy-client-web`, `InspectorTabs` in `tddy-session-web`) with a picker over every connected host's profiles (n2's listing); the same picker in `NewSessionModal`, applied once `StartSession` returns the session id. Assign = `GrantDeployProfile` on the profile's host, then `SetSessionDeployProfiles`; unassign = `RevokeCrossHostGrant`, then `SetSessionDeployProfiles`.

**Staying the same:**

- No change to `StartSessionRequest` or the session-start path (#flat-t4 rewrites it): the dialog assigns right after the session starts.
- **Orchestrator-made assignment is n5's**: the StartSession / `work_item_spawn_session` argument and the orchestrator system-prompt guidance (elicit first) live in `tddy-tool-engine` and `tddy-agent-launch/src/project_home_prompt.md`, both behind the #1743 gate. Putting them here would gate this node too (planner decision, 2027-01-02, sent to the orchestrator).
- Stopping a session's running tasks for an unassigned profile is n5's (no tasks exist before it).
- No agent-facing listing (n5).

## Impact analysis

- **Users:** the operator assigns profiles to a session in a new inspector tab and the new-session dialog.
- **Technical:** packages `tddy-deploy`, `tddy-service-interface`, `tddy-host-service`, `tddy-session-web`, `tddy-session-create-web`, `tddy-client-web`.
- **Security:** the profile's host is the authority: it keeps the grants and refuses a run no grant covers.

## Acceptance criteria

- [ ] a sessions assignments are stored and listed
- [ ] assignments survive a new store
- [ ] setting assignments replaces the previous list
- [ ] a session id that is not a plain name is refused
- [ ] the host service sets and lists a sessions profiles
- [ ] lists profiles of every connected host and the ones assigned
- [ ] assigning grants on the profile's host and records the assignment
- [ ] unassigning revokes the grant and records the removal
- [ ] assigns the picked profiles once the session has started
- [ ] starts without assigning anything when no profile is picked

## Decisions

- **Re-plan** (operator, relayed by the orchestrator 2027-01-02): deployment profiles are defined and owned by each daemon and persisted on its filesystem, managed from a new menu item in the UI, declared with a JSON Schema for the input arguments and one for the output reported on startup, and assigned to a session by the operator in an inspector tab (and at creation); an orchestrator can assign them when it starts a session. This replaces the first pass-1 plan (agents created profiles on a target host after a cross-host approval).
- **Streak decomposition after the re-plan** (planner, accepted by the orchestrator 2027-01-02): 8 nodes — one stack `cross-host-approval` (n1 grants · n2 profile-store · n3 profiles-ui · n4 session-assignment · n5 deploy-run · n7 dev-server-route · n8 sftp-transfer) and one standalone node (n6 task-back-channel). A sweep node is reserved at the stack's tail. **Dropped:** deploy-targets (#1748 closed; device listing recorded as a todo), deploy-activation (assignment replaces it), deploy-capture (a device log is a `service` profile read through the task tools). **#1746 kept**, reshaped into n1 and rebuilt as docs + contract.
- **Profile model** (planner, accepted): makers-lt's host-side profile (`~/.maker-build/profiles/<name>.yaml`: `targetDir`, `environment`, `runner`) joined with tddy's session-action manifest (`command`, `input_schema`, `output_schema`). YAML under `<tddy data dir>/deploy-profiles/`; runners `script` and `service` (no systemd or docker yet); startup output is the JSON the runner writes to `$TDDY_DEPLOY_OUTPUT`, validated against `output_schema`; a `service` runner counts as started once it writes it. Schema keywords `x-tddy-transfer` (file or directory inputs moved into `target_dir`) and `x-tddy-route` (a session-host port proxied to the profile's host). Sources: makers-lt `maker-build/maker-build/src/deployment/deployer.ts:12`, `deploy.ts:164`, `docs/ft/maker-build/remote-deployment.md`; tddy `packages/tddy-actions/api/convert.rs:14`, `packages/tddy-actions/src/pipeline.rs:135`.
- **Authoring** (orchestrator, 2027-01-02): profiles are authored only by the operator, in the UI or in the file on the host. Agents list and run the profiles assigned to their session, never author them, and never see a profile's `environment`.
- **Approval** (operator, 2027-01-02): no prompt on the profile's host. An orchestrator that assigns profiles asks the operator first with an elicitation in its own session, driven by its system-prompt guidance. The profile's host enforces grants: a run is refused unless a grant covers the session and the profile. StartSession does not refuse an orchestrator assignment without a recorded approval (see n5).
- **Mid-session changes** (orchestrator, 2027-01-02): assignments can change from the inspector tab; unassigning revokes the grant and stops that session's tasks for the profile.
- **#flat-t4 gate** (orchestrator, 2027-01-02): every node with an agent tool or a session-start change (n5, n6, n7, n8) is designed against the post-#1743 shape and cut only after #1738, #1747 (85c-1) and #1743 merge. n1–n4 add no agent tool and stay off the session-start path, so they start now. **Rejected alternative:** cut every node now and rebase across #flat-t4 later — the tools would add `tddy-daemon-rpc` → `tddy-tool-engine` code and guard rows that #1743 removes.
- **Transfer** (D10, accepted): a chunked staging forward behind an `ArtifactTransfer` port first (n5); SFTP replaces it at the stack's tail (n8), whose contract is written last while D1 (the server library) is with the operator.
- **Verification** (orchestrator, operator rule): no local Bazel builds on the Mac; contracts are verified on CI (`#forcebuild` once per draft, a CI slot asked first); `[G]`/`[W]`/`[F]` run on the Linux host remote-loop.
- **No `1-OVERVIEW.md` edit**: `docs/ft/daemon/` has no overview file; the PRD is linked from the changeset, and the wrap moves it into the feature doc.
