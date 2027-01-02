# Changeset: The operator manages each host's deployment profiles

**Date**: 2027-01-02
**Status**: 🚧 In Progress
**Type**: Feature
**PR**: #1755 (draft) · **Work-queue item**: n201 · **Complexity**: 3 — a new menu entry and page, a per-host list and an editor with schema text fields; web only, over n2's RPCs
**Snapshot mode:** full
**Planned PR title**: `feat(hosts-web,web): the operator manages each host's deployment profiles (#remote-deploy 3/8)`
**Planned branch**: `feature/remote-deploy/profiles-ui`

## Initial Discovery

[`2027-01-02-remote-deploy-profiles-ui-initial-discovery.md`](./2027-01-02-remote-deploy-profiles-ui-initial-discovery.md)

## Affected packages

- `tddy-hosts-web`
- `tddy-web`
- `tddy-client-web`

## Related feature documentation

- PRD: [PRD-2027-01-02-remote-deploy-profiles-ui.md](../../ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-profiles-ui.md)
- [Screen sharing § iOS Simulator](../../ft/web/screen-sharing-sessions.md), [Background tasks](../../ft/daemon/background-tasks.md), [Remote managed worktree](../../ft/daemon/remote-managed-worktree.md), [Flat dependencies](../guides/flat-dependencies.md)

## Summary

A new **Deployment profiles** entry in the app menu opens a page listing the profiles of every connected host. The operator creates, edits and deletes a profile on a chosen host: name, summary, runner, command, target directory, environment (values masked), input schema and output schema. The daemon validates on save, and its error is shown next to the field it names.

## Responsibility

- The menu entry **Deployment profiles** (`shell-menu-deploy-profiles` in `packages/tddy-web/src/components/shell/DaemonNavMenu.tsx`) navigating to `/deploy-profiles` (`DEPLOY_PROFILES_ROUTE` / `isDeployProfilesPath` in `packages/tddy-web/src/routing/appRoutes.ts`), routed in `packages/tddy-web/src/app/App.tsx` to `DeployProfilesAppPage` (the `AppShell` around the hosts-web container, as `HostsAppPage` is).
- In `tddy-hosts-web`: `DeployProfilesContent` — `ListKnownHosts` on the serving daemon, then `ListDeployProfiles` per **online** host (offline hosts are listed without a call), profiles grouped by host, an invalid profile shown with its reason, Delete behind a confirmation — and `DeployProfileEditor` (the fields above; `command` one argv item per line; environment values in password inputs; the schemas as JSON text parsed before save; `PutDeployProfile`'s refusal shown next to the field it names).
- Calls n2's four RPCs per host through `useDaemonClient(HostService)`, addressed by `daemon_instance_id`.

## Boundaries

- No assignment to sessions (n4).
- No schema builder UI: the schemas are edited as JSON text. A form builder is future work.
- No profile on a host that is not connected.

## Placement

**Streak:** `#remote-deploy` — n3 of 8
**Unit:** stack `cross-host-approval` — position 3 of 7 (n1 · n2 · **n3** · n4 · n5 · n7 · n8)
**Base:** `feature/remote-deploy/profile-store` (n2)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** consumes n2's RPCs; below n4 only by flattening (wave 2 tie)

**Gate:** **Pass 2 may start now** (orchestrator, 2027-01-02): no agent tool and no session-start path, so no #flat-t4 gate.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n2` profile-store | `List/Get/Put/DeleteDeployProfile`, validation errors | the page and editor call them per host and show the errors | validate schemas or write files |

## Draft PR contract

The first push of this PR — never its deliverable:

- The page and editor components (stubs rendering their test ids), the menu entry, the route. `// TODO(profiles-ui): implement`.
- Failing Cypress component specs below.

## Green wave

**Wave:** 2 of 4
**Greenable independently:** no — every spec drives n2's RPCs (through the in-memory backend, but their shapes are n2's behaviour).
**Concurrent with:** n4
**Blocks:** nothing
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

**`packages/tddy-hosts-web/cypress/component/DeployProfilesPage.cy.tsx`**

| Test | Validates |
|---|---|
| `lists each connected host's profiles` | per-host listing; an offline host is not called |
| `shows an invalid profile with its reason` | no silent drop |
| `deletes a profile after confirmation` | DeleteDeployProfile |

**`packages/tddy-hosts-web/cypress/component/DeployProfileEditor.cy.tsx`**

| Test | Validates |
|---|---|
| `creates a profile on the chosen host` | PutDeployProfile with every field |
| `shows the daemon's validation error next to the input schema` | server errors surfaced |
| `masks environment values` | secrets stay hidden |
| `refuses a schema that is not JSON before saving` | client-side parse |

**`packages/tddy-web/cypress/component/DaemonNavMenuDeployProfiles.cy.tsx`**

| Test | Validates |
|---|---|
| `renders the shell-menu-deploy-profiles menu item` | the new menu entry |
| `clicking shell-menu-deploy-profiles navigates to /deploy-profiles` | its route |

**`packages/tddy-web/src/routing/appRoutes.test.ts`** (a new `describe`)

| Test | Validates |
|---|---|
| `recognises /deploy-profiles as the deployment profiles path` | `isDeployProfilesPath` |
| `does not match /hosts as the deployment profiles path` | no overlap with Hosts |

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

- **The screen is a data container in `tddy-hosts-web`** (`DeployProfilesContent`), wrapped by a thin `DeployProfilesAppPage` in `tddy-web`, the same split as `HostsContent` and `HostsAppPage`. The menu and its route stay in `tddy-web`, because the shell belongs to `tddy-web`.
- **Hosts come from `ListKnownHosts` on the serving daemon.** Only **online** hosts are asked for their profiles, so an offline host costs no failed RPC; it is listed with no profiles. The spec pins that by checking which hosts were asked.
- **The editor takes `daemonInstanceId` and an optional `profile`**, with no host picker inside it: the page opens it from a host's row or its *New profile* action. `onSaved` fires only when the daemon answered `saved: true`.
- **Test ids are `deploy-profile-editor-<field>`** (`id`, `name`, `runner`, `command`, `target-dir`, `input-schema`, `output-schema`, `env-value-<KEY>`, `save`, `input-schema-error`), and `deploy-profiles-delete-<host>-<profile>` / `deploy-profiles-delete-confirm`. `[G]` keeps them, or changes them in the specs too and records why.
- **Left to `[G]`:** routing `isDeployProfilesPath` to `DeployProfilesAppPage` in `App.tsx`.
- **6e self-review:** every PRD acceptance criterion maps to a spec above.
  - The 9 Cypress specs fail on the stubs (`return null`, no menu item).
  - The two route tests that check the predicate fail on `isDeployProfilesPath` returning `false`. `DEPLOY_PROFILES_ROUTE is /deploy-profiles` passes by design.
  - Red is verified on CI once a slot is named; there is no local Bazel on the Mac.

## Refactoring needed

_(populated during validation)_

## Validation results

_(populated by the validation commands)_

## TODO

- [x] Record initial discovery (`2027-01-02-remote-deploy-profiles-ui-initial-discovery.md`)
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
