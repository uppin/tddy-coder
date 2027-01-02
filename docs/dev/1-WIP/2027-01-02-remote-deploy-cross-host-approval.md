# Changeset: The operator approves a cross-host action in the ui

**Date**: 2027-01-02
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — proto change, a new host-service module with a persisted grant store, a web approval card and a grants list; three packages plus generated clients
**Snapshot mode:** full
**Planned PR title**: `feat(host-service,hosts-web): the operator approves a cross-host action in the UI (#remote-deploy 1/9)`
**Branch**: `feature/remote-deploy/cross-host-approval`
**PR**: [#1746](https://github.com/uppin/tddy-coder/pull/1746) (draft) · work item n191

## Initial Discovery

[`2027-01-02-remote-deploy-cross-host-approval-initial-discovery.md`](./2027-01-02-remote-deploy-cross-host-approval-initial-discovery.md)

## Prerequisites

| Record | Verdict |
|---|---|
| [`oversized-file-operator-prompt-store.md`](../../../packages/tddy-host-service/docs/code-issues/oversized-file-operator-prompt-store.md) | **during** — 594 lines, over budget. This node adds its code in `cross_host_approval.rs` and only registers the kind in the store. Not claimed |
| [`2026-09-23-a-learned-peer-signing-key-is-never-revoked.md`](../todo/2026-09-23-a-learned-peer-signing-key-is-never-revoked.md) | **unrelated to the fix, noted** — a grant keys on the requesting session, host and project, never on a peer key. Reference only |

## Affected packages

- `tddy-service-interface`
- `tddy-host-service`
- `tddy-hosts-web`
- `tddy-client-web`

## Related feature documentation

- PRD: [PRD-2027-01-02-remote-deploy-cross-host-approval.md](../../ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-cross-host-approval.md)
- [Screen sharing § iOS Simulator](../../ft/web/screen-sharing-sessions.md), [Background tasks](../../ft/daemon/background-tasks.md), [Remote managed worktree](../../ft/daemon/remote-managed-worktree.md), [Flat dependencies](../guides/flat-dependencies.md)

## Summary

When a session on one host asks to set something up on another host, the host whose resources are touched raises an approval prompt to the operator. The operator allows it (for this session, this project, or until revoked) or declines it. Grants are stored on that host, and the Hosts screen lists them with a Revoke action.

## Responsibility

- `HOST_PROMPT_KIND_CROSS_HOST_APPROVAL` in `host.proto`, with its subject fields (requesting session, its host, project, action, target description) and a `CrossHostApprovalAnswer { scope }` answer (`SESSION`, `PROJECT`, `UNTIL_REVOKED`).
- `HostService.ListCrossHostGrants` and `HostService.RevokeCrossHostGrant`.
- A new module `tddy-host-service/src/cross_host_approval.rs`: `CrossHostApprovals::require(request)`. It returns the grant that covers the request, or raises one prompt through the existing host-prompt machinery, waits, and returns `Approved(grant)` / `Declined` / `Expired`. It also owns a grant store persisted per OS user under the tddy home.
- The `CrossHostApproval` port trait in `tddy-host-service`'s interface, so deep modules (n4 onwards) ask through it and never link host-service.
- The web: an approval card for the new prompt kind in the operator's prompt UI (allow with a scope, or decline), and a grants list with Revoke on the host row.

## Boundaries

- No deployment concept. The request names an *action* and a *target* as opaque, human-readable strings plus a stable `grant_key`. n4 decides what a deployment asks for.
- Same-host requests are not this node's to filter: `require` is called only for cross-host actions, and callers decide that (n4's test covers it).
- Does not touch `operator_prompt_store.rs` beyond registering the kind. That file is over budget (code issue, not claimed).

## Placement

**Streak:** `#remote-deploy` — n1 of 9
**Unit:** stack `cross-host-approval` — position 1 of 8 (**n1** · n2 · n4 · n5 · n6 · n7 · n8 · n9)
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** root of the one connected group: n4 needs its behaviour, and the group is flattened into one line

**Gate:** **Pass 2 may start now, on master** (orchestrator, 2027-01-02). A rebase over #1740 (host-service) is acceptable.

## Dependencies

This node depends on no node of the streak.

## Draft PR contract

The first push of this PR — never its deliverable:

- `host.proto`: the prompt kind, `CrossHostApprovalAnswer`, `CrossHostGrant`, and `ListCrossHostGrants` / `RevokeCrossHostGrant` (generated Rust and TS).
- `tddy_host_service::cross_host_approval::{CrossHostApprovals, ApprovalRequest, ApprovalOutcome, GrantScope, CrossHostGrant}`, and the `CrossHostApproval` trait in the interface, with bodies `// TODO(cross-host-approval): implement`.
- Failing tests: `packages/tddy-host-service/tests/cross_host_approval_acceptance.rs` (below) and the two Cypress component specs.

## Green wave

**Wave:** 1 of 5
**Greenable independently:** yes — the tests drive host-service through its own prompt store and an in-memory answerer; the web specs use `mountWithRpc` + `anInMemoryRpcBackend`.
**Concurrent with:** n2, n3
**Blocks:** n4 (creating a cross-host profile calls `require`)
**Needs macOS to test:** no

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4   n2 ⇒ n4   n4 ⇒ n5, n6, n7   n5 ⇒ n7, n8   n7 ⇒ n9   (n3: standalone)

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

**`packages/tddy-host-service/tests/cross_host_approval_acceptance.rs`**

| Test | Validates |
|---|---|
| `an_unapproved_cross_host_action_raises_one_prompt_naming_the_session_its_host_the_action_and_the_target` | the operator sees exactly who asks for what, once |
| `approving_with_project_scope_lets_the_next_action_of_that_project_through_without_a_prompt` | a grant is reused for its scope |
| `a_session_scoped_grant_does_not_cover_another_session_of_the_same_project` | scopes are not widened |
| `a_declined_prompt_refuses_the_action_and_records_no_grant` | decline = deny |
| `an_unanswered_prompt_refuses_the_action_as_expired` | expiry = deny, named |
| `a_revoked_grant_asks_again` | Revoke takes effect on the next request |
| `grants_survive_a_daemon_restart` | the store is persisted |
| `the_host_service_lists_the_operators_grants_and_revokes_one` | `ListCrossHostGrants` / `RevokeCrossHostGrant` over the port |

**`packages/tddy-hosts-web/cypress/component/CrossHostApprovalCard.cy.tsx`**

| Test | Validates |
|---|---|
| `shows the requesting session, its host, the action and the target` | the card's subject |
| `allows with the chosen scope` | the answer carries the scope |
| `allows for this project unless another scope is chosen` | default scope (D3) |
| `declines` | DeclineOperatorPrompt is called |

**`packages/tddy-hosts-web/cypress/component/HostCrossHostGrants.cy.tsx`**

| Test | Validates |
|---|---|
| `lists a host's grants and revokes one` | grants list + RevokeCrossHostGrant |

## Technical debt & production readiness

_(populated during development)_

## Decisions & trade-offs

- **Streak decomposition** (planner, confirmed by the orchestrator 2027-01-02): 9 nodes — one stack `cross-host-approval` (n1 · n2 · n4 · n5 · n6 · n7 · n8 · n9) and one standalone node (n3). Source: `plans/remote-expo-simulator-investigation.md` Part 3 on branch `investigate/remote-expo-simulator`. A sweep node is reserved at the stack's tail.
- **Interview answers taken as recommended** (non-blocking): approval for cross-host actions only (D2); default grant scope *this project* (D3); iOS binary built by hand on the Mac for now (D4); capabilities opt-in (D5); profiles stored on the target host (D6); deploy pipeline as a built-in daemon action kind (D7); activation argv through `render_argv` (D8); task tools for every session (D9); a chunked staging transfer first, SFTP replacing it at the stack's tail (D10 — so the SFTP contract can be written last while D1 is with the operator).
- **#flat-t4 gate** (orchestrator, 2027-01-02): every node with an agent tool (n3, n4–n9) is designed against the post-#1743 shape and cut only after #1738, 85c-1 and #1743 merge; n6 also waits for #1728; n1 and n2 start now, a rebase over #1740 accepted. **Rejected alternative:** cut every node now and rebase across #flat-t4 later — the streak's tools would add `tddy-daemon-rpc` → `tddy-tool-engine` code and guard rows that #1743 removes, and each tool node would carry a large conflict surface through the chain.
- **Verification** (orchestrator, operator rule): no local Bazel builds on the Mac; contracts are verified on CI (`#forcebuild` once per draft, a CI slot asked first); `[G]`/`[W]`/`[F]` run on the Linux host remote-loop.
- **Stack order n1 before n2** (orchestrator): both wave 1 with the same dependents; n1 (approval) first because neither node's pass 2 waits, and approval is the more general surface.
- **No `1-OVERVIEW.md` edit**: `docs/ft/daemon/` has no overview file; the PRD is linked from the changeset, and the wrap moves it into the feature doc.


### Contract decisions (pass 2, 2027-01-02)

- **The prompt's subject carries who asks for what.** The requesting session, its host, the project,
  the action and the target are written into `PendingPrompt.subject`, a human-readable string that
  is never a secret. Rejected alternative: structured fields on `HostPromptEvent`, `OperatorPrompt`
  and `PendingPrompt`. That widens two protos and every `PendingPrompt` literal for a card that only
  displays the text. The structured copy lives on the grant (`CrossHostGrant`).
- **No new answer RPC.** An approval is answered through the existing paths:
  - `OperatorPromptService.AnswerOperatorPrompt`, in plaintext on the local link;
  - `HostService.AnswerHostPrompt`, encrypted from a browser elsewhere;
  - the prompt's decline, to decline.

  The plaintext is an encoded `host.CrossHostApprovalAnswer { scope }`.
- **The port is `tddy_host_service_api::api::cross_host_approval::CrossHostApproval`.** Later nodes
  name it through the interface only (flat dependencies). `HostServiceImpl::with_cross_host_approvals`
  wires the implementation. Both RPCs refuse until the daemon wires one; that wiring is this node's
  green.
- **Verification, under the operator rule of no local Bazel on the Mac:**
  - The 6c baseline and the 6d build and lint run on CI (`#forcebuild`, with a CI slot from the
    orchestrator).
  - The Rust acceptance tests are verified failing on CI. CI runs no web tests, so the two Cypress
    specs are verified failing by `[G]` on remote-loop before it implements.
- **Generated TypeScript** (`tddy-client-web`, `tddy-rust-typescript-tests`) was regenerated with
  `scripts/generated-code.sh write`, using the CI script toolchain from the cache, and checked clean.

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
