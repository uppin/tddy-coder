# Changeset: Run the tests that need tmux, ssh, ripgrep, host root or cgroups under Bazel in CI

**Date**: 2026-12-26
**Status**: 🚧 In Progress
**Type**: Architecture Change
**Complexity**: 5 — nine crates, the crate macro, the acceptance runner and a CI job; suites that have never run in CI
**Snapshot mode:** full
**Streak:** `#bazel-only-rust` 2/16
**PR:** [#1399](https://github.com/uppin/tddy-coder/pull/1399)

## Initial Discovery

[2026-12-26-bazel-only-rust-capability-tests-initial-discovery.md](./2026-12-26-bazel-only-rust-capability-tests-initial-discovery.md)

## Affected Packages

- **tddy-agent-launch** (`packages/tddy-agent-launch`): 7 excluded files run
- **tddy-cli-sessions** (`packages/tddy-cli-sessions`): 5 tmux files run
- **tddy-supervisor** (`packages/tddy-supervisor`): 9 files run
- **tddy-daemon-sandbox** (`packages/tddy-daemon-sandbox`): 5 files run
- **tddy-tool-engine** (`packages/tddy-tool-engine`): 3 rg and ssh files run
- **tddy-worktree-service** (`packages/tddy-worktree-service`): 3 tmux and git files run
- **tddy-session-lifecycle** (`packages/tddy-session-lifecycle`): `ssh_exec_start_acceptance` runs
- **tddy-daemon-rpc** (`packages/tddy-daemon-rpc`): 3 seatbelt files run on macOS
- **tddy-sandbox-app** (`packages/tddy-sandbox-app`): 1 seatbelt file runs on macOS

## Related Feature Documentation

- [PRD-2026-12-26-bazel-only-rust-capability-tests.md](../../ft/build/1-WIP/PRD-2026-12-26-bazel-only-rust-capability-tests.md)
- [build/bazel.md](../../ft/build/bazel.md)

## Summary

The runner takes the capabilities a host offers and runs those sets after the hermetic run; a capability not named stays build-only. The CI job offers `host-tools`, `host-root` and `cgroups`. A host tool that is missing fails before Bazel starts.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. 35 non-hermetic targets are built and never run in CI, and 37 more files that need the same host capabilities are left out of Bazel altogether. Only cargo runs them today, so the cargo test jobs cannot go until Bazel does.

## Responsibility

This PR owns:

- `scripts/bazel-acceptance.sh --capabilities <tag,…>`: runs those `nonhermetic-test` sets, each with its `--config`
- per-file capability tags: `tddy_rust_crate(nonhermetic_tests = {"tests/x.rs": "host-tools"})`
- `scripts/bazel-capabilities.sh`: the preflight that names a missing host tool
- the host setup of the `Bazel` job (tmux, openssh, ripgrep, unprivileged user namespaces)

## Boundaries

This PR does not touch:

- the `livekit` tag and its server (livekit-tests)
- the `qemu` tag (vm-tests)
- suites that only lack rust-analyzer or a data file (rust-analyzer-tests, excluded-tests)

## Placement

**Streak:** `#bazel-only-rust` — 2 of 16
**Unit:** stack `capability-tests` — position 1 of 2 (**2/16** · 13/16)
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust
**Why a stack root:** it needs no other node; 13/16 livekit-tests (#1410) build on it.

## Dependencies

None. This PR needs nothing another open PR of the streak delivers.

## Draft PR contract

The first push of this PR carries the surface below and the failing tests under *Acceptance tests*. The same PR then implements it; it must not merge in that state.

- `scripts/bazel-capabilities.sh require <capability>…`: usage, exit statuses; body to implement
- `scripts/bazel-acceptance.sh --capabilities <a,b>`: specified by the tests; the runner itself is untouched
- `scripts/bazel-run.sh`: complete

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes — every test drives this node's own files, with a stand-in `bazel` where a build would run
**Concurrent with:** 1/16 release-build (#1398), 3/16 desktop-linux (#1400), 4/16 rust-analyzer-tests (#1404), 5/16 excluded-tests (#1401), 6/16 rust-lint (#1402), 7/16 bazel-test-shards (#1403), 8/16 restructure-bazel (#1405), 9/16 coverage-bazel (#1406), 10/16 vm-tests (#1407)
**Blocks:** 13/16 livekit-tests (#1410): `--capabilities livekit` is one more set

The streak's dependency edges (all of them behaviour needs):

    1/16 release-build ⇒ 11/16 dev-scripts, 12/16 snapshot-packages
    2/16 capability-tests ⇒ 13/16 livekit-tests
    3/16 desktop-linux ⇒ 14/16 desktop-bundle
    1/16 … 14/16 ⇒ 15/16 drop-cargo ⇒ 16/16 single-api-build   (15 and 16 are cut from master after 1–14 land)
    4/16, 5/16, 6/16, 7/16, 8/16, 9/16, 10/16: no edge to another open PR

## Prerequisites

### ⚠ DURING — [2026-11-02-ci-runs-no-linux-jail.md](../todo/2026-11-02-ci-runs-no-linux-jail.md)

The `Bazel` job lifts the restriction and runs the `cgroups` set. The cargo test jobs still skip the jail suites,
and three docs link the file, so it is narrowed to them rather than deleted.

### ⚠ DURING — [2026-12-22-bazel-tests-tddy-supervisor.md](../todo/2026-12-22-bazel-tests-tddy-supervisor.md)

All nine files are `host-root` targets and pass on a Linux host. The file keeps its one skipped in-crate test.

### ✅ RESOLVED HERE — [2026-12-22-bazel-tests-tddy-cli-sessions.md](../todo/2026-12-22-bazel-tests-tddy-cli-sessions.md)

All five files run.

### ✅ RESOLVED HERE — [2026-12-22-bazel-tests-tddy-agent-launch.md](../todo/2026-12-22-bazel-tests-tddy-agent-launch.md)

All seven files run.

### ⚠ DURING — [2026-12-22-bazel-tests-tddy-daemon-sandbox.md](../todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md)

All five files are targets and none is excluded. The file keeps the macOS halves, which no run here or on CI covers.

### ⚠ DURING — [2026-12-22-bazel-tests-tddy-worktree-service.md](../todo/2026-12-22-bazel-tests-tddy-worktree-service.md)

Three of five files here; the two LiveKit files belong to livekit-tests.

### ⚠ DURING — [2026-12-22-bazel-tests-tddy-tool-engine.md](../todo/2026-12-22-bazel-tests-tddy-tool-engine.md)

Three of its six files are this node's, the other three are excluded-tests'. Remove this node's rows; whichever of the two lands second deletes the file.

## Scope

- [x] Implement `--capabilities` in `scripts/bazel-acceptance.sh` and the preflight in `scripts/bazel-capabilities.sh`.
- [x] Let `nonhermetic_tests` take a dict of file → tag; keep the list form meaning `nonhermetic_tag`.
- [x] Port the tmux files (tddy-cli-sessions, tddy-agent-launch, tddy-worktree-service), then the ssh and sshd files, then the ripgrep ones, one crate per commit; run each file once before tagging it.
- [x] Port `tddy-supervisor`'s nine files as `host-root` or `cgroups`.
- [x] Port `tddy-daemon-sandbox`'s five files and the four macOS seatbelt files; shorten the socket path the jail test uses.
- [x] Install the tools and set `kernel.apparmor_restrict_unprivileged_userns=0` in the job, then pass `--capabilities host-tools,host-root,cgroups`.
- [ ] Fix what the jail suites report the first time they really run; update or delete each per-crate TODO file.
- [x] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [x] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

`nonhermetic_tag` is one string per crate, `nonhermetic_tests` a list. The runner builds these targets and prints how to run them. CI's user namespaces are restricted, so jail suites skip themselves there.

### State B (Target)

The runner takes the capabilities a host offers and runs those sets after the hermetic run; a capability not named stays build-only. The CI job offers `host-tools`, `host-root` and `cgroups`. A host tool that is missing fails before Bazel starts.

### Delta (What's Changing)

- **tddy-agent-launch** (`packages/tddy-agent-launch`): 7 excluded files run
- **tddy-cli-sessions** (`packages/tddy-cli-sessions`): 5 tmux files run
- **tddy-supervisor** (`packages/tddy-supervisor`): 9 files run
- **tddy-daemon-sandbox** (`packages/tddy-daemon-sandbox`): 5 files run
- **tddy-tool-engine** (`packages/tddy-tool-engine`): 3 rg and ssh files run
- **tddy-worktree-service** (`packages/tddy-worktree-service`): 3 tmux and git files run
- **tddy-session-lifecycle** (`packages/tddy-session-lifecycle`): `ssh_exec_start_acceptance` runs
- **tddy-daemon-rpc** (`packages/tddy-daemon-rpc`): 3 seatbelt files run on macOS
- **tddy-sandbox-app** (`packages/tddy-sandbox-app`): 1 seatbelt file runs on macOS
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [x] Implement `--capabilities` in `scripts/bazel-acceptance.sh` and the preflight in `scripts/bazel-capabilities.sh`.
2. [x] Let `nonhermetic_tests` take a dict of file → tag; keep the list form meaning `nonhermetic_tag`.
3. [x] Port the tmux files (tddy-cli-sessions, tddy-agent-launch, tddy-worktree-service), then the ssh and sshd files, then the ripgrep ones, one crate per commit; run each file once before tagging it.
4. [x] Port `tddy-supervisor`'s nine files as `host-root` or `cgroups`.
5. [x] Port `tddy-daemon-sandbox`'s five files and the four macOS seatbelt files; shorten the socket path the jail test uses.
6. [x] Install the tools and set `kernel.apparmor_restrict_unprivileged_userns=0` in the job, then pass `--capabilities host-tools,host-root,cgroups`.
7. [ ] Fix what the jail suites report the first time they really run; update or delete each per-crate TODO file.

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments, and data tests that read the workflows and lists.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

### Written first, now passing

Every test below failed before the implementation and passes with it (2026-12-26, `bun test`).

- `scripts/bazel-capabilities.test.ts`
  - line 44: a named capability's tests run with that capability's Bazel config
  - line 56: a capability the caller does not name is built and not run
  - line 69: each capability runs in a Bazel call of its own, after the hermetic tests
  - line 81: a failing capability test fails the run
  - line 94: a capability nobody defined is refused before Bazel runs
  - line 109: a host without tmux, ssh and ripgrep is told which tools are missing
  - line 121: a capability that needs no host tool is available on any host
  - line 136: offers host-tools, host-root and cgroups
  - line 140: lifts the user-namespace restriction that made the jail suites skip themselves
  - line 146: no test is left out for want of tmux, ssh, ripgrep, a seatbelt or the supervisor binary


## Technical Debt & Production Readiness

None recorded yet.

## Decisions & Trade-offs

- A file may carry two capabilities (`["cgroups", "seatbelt"]`), so a jail suite's Linux tests run under one and
  its macOS tests under the other.
- `bazel.yml` keeps `processwrapper-sandbox` (`build:ci --spawn_strategy`): lifting the user-namespace restriction
  would otherwise move every action and hermetic test to `linux-sandbox`, which the check has never run under.
- The cgroups tests run under `systemd-run -p Delegate=yes`, after the Bazel server is shut down.

- The host supplies tmux, ssh and ripgrep, as `--config=host-tools` already does; pinning each as a Bazel download is more to maintain and tests a tool nobody runs.

## Refactoring Needed

None recorded yet.

## Validation Results

Green stage, 2026-12-26, on a Linux host with no `rg`, no root and user namespaces restricted:

- `bun test` over `bazel-capabilities`, `bazel-affected`, `bazel-ci` and `bazel-cache-ci`: 106 pass.
- Run under Bazel and passing: the tmux and OpenSSH files, the twelve `tddy-supervisor` `host-root` targets and its
  unit set, `sandbox_runner_stdio_acceptance`, the declared-tools jail's Linux tests.
- Built, not run: `tddy-tool-engine`'s `grep_context_acceptance` and `search_window_engine` (no `rg`); every jail
  case (they print `SKIP` and pass here); every macOS seatbelt file (no test, or ignored, on Linux).
- Not run at all: the workflow change (`systemd-run`, the sysctl, the package install).

## TODO

- [x] Record initial discovery
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b)
- [x] Create PRD
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [ ] Run the touched packages' tests — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [x] Linting and formatting on the touched crates
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
