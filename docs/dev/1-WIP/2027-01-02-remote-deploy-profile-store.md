# Changeset: Each daemon owns its deployment profiles on disk

**Date**: 2027-01-02
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — a new crate (`tddy-deploy`, `:api` + deep module + crates.json row), a YAML file store with JSON Schema validation, four RPCs wired through a port; no UI
**Snapshot mode:** full
**Planned PR title**: `feat(deploy,host-service): each daemon owns its deployment profiles on disk (#remote-deploy 2/8)`
**Planned branch**: `feature/remote-deploy/profile-store`
**PR**: #1754 (draft) · **Work-queue item**: n194 · **Todo added (commit 1)**: [`2027-01-02-deploy-profile-device-picker.md`](../todo/2027-01-02-deploy-profile-device-picker.md)

## Initial Discovery

[`2027-01-02-remote-deploy-profile-store-initial-discovery.md`](./2027-01-02-remote-deploy-profile-store-initial-discovery.md)

## Affected packages

- `tddy-deploy (new)`
- `tddy-service-interface`
- `tddy-host-service`
- `tddy-daemon`
- `tddy-client-web`
- `tools/flat-dependencies`

## Related feature documentation

- PRD: [PRD-2027-01-02-remote-deploy-profile-store.md](../../ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-profile-store.md)
- [Screen sharing § iOS Simulator](../../ft/web/screen-sharing-sessions.md), [Background tasks](../../ft/daemon/background-tasks.md), [Remote managed worktree](../../ft/daemon/remote-managed-worktree.md), [Flat dependencies](../guides/flat-dependencies.md)

## Summary

A daemon keeps its deployment profiles as YAML files under its data directory, one per profile. A profile is a host-scoped action manifest: a runner (`script` or `service`), a command templated from its inputs, a target directory, an environment that stays on the host, a JSON Schema for the run's input and an optional JSON Schema for the output it reports once started. `HostService` lists, reads, writes and deletes them; a write is validated (schemas compile, every placeholder names an input, transfer keywords sit on string inputs). A file the operator edits by hand is read on the next list, and an invalid one is listed as invalid with the reason.

A **deployment profile** (decided 2027-01-02, modelled on makers-lt's `DeploymentProfile` and on tddy's own session-action manifest):

```yaml
# <tddy data dir>/deploy-profiles/<id>.yaml — one file per profile, owned by the daemon that runs it
id: ios-sim-dev-client            # [a-z0-9-]{1,64}, the file name
name: iOS simulator — Expo dev client
summary: Installs the .app on a booted simulator and opens the dev-client URL
runner: script                    # script (runs to exit) | service (long-running until stopped)
command: [sh, -c, "xcrun simctl install booted {{input.app}} && xcrun simctl openurl booted {{input.url}}"]
target_dir: ~/tddy-deploy/ios-sim # where transferred inputs land and the command runs
environment: {}                   # stays on this host; never shown to an agent
input_schema:                     # JSON Schema of the run's arguments
  type: object
  required: [app, url]
  properties:
    app: {type: string, x-tddy-transfer: directory}   # a session-side path, transferred into target_dir
    url: {type: string}
output_schema:                    # JSON Schema of what the runner reports once started (optional)
  type: object
  properties: {pid: {type: integer}}
```

## Responsibility

- New crate `tddy-deploy`: `:api` (the `DeployProfile` value, `Runner`, `ProfileIssue`, and the `ProfileStore` port) and a deep module (`FileProfileStore` over `<tddy data dir>/deploy-profiles/`, atomic writes, validation with `jsonschema` 0.26 — already in `Cargo.lock`). Its class goes in `tools/flat-dependencies/crates.json`.
- The schema keywords this streak reads later, validated here: `x-tddy-transfer: file|directory` (string inputs only; n5/n8 transfer them) and `x-tddy-route: true` (integer inputs only; n7 routes them).
- `HostService.ListDeployProfiles`, `GetDeployProfile`, `PutDeployProfile`, `DeleteDeployProfile` (`host.proto`), addressed by `daemon_instance_id`, served through `with_deploy_profiles(Arc<dyn ProfileStore>)`; `tddy-daemon` wires the file store.
- Listing for an agent is not this node's: `environment` values are returned to the operator's UI only.

## Boundaries

- No run, no transfer, no startup output handling (n5). The store only keeps `output_schema`.
- No UI (n3) and no assignment (n4).
- No agent tool: profiles are authored only by the operator, through the UI or the file on the host (orchestrator decision 2027-01-02).
- Device discovery (booted simulators, `adb devices`) is not here: a device is an input field. Recorded as a todo (closed #1748).

## Placement

**Streak:** `#remote-deploy` — n2 of 8
**Unit:** stack `cross-host-approval` — position 2 of 7 (n1 · **n2** · n3 · n4 · n5 · n7 · n8)
**Base:** `feature/remote-deploy/cross-host-approval` (n1)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** n3 and n4 need its store; flattened above n1 (both wave 1), which costs n2 a wait on n1's merge though it needs nothing of n1

**Gate:** **Pass 2 may start now** (orchestrator, 2027-01-02): no agent tool and no session-start path, so no #flat-t4 gate.

## Dependencies

This node depends on no node of the streak.

## Draft PR contract

The first push of this PR — never its deliverable:

- `packages/tddy-deploy/` with its `:api` and deep-module targets and `BUILD.bazel`, the `crates.json` row, the four RPCs in `host.proto` (generated Rust and TS), the host-service handler stubs and builder. Bodies `// TODO(profile-store): implement`.
- Failing tests below. Before this contract: confirm with flat-deps that #1738/#1747/#1739 do not change the guard's row format (orchestrator).

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes — a temp data dir and the in-memory RPC adapter.
**Concurrent with:** n1, n6
**Blocks:** n3 (the editor calls the RPCs), n4 (assignments name stored profiles)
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

**`packages/tddy-deploy/tests/profile_store_acceptance.rs`**

| Test | Validates |
|---|---|
| `a_put_profile_is_listed_and_read_back_unchanged` | round trip |
| `profiles_survive_a_new_store_over_the_same_directory` | persisted on disk |
| `a_profile_file_written_by_hand_is_listed_on_the_next_list` | the file is the source of truth |
| `an_invalid_profile_file_is_listed_as_invalid_with_the_reason` | no silent drop |
| `an_input_schema_that_does_not_compile_is_refused_naming_the_error` | JSON Schema validated on write |
| `an_output_schema_that_does_not_compile_is_refused` | the output schema too |
| `a_command_placeholder_naming_no_input_is_refused` | templating checked on write |
| `a_transfer_keyword_on_a_non_string_input_is_refused` | keyword placement |
| `a_route_keyword_on_a_non_integer_input_is_refused` | keyword placement |
| `an_id_outside_the_allowed_characters_is_refused` | the id is a file name |
| `deleting_a_profile_removes_its_file` | delete |

**`packages/tddy-host-service/tests/deploy_profiles_rpc.rs`**

| Test | Validates |
|---|---|
| `the_host_service_puts_lists_gets_and_deletes_a_profile` | the RPCs over the port |
| `a_refused_profile_answers_the_field_and_writes_nothing` | a refusal is an answer naming the field, not an error status |

**`packages/tddy-deploy/tests/fs_port.rs`**

| Test | Validates |
|---|---|
| `production_code_reaches_disk_only_through_the_fs_port` | `#fs-port` guard for the new crate (passes at the contract: the stubs do no I/O) |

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

- **The `Fs` port** (`#fs-port`): `FileProfileStore::new(fs, dir)` reaches disk only through `tddy-fs-contract`, and the crate carries the `direct_disk_io_in` guard test, as `tddy-host-service` and `tddy-task` do.
- **`PutDeployProfile` answers a refusal** (`saved: false`, `invalid_field`, `invalid_reason`) instead of an error status, so the editor (n3) can put the reason next to the field. Errors that are not the profile's fault (auth, I/O) stay statuses.
- **Schemas travel as JSON text** (`input_schema_json`, `output_schema_json`) on the wire, and as `serde_json::Value` in the API. A proto `Struct` would lose integer-vs-number, which `x-tddy-route` depends on.
- **`target_dir` is a string**, not a path: a leading `~/` is expanded on the host that runs the profile (n5), never by the caller.
- **`Cargo.lock`** (orchestrator, 2027-01-02): the new workspace member needs a lock stanza, which only Bazel's `crates_repin` may write, and the Mac runs no Bazel. So the contract is pushed without it, and `crates_repin` alone runs on remote-loop in a throwaway clone. The lock is committed and pushed from there with a lease, then the clone and its Bazel output base are removed (`bazel clean --expunge`, `scripts/bazel-cache-gc.sh release`).
- **Flat-deps row format** checked against the chain's diffs: #1747 (merged) adds a row in the same `schema_version: 2` format; #1739 and #1743 add allowlist files only; #1738 touches neither. `tddy-deploy` is a `deep_module`; `tddy-host-service` names only `//packages/tddy-deploy/api` in production and the crate itself in `dev_deps` for the RPC test.
- **Wiring in `tddy-daemon`** (`with_deploy_profiles(FileProfileStore over <tddy data dir>/deploy-profiles)`) is implementation, left to `[G]`, and so is the Fs port on n1's `DeployGrantStore::open` (relayed to n1's `[G]`).
- **6e self-review:** every PRD acceptance criterion has a test, and each fails on this node's own `TODO(profile-store)` stubs (`todo!()` store bodies, `Status::unimplemented` RPCs). The one exception is the `fs_port` guard, which passes by design. Verified on CI once a slot is named.

## Refactoring needed

_(populated during validation)_

## Validation results

_(populated by the validation commands)_

## TODO

- [x] Record initial discovery (`2027-01-02-remote-deploy-profile-store-initial-discovery.md`)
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
