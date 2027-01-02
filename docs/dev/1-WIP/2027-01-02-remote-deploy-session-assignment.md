# Changeset: The operator assigns deployment profiles to a session

**Date**: 2027-01-02
**Status**: 🚧 In Progress
**Type**: Feature
**PR**: #1756 (draft) · **Work-queue item**: n202 · **Complexity**: 4 — an assignment store on the session's host, two RPCs, a new inspector tab, a picker in the new-session dialog, grant and revoke across hosts
**Snapshot mode:** full
**Planned PR title**: `feat(deploy,session-web): the operator assigns deployment profiles to a session (#remote-deploy 4/8)`
**Planned branch**: `feature/remote-deploy/session-assignment`

## Initial Discovery

[`2027-01-02-remote-deploy-session-assignment-initial-discovery.md`](./2027-01-02-remote-deploy-session-assignment-initial-discovery.md)

## Affected packages

- `tddy-deploy`
- `tddy-service-interface`
- `tddy-host-service`
- `tddy-session-web`
- `tddy-session-create-web`
- `tddy-client-web`

## Related feature documentation

- PRD: [PRD-2027-01-02-remote-deploy-session-assignment.md](../../ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-session-assignment.md)
- [Screen sharing § iOS Simulator](../../ft/web/screen-sharing-sessions.md), [Background tasks](../../ft/daemon/background-tasks.md), [Remote managed worktree](../../ft/daemon/remote-managed-worktree.md), [Flat dependencies](../guides/flat-dependencies.md)

## Summary

In the session inspector's new **Deployments** tab — and in the new-session dialog — the operator picks profiles from any connected host for this session. So a session on mantas-udoo-ros can be given the Mac's iOS-simulator profile. Assigning writes a grant on the profile's host (n1) and records the assignment on the session's host. Unassigning revokes the grant.

## Responsibility

- `tddy-deploy`: `AssignmentStore` (`:api` port + file store under `<tddy data dir>/deploy-assignments/<session_id>.yaml`): the session's `{daemon_instance_id, profile_id}` list.
- `HostService.ListSessionDeployProfiles` and `SetSessionDeployProfiles` on the session's host.
- The web: the `deployments` inspector tab (`InspectorTabName` in `tddy-client-web`, `InspectorTabs` in `tddy-session-web`) with a picker over every connected host's profiles (n2's listing); the same picker in `NewSessionModal`, applied once `StartSession` returns the session id. Assign = `GrantDeployProfile` on the profile's host, then `SetSessionDeployProfiles`; unassign = `RevokeCrossHostGrant`, then `SetSessionDeployProfiles`.

## Boundaries

- No change to `StartSessionRequest` or the session-start path (#flat-t4 rewrites it): the dialog assigns right after the session starts.
- **Orchestrator-made assignment is n5's**: the StartSession / `work_item_spawn_session` argument and the orchestrator system-prompt guidance (elicit first) live in `tddy-tool-engine` and `tddy-agent-launch/src/project_home_prompt.md`, both behind the #1743 gate. Putting them here would gate this node too (planner decision, 2027-01-02, sent to the orchestrator).
- Stopping a session's running tasks for an unassigned profile is n5's (no tasks exist before it).
- No agent-facing listing (n5).

## Placement

**Streak:** `#remote-deploy` — n4 of 8
**Unit:** stack `cross-host-approval` — position 4 of 7 (n1 · n2 · n3 · **n4** · n5 · n7 · n8)
**Base:** `feature/remote-deploy/profiles-ui` (n3)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** consumes n1's grants and n2's listing; above n3 only by flattening (wave 2 tie)

**Gate:** **Pass 2 may start now** (orchestrator, 2027-01-02): no agent tool and no session-start path, so no #flat-t4 gate. To be re-checked at its pass 2 against #1743's file list (the session-start path is avoided by design).

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` cross-host-approval | `GrantDeployProfile`, `RevokeCrossHostGrant` | the web calls them on the profile's host on assign and unassign | change the grant store |
| `n2` profile-store | `ListDeployProfiles` | the picker lists every connected host's profiles | write or validate profiles |

## Draft PR contract

The first push of this PR — never its deliverable:

- The `AssignmentStore` port and file store, the two RPCs (generated Rust and TS), the inspector tab name, the tab and picker components (stubs). Bodies `// TODO(session-assignment): implement`.
- Failing tests below.

## Green wave

**Wave:** 2 of 4
**Greenable independently:** no — assign writes n1's grant and lists n2's profiles.
**Concurrent with:** n3
**Blocks:** n5
**Needs macOS to test:** no

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4   n2 ⇒ n3, n4   n4 ⇒ n5   n5 ⇒ n7, n8   (n6: standalone)

## Scope

- [ ] Everything under *Responsibility*, with the acceptance tests below green
- [ ] Docs: the PRD's acceptance criteria checked, package docs updated at wrap

## Technical changes

### State A

See the initial discovery (Exploration 1–3). In short: nothing of this node exists; the reused pieces are named in *Responsibility* with their current locations.

### State B

*Responsibility*, implemented and tested.

### Delta

Per package, as listed in *Affected packages*: each gets the part of *Responsibility* that names it.

## Implementation milestones

- [ ] Contract commit (pass 2): surface + failing tests, verified failing on CI
- [ ] Green: every acceptance test passes, scoped to this node's packages
- [ ] Wrap: docs, code-issue gate, PR ready

## Testing plan

Integration tests at the crate boundary with in-memory transports (room testkit, in-memory RPC backends), stub executables on a test `PATH` for `xcrun`/`adb` (warmed once: a fresh script's first exec is slow on macOS), and Cypress component tests with `mountWithRpc` + `anInMemoryRpcBackend` for web. No real device on CI; any real-device test is `#[ignore]`d and named as such.

## Acceptance tests

**`packages/tddy-deploy/tests/session_assignment_acceptance.rs`**

| Test | Validates |
|---|---|
| `a_sessions_assignments_are_stored_and_listed` | round trip |
| `assignments_survive_a_new_store` | persisted |
| `setting_assignments_replaces_the_previous_list` | set semantics; an empty list leaves no file |
| `a_session_id_that_is_not_a_plain_name_is_refused` | no path escapes the store's directory |

**`packages/tddy-host-service/tests/session_deploy_profiles_rpc.rs`**

| Test | Validates |
|---|---|
| `the_host_service_sets_and_lists_a_sessions_profiles` | the RPCs; a session id that is not a plain name is `invalid_argument` |

**`packages/tddy-session-web/cypress/component/SessionDeploymentsTab.cy.tsx`**

| Test | Validates |
|---|---|
| `lists profiles of every connected host and the ones assigned` | the picker |
| `assigning grants on the profile's host and records the assignment` | GrantDeployProfile → SetSessionDeployProfiles |
| `unassigning revokes the grant and records the removal` | RevokeCrossHostGrant → SetSessionDeployProfiles |

**`packages/tddy-session-create-web/cypress/component/NewSessionModalDeployments.cy.tsx`**

| Test | Validates |
|---|---|
| `assigns the picked profiles once the session has started` | at creation, through the hand-off's `onSucceeded` |
| `starts without assigning anything when no profile is picked` | no empty grant or set |

## Technical debt & production readiness

_(populated during development)_

## Decisions & trade-offs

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

### Contract decisions (pass 2, 2027-01-02)

- **An assignment records its grant id** (`SessionProfileRef` / `SessionDeployProfile`: `daemon_instance_id`, `profile_id`, `grant_id`), so unassigning revokes that exact grant on the profile's host, with no `ListCrossHostGrants` lookup.
- **The picker and `applyDeployProfiles` live in `tddy-session-create-web`.** `tddy-session-web` already depends on it, and neither depends on `tddy-hosts-web` for this, so no new package edge is added.
  - `applyDeployProfiles` grants the new picks, revokes the dropped ones, and then sets the list. A failed grant rejects before the list is written, so the record never names an unissued grant.
- **The dialog assigns through `HandOffArgs.onSucceeded(sessionId)`.** The dialog closes once the start has its task, before the session id exists, and the hand-off provider runs `onSucceeded` after that, as the Shell start already does for its terminal. `StartSessionRequest` is unchanged.
- **The store refuses a session id that is not a plain name** (`[A-Za-z0-9_-]{1,128}` → `InvalidInput`; over RPC, `invalid_argument`), so a crafted id cannot write outside `deploy-assignments/`.
- **`deployments` is added to `INSPECTOR_TAB_NAMES`** (after `files`). `[G]` is left:
  - the strip button `sessions-inspector-tab-deployments`;
  - mapping the tab to `SessionDeploymentsTab` in the inspector drawer;
  - rendering `DeployProfilePicker` in `NewSessionModal`;
  - wiring `FileAssignmentStore` over `<tddy data dir>/deploy-assignments` in `tddy-daemon`.
- **Both RPCs are operator only**, like n2's. An agent never sees or sets its own assignments here; the agent-facing listing is n5's.
- **6e self-review:** every PRD criterion maps to a test above, and each fails on this node's `TODO(session-assignment)` stubs:
  - the store bodies are `todo!()`;
  - the RPCs return `unimplemented`;
  - the components `return null`;
  - `applyDeployProfiles` throws.

  Red is verified on CI once a slot is named.

## Refactoring needed

_(populated during validation)_

## Validation results

_(populated by the validation commands)_

## TODO

- [x] Record initial discovery (`2027-01-02-remote-deploy-session-assignment-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] Decision recorded — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`scripts/bazel-lint.sh //packages/{package}:all`, `scripts/bazel-lint.sh --fix-format`)
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
