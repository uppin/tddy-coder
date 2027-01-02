# Changeset: A host grants a session the use of its deployment profiles

**Date**: 2027-01-02
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 3 — proto change, a new host-service module with a persisted grant store, three RPCs and a grants list in the web; three packages plus generated clients
**Snapshot mode:** full
**Planned PR title**: `feat(host-service,hosts-web): a host grants a session the use of its deployment profiles (#remote-deploy 1/8)`
**Planned branch**: `feature/remote-deploy/cross-host-approval`
**PR**: #1746 (draft) · **Work-queue item**: n191

## Initial Discovery

[`2027-01-02-remote-deploy-cross-host-approval-initial-discovery.md`](./2027-01-02-remote-deploy-cross-host-approval-initial-discovery.md)

## Prerequisites

| Record | Verdict |
|---|---|
| [`2026-09-23-a-learned-peer-signing-key-is-never-revoked.md`](../todo/2026-09-23-a-learned-peer-signing-key-is-never-revoked.md) | **unrelated to the fix, noted** — a grant keys on the requesting session, host and profile, never on a peer key. Reference only |

## Affected packages

- `tddy-service-interface`
- `tddy-host-service`
- `tddy-hosts-web`
- `tddy-client-web`

## Related feature documentation

- PRD: [PRD-2027-01-02-remote-deploy-cross-host-approval.md](../../ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-cross-host-approval.md)
- [Screen sharing § iOS Simulator](../../ft/web/screen-sharing-sessions.md), [Background tasks](../../ft/daemon/background-tasks.md), [Remote managed worktree](../../ft/daemon/remote-managed-worktree.md), [Flat dependencies](../guides/flat-dependencies.md)

## Summary

The host that owns a deployment profile decides which sessions may run it. A grant names the session, its host and the profile. `GrantDeployProfile` writes one, recording who granted it: the operator (an assignment in the UI) or an orchestrator session (an assignment it made in StartSession after asking the operator in its own session — n5). Grants are persisted on that host, listed on the Hosts screen with who granted them, and revocable. A run of a profile (n5) is refused unless a grant covers it.

## Responsibility

- `host.proto`: `CrossHostGrant {grant_id, requesting_session_id, requesting_daemon_instance_id, project_id, profile_id, granted_by, granted_at_unix_ms}` (`granted_by`: `operator` or the orchestrator session's id); `GrantDeployProfile`, `ListCrossHostGrants` and `RevokeCrossHostGrant`.
- A new module `tddy-host-service/src/deploy_grants.rs`: `grant`, `covers(session, daemon, profile)`, `grants`, `revoke`. One grant covers one session and one profile. The store is persisted per OS user under the tddy data dir.
- The `DeployGrants` port trait in `tddy-host-service`'s interface, so deep modules (n4, n5) ask through it and never link host-service.
- The web: a grants list on the host row, with who granted each and a Revoke action.

## Boundaries

- No profile store: a grant names a `profile_id` string; n2 owns profiles, and a grant for an unknown id is not this node's to refuse.
- **No host prompt and no approval card** (operator, 2027-01-02): an orchestrator asks the operator with an elicitation in its own session, driven by its system-prompt guidance (n5). The earlier contract's prompt kind, answer and card are removed by the rebuild.
- No project or until-revoked scopes: an assignment is per session, so a grant is too.

## Placement

**Streak:** `#remote-deploy` — n1 of 8
**Unit:** stack `cross-host-approval` — position 1 of 7 (**n1** · n2 · n3 · n4 · n5 · n7 · n8)
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** root of the one connected group: n4 needs its grants, and the group is flattened into one line

**Gate:** **Pass 2 may start now** (orchestrator, 2027-01-02): no agent tool and no session-start path, so no #flat-t4 gate. A rebase over #1740 (host-service) is acceptable.

## Dependencies

This node depends on no node of the streak.

## Draft PR contract

The first push of this PR — never its deliverable:

- `host.proto`: the grant and the three RPCs (generated Rust and TS).
- `tddy_host_service::deploy_grants::{DeployGrantStore, GrantRequest, GrantedBy, CrossHostGrant}` and the `DeployGrants` trait in the interface, bodies `// TODO(cross-host-approval): implement`.
- Failing tests: `packages/tddy-host-service/tests/deploy_grants_acceptance.rs` (below) and the Cypress component spec.
- **Rebuilt** at the re-plan (orchestrator, 2027-01-02): the branch is rewritten as docs + contract (2 commits, leased push) over the earlier cross-host-action contract, which no `[G]` work had built on.

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes — the tests drive the grant store over a temp directory and the RPCs through the in-memory adapter; the web spec uses `mountWithClients` + `anInMemoryRpcBackend`.
**Concurrent with:** n2, n6
**Blocks:** n4 (assigning a profile writes a grant), n5 (a run checks `covers`)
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

**`packages/tddy-host-service/tests/deploy_grants_acceptance.rs`**

| Test | Validates |
|---|---|
| `a_grant_covers_its_session_and_profile` | the grant |
| `no_grant_covers_nothing` | deny by default |
| `a_grant_does_not_cover_another_session` | per session |
| `a_grant_for_one_profile_does_not_cover_another_profile` | per profile |
| `a_grant_records_who_granted_it` | operator or orchestrator session |
| `a_revoked_grant_no_longer_covers` | Revoke takes effect at once |
| `granting_a_held_grant_again_keeps_the_one_grant` | idempotent grant |
| `grants_survive_a_daemon_restart` | the store is persisted |
| `a_grants_file_that_cannot_be_parsed_is_an_error_not_an_empty_store` | a broken store never reads as no grants |
| `the_host_service_grants_lists_and_revokes` | the RPCs |

**`packages/tddy-hosts-web/cypress/component/HostCrossHostGrants.cy.tsx`**

| Test | Validates |
|---|---|
| `lists a host's grants with who granted each and revokes one` | grants list + RevokeCrossHostGrant |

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

### Contract decisions (pass 2, rebuilt 2027-01-02)

- **Rebuilt, not amended** (orchestrator): the branch was reset to its base (`fa0df72616`) and recommitted as docs + contract, then pushed with a lease on the earlier head `3ba68360ad`. No `[G]` work had been pushed on the earlier contract.
- **Removed from the earlier contract:** `HOST_PROMPT_KIND_CROSS_HOST_APPROVAL`, `CrossHostApprovalAnswer`, `CrossHostGrantScope`, the `CrossHostApproval` port with `require`, and the `CrossHostApprovalCard` (operator, 2027-01-02: an orchestrator asks in its own session instead).
- **Port shape:** `DeployGrants` is synchronous (`grant`, `covers`, `grants`, `revoke`); persistence errors are `io::Result` on `grant`, `revoke` and `DeployGrantStore::open`. A corrupt grants file fails `open` rather than reading as no grants, so a broken store never silently denies or allows.
- **`grant` is idempotent** per (session, host, profile): the n4 picker may assign twice, and the grant list shows one row.
- **`granted_by_session_id`** on the wire (empty = the operator) instead of an enum message: the caller's token decides it server-side; the request carries no claim about who grants.
- **Verification:** no local Bazel on the Mac (operator rule). Rust contract verified on CI when the orchestrator names a slot; the Cypress spec is verified failing by `[G]` on remote-loop (CI runs no web tests). TS regenerated with `scripts/generated-code.sh write`; `check` is clean.
- **6e self-review:** every acceptance criterion of the PRD has a test; each fails on this node's own `TODO(cross-host-approval)` stubs (`todo!()` bodies, `open` accepting a corrupt file, `Status::unimplemented` RPCs, a component rendering nothing).

## Refactoring needed

_(populated during validation)_

## Validation results

_(populated by the validation commands)_

## TODO

- [x] Record initial discovery (`2027-01-02-remote-deploy-cross-host-approval-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (see *Contract decisions*)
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
