# Changeset: Hosts announce what they can be deployed to

**Date**: 2027-01-02
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 3 — config block, an `adb` lister beside the existing simulator lister, one RPC; no UI, no advertisement field (dropped at the contract, see Contract decisions)
**Snapshot mode:** full
**PR title**: `feat(host-service,daemon-kernel): hosts announce what they can be deployed to (#remote-deploy 2/9)`
**Branch**: `feature/remote-deploy/deploy-targets`
**PR**: [#1748](https://github.com/uppin/tddy-coder/pull/1748) (draft) · work item n193

## Initial Discovery

[`2027-01-02-remote-deploy-deploy-targets-initial-discovery.md`](./2027-01-02-remote-deploy-deploy-targets-initial-discovery.md)

## Prerequisites

| Record | Verdict |
|---|---|
| [`oversized-file-host-tooling.md`](../../../packages/tddy-host-service/docs/code-issues/oversized-file-host-tooling.md) | **during** — 1,221 lines. The new listing lives in `deploy_targets.rs`, never in `host_tooling.rs`. Not claimed |
| [`heavy-params-metadata-publish-connect-common-room-publish-metadata.md`](../../../packages/tddy-daemon-livekit/docs/code-issues/heavy-params-metadata-publish-connect-common-room-publish-metadata.md) | **during** — the new field rides inside `DaemonAdvertisement`, never as a 12th parameter. Not claimed |
| [`2026-09-06-host-id-should-become-a-field-of-daemonadvertisement.md`](../todo/2026-09-06-host-id-should-become-a-field-of-daemonadvertisement.md) | **during** — adding a field breaks the literal in `daemon_advertisement_attachment_cap.rs`, which this node updates. Folding `host_id` in is left to that entry. Reference only |

## Affected packages

- `tddy-daemon-kernel`
- `tddy-host-service`
- `tddy-service-interface`
- `tddy-daemon`

## Related feature documentation

- PRD: [PRD-2027-01-02-remote-deploy-deploy-targets.md](../../ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-deploy-targets.md)
- [Screen sharing § iOS Simulator](../../ft/web/screen-sharing-sessions.md), [Background tasks](../../ft/daemon/background-tasks.md), [Remote managed worktree](../../ft/daemon/remote-managed-worktree.md), [Flat dependencies](../guides/flat-dependencies.md)

## Summary

A host declares, in an opt-in `deploy:` block of its config, which deployment target kinds it offers (`ios_simulator`, `android_emulator`). `HostService.ListDeployTargets` lists the concrete targets of each enabled kind — booted simulators, `adb` devices; a host picker learns which hosts offer which kinds by asking each.

## Responsibility

- `deploy:` in the daemon config (`tddy-daemon-kernel` config): `ios_simulator: bool`, `android_emulator: bool`, both default `false`. An absent block offers nothing.
- `HostService.ListDeployTargets` (`host.proto`): per enabled kind, the targets (`kind`, `target_id`, `label`, `state`) or the kind marked unavailable with a reason (no `xcrun`, no `adb`). Addressed by `daemon_instance_id` like `GetHostTooling`.
- A new module `tddy-host-service/src/deploy_targets.rs`: reuses `ios_simulators::SimulatorLister`, plus a new `adb_devices.rs` lister that runs `adb devices -l`.
- ~~`DaemonAdvertisement.deploy_kinds`~~: dropped at the contract (see Contract decisions).
- The daemon wires `DeployTargets` from its `deploy:` block into `HostServiceImpl::with_deploy_targets` (`tddy-daemon`).

## Boundaries

- No agent tool. `ListDeployTargets` as a tool is n4's, because tools wait on #flat-t4.
- No profiles, no approval, no device state beyond the listing.
- `directory` targets (future server-code deploys) are not parsed yet.
- Does not grow `host_tooling.rs`: code issue, not claimed.

## Placement

**Streak:** `#remote-deploy` — n2 of 9
**Unit:** stack `cross-host-approval` — position 2 of 8 (n1 · **n2** · n4 · n5 · n6 · n7 · n8 · n9)
**Base:** `feature/remote-deploy/cross-host-approval` (n1, PR #1746 · item n191)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** n4 needs its behaviour; flattened above n1 (both wave 1), which costs n2 a wait on n1's merge though it needs nothing of n1

**Gate:** **Pass 2 may start now, on master** (orchestrator, 2027-01-02). A rebase over #1740 (host-service) is acceptable.

## Dependencies

This node depends on no node of the streak.

## Draft PR contract

The first push of this PR — never its deliverable:

- The `deploy:` config type and `resolve` helpers; `ListDeployTargets` request and response in `host.proto`.
- `tddy_host_service::deploy_targets::{DeployTargets, DeployTargetKind}` and `adb_devices::{AdbLister, parse_adb_devices}`, with bodies `// TODO(deploy-targets): implement`.
- Failing tests below, with stub `adb` and `tddy-ios-emulator --list-devices` executables on a test `PATH`.

## Green wave

**Wave:** 1 of 5
**Greenable independently:** yes — stub executables stand in for `adb` and the simulator lister.
**Concurrent with:** n1, n3
**Blocks:** n4 (a profile is validated against the target host's announced targets)
**Needs macOS to test:** no — stub executables; the simulator lister already refuses off macOS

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

**`packages/tddy-host-service/tests/deploy_targets_acceptance.rs`**

| Test | Validates |
|---|---|
| `a_host_with_no_deploy_block_offers_no_target` | opt-in default |
| `an_enabled_ios_simulator_kind_lists_each_booted_simulator_as_a_target` | reuses the simulator lister |
| `an_enabled_android_kind_lists_each_adb_device_by_serial_and_model` | the adb lister |
| `a_kind_whose_tool_is_missing_is_listed_unavailable_with_the_reason` | no silent empty list |
| `a_disabled_kind_is_not_listed_even_when_its_devices_exist` | config decides |
| `the_host_service_lists_its_deploy_targets` | `ListDeployTargets` over `DeployTargets` |

**`packages/tddy-host-service/src/adb_devices.rs (unit)`**

| Test | Validates |
|---|---|
| `parse_adb_devices_reads_serial_state_and_model` | the `adb devices -l` format, offline and unauthorized devices included |

**`packages/tddy-daemon-kernel/config/tests/deploy_config.rs`**

| Test | Validates |
|---|---|
| `a_deploy_block_parses_and_every_kind_defaults_off` | config shape |
| `a_config_without_a_deploy_block_offers_nothing` | opt-in default |
| `offered_kinds_lists_the_enabled_kinds_ios_first` | `DeployConfig::offered_kinds` |
| `an_unknown_deploy_key_is_refused` | a misspelt kind is an error, not silence |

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

- **Dropped `DaemonAdvertisement.deploy_kinds`.** `DaemonAdvertisement` has no `Default`, and it is
  built as a full struct literal at about 15 sites in 6 crates (`tddy-daemon-livekit`,
  `tddy-room-testkit`, `tddy-daemon`, and the `tddy-daemon-rpc` wiring tests that #flat-t4 is
  rewriting). A field would touch all of them. `ListDeployTargets`, fanned out per host by n4's
  `ListDeployTargets` tool, answers the same question: which hosts offer which kinds.
  - Rejected: editing every literal. It is churn across #flat-t4's seam for a filter a fan-out
    already gives.
  - Rejected: a `#[serde(flatten)]` side field, as `host_id` has. That grows the same debt
    `docs/dev/todo/2026-09-06-host-id-should-become-a-field-of-daemonadvertisement.md` describes.
  - Both Step 2b records on the advertisement no longer apply to this node.
- **The simulators reuse `SimulatorLister`.** It is a trait, so the acceptance tests inject a
  double. Android gets the same shape: an `AdbDeviceLister` trait and an `AdbCommandLister` that
  runs `<adb> devices -l`. Its tests run a stub `adb` script, so they pass on Linux CI with no
  emulator.
- **`DeployConfig` and `DeployTargetKind` live in `tddy-daemon-kernel-config`**, beside the other
  config sections. `offered_kinds()` is the stubbed behaviour.
- **Verification:** as on n1 (#1746). The build, lint and the failing Rust tests run on CI once the
  orchestrator names a slot. No local Bazel.

## Refactoring needed

_(populated during validation)_

## Validation results

_(populated by the validation commands)_

## TODO

- [x] Record initial discovery (`2027-01-02-remote-deploy-deploy-targets-initial-discovery.md`)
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
