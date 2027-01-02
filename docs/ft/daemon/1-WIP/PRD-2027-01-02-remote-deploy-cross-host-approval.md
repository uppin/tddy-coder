# PRD: A host grants a session the use of its deployment profiles

**Date:** 2027-01-02
**Type:** Feature
**Streak:** `#remote-deploy` — n1 of 8
**Product area:** daemon

## Affected features

- [Screen sharing sessions § iOS Simulator](../../web/screen-sharing-sessions.md)
- [Background tasks](../background-tasks.md)
- [Remote managed worktree](../remote-managed-worktree.md)
- [LiveKit peer discovery](../livekit-peer-discovery.md)

## Summary

The host that owns a deployment profile decides which sessions may run it. A grant names the session, its host and the profile. `GrantDeployProfile` writes one, recording who granted it: the operator (an assignment in the UI) or an orchestrator session (an assignment it made in StartSession after asking the operator in its own session — n5). Grants are persisted on that host, listed on the Hosts screen with who granted them, and revocable. A run of a profile (n5) is refused unless a grant covers it.

## Background

The operator wants a session on one host (e.g. the Linux daemon mantas-udoo-ros) to deploy a custom-native Expo development build to a simulator or emulator on another host (the Mac), while Metro stays on the session's host; later the same machinery deploys server code to a directory on a host. Each daemon owns its deployment profiles — a command with a JSON Schema for its inputs and one for the output it reports on startup — and the operator assigns profiles from any connected host to a session. Every run is a tddy action and task, and the agent reads and queries those tasks' stdin/stdout/stderr/logs through tools. This node is one slice of that streak.

## Proposed changes

- `host.proto`: `CrossHostGrant {grant_id, requesting_session_id, requesting_daemon_instance_id, project_id, profile_id, granted_by, granted_at_unix_ms}` (`granted_by`: `operator` or the orchestrator session's id); `GrantDeployProfile`, `ListCrossHostGrants` and `RevokeCrossHostGrant`.
- A new module `tddy-host-service/src/deploy_grants.rs`: `grant`, `covers(session, daemon, profile)`, `grants`, `revoke`. One grant covers one session and one profile. The store is persisted per OS user under the tddy data dir.
- The `DeployGrants` port trait in `tddy-host-service`'s interface, so deep modules (n4, n5) ask through it and never link host-service.
- The web: a grants list on the host row, with who granted each and a Revoke action.

**Staying the same:**

- No profile store: a grant names a `profile_id` string; n2 owns profiles, and a grant for an unknown id is not this node's to refuse.
- **No host prompt and no approval card** (operator, 2027-01-02): an orchestrator asks the operator with an elicitation in its own session, driven by its system-prompt guidance (n5). The earlier contract's prompt kind, answer and card are removed by the rebuild.
- No project or until-revoked scopes: an assignment is per session, so a grant is too.

## Impact analysis

- **Users:** the operator sees and revokes grants on each host.
- **Technical:** packages `tddy-service-interface`, `tddy-host-service`, `tddy-hosts-web`, `tddy-client-web`.
- **Security:** the profile's host is the authority: it keeps the grants and refuses a run no grant covers.

## Acceptance criteria

- [ ] a grant covers its session and profile
- [ ] no grant covers nothing
- [ ] a grant does not cover another session
- [ ] a grant for one profile does not cover another profile
- [ ] a grant records who granted it
- [ ] a revoked grant no longer covers
- [ ] granting a held grant again keeps the one grant
- [ ] grants survive a daemon restart
- [ ] a grants file that cannot be parsed is an error not an empty store
- [ ] the host service grants lists and revokes
- [ ] lists a host's grants with who granted each and revokes one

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
