# Changeset: a local VM host starts and stops as a task and keeps its state across daemon restarts

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — more than one crate (tddy-vm, tddy-host-service, tddy-service enum value), process state reconciled from disk, a spawned-process seam (qemu via the existing `Vm` backend)
**Streak**: `#host-roster` 6/10 — `feature/host-roster/vm-lifecycle`
**PR**: [#1125](https://github.com/uppin/tddy-coder/pull/1125) (draft)

## Initial Discovery

[2026-12-04-host-roster-vm-lifecycle-initial-discovery.md](./2026-12-04-host-roster-vm-lifecycle-initial-discovery.md)
— Exploration 2 § Q3 (local VMs) is the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| [2026-08-14-vm-image-chaining-and-testkit-deliberate-gaps.md](../todo/2026-08-14-vm-image-chaining-and-testkit-deliberate-gaps.md) | **Unrelated** (image chaining, testkit gaps) — read; nothing here touches image builds. |
| `tddy-vm/src/service.rs:535` TODO (every VM from one base announces the same `daemon_instance_id`) | **Reference.** A VM host's id is `<parent>/vm/<name>`, not the guest daemon's id, so the duplicate guest id does not collide on the roster. Not fixed here. |

## Affected Packages

- **tddy-vm**: [README.md](../../../packages/tddy-vm/README.md) — run record + reconcile in `registry.rs`, new `host_lifecycle.rs` (`VmHostLifecycle`), a VM derived-host source
- **tddy-host-service**: `DerivedHostKind::Vm` handling (`kind_segment`), resolver kind registration point (from n3)
- **tddy-service**: `host.proto` `DERIVED_HOST_KIND_VM = 3`
- **tddy-daemon**: wiring (register the VM kind provider and derived source)

## Related Feature Documentation

- PRD: [docs/ft/vm/1-WIP/PRD-2026-12-04-host-roster-vm-lifecycle.md](../../ft/vm/1-WIP/PRD-2026-12-04-host-roster-vm-lifecycle.md)

## Summary

A library VM is a host `<parent>/vm/<name>` with start/stop only. Start/stop run as kept,
`host`-labelled tasks with an `Info`-stream progress log (and the qemu stderr log tail); a run record
makes the VM's state survive a daemon restart.

## Responsibility

- `tddy_vm::run_record` — `VmRunRecord { pid, monitor_socket, ssh_host_port }` (`run.json`, written on boot,
  removed on stop; the login comes from the manifest), `RUN_RECORD_FILE`, `ProcessProbe` + `OsProcessProbe`,
  `VmManager::{reconcile_run_records(probe) -> restored count, run_record(name)}` (pid alive → `Running` with
  the restored `RunningVm`; else `Stopped`, record removed).
- `tddy_vm::host_lifecycle` — `VmHostLifecycle` (implements n3's `HostLifecycle`), `VmLifecycleKind`
  (implements n3's kind-provider), `vm_host_id(parent, name)`, `VM_HOST_SEGMENT = "vm"`.
- `tddy_vm::derived` — `VmDerivedHosts` (a `DerivedHostSource` listing library VMs; usable while
  running).
- `DERIVED_HOST_KIND_VM` and its `kind_segment`.

## Boundaries

- No scheduled shutdown (refused with "local VMs have no scheduled shutdown").
- `VmService` RPCs, the VMs page, image build, demo VMs unchanged (`StartVm` still blocks).
- No roster/tools/UI work — VMs reach them through the resolver and the derived source.

## Placement

**Streak:** `#host-roster` — n6 of 10
**Unit:** stack `task-log` — position 6 of 10 (n1 · … · n5 · **n6** · … · n10)
**Base:** `feature/host-roster/task-tools` (n5)
**Why stacked:** implements n3's port and runs as n1 tasks. **Flattened:** nothing above depends on
it; n7–n10 sit above it only because the stack is a line.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` task-log (#1120) | `TaskRegistry::spawn_with`, `TaskSpec`, `TaskContext::log`, `LogStream::Info` | start/stop bodies write progress lines; tests read them | add a process runner or change the log |
| `n3` coder-lifecycle (#1122) | `HostLifecycle`, `HostLifecycleKind` registration (`HostLifecycles::with_kind_provider`), `HostLifecycleState`, `HostPower`, `HOST_*_TASK_KIND` | implements the port for VMs and registers kind `vm` | change the port or the Coder provider |

## Draft PR contract

First push: `VmRunRecord`, `reconcile_run_records`, `ProcessProbe`, `VmHostLifecycle`,
`VmLifecycleKind`, `VmDerivedHosts`, `vm_host_id`, the proto enum value — bodies
`// TODO(vm-lifecycle): implement` — and the failing tests below.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 is green (real task logs). The `Vm` backend is a fake
(`tddy-vm`'s existing test double pattern), the pid probe a fake.
**Concurrent with:** n3, n4, n5
**Blocks:** nothing

    n1 ⇒ n3, n4, n5, n6, n8, n9      n1 → n2
    n3 ⇒ n7                          n3 → n4, n6, n8, n9, n10
    n4 ⇒ n8, n9                      n4 → n5, n10
    n5 ⇒ n9      n7 → n9, n10      n2 → n10

## Scope

- [x] Run record written/removed; reconcile at load with a pid probe
- [x] `VmHostLifecycle` start/stop as kept tasks with progress lines; stop waits for the process to exit
- [x] State from the manager; capabilities start/stop
- [x] `VmDerivedHosts` + `DERIVED_HOST_KIND_VM`
- [x] Wiring

## Technical Changes

### State A

`tddy-vm/src/registry.rs`: `VmState { Defined, Booting, Running, Stopped, Error }`, `VmHandle {
state, running: Option<RunningVm> }` in memory; load sets every VM `Defined`. `QemuVm::boot` spawns a
detached qemu and waits ≤ 300 s for SSH; `shutdown` sends `system_powerdown` and does not wait.
`VmServiceImpl::new(manager, user_resolver, task_registry)`.

### State B

```rust
pub struct VmRunRecord { pub pid: u32, pub monitor_socket: PathBuf, pub ssh_host_port: u16, pub login: String }
pub trait ProcessProbe: Send + Sync { fn is_alive(&self, pid: u32) -> bool; }
impl VmManager { pub fn reconcile_run_records(&mut self, probe: &dyn ProcessProbe) -> Result<(), VmError>; }
pub const VM_HOST_SEGMENT: &str = "vm";
pub fn vm_host_id(parent_instance_id: &str, vm_name: &str) -> String;
pub struct VmHostLifecycle { /* host id, vm name, Arc<Mutex<VmManager>>, probe */ }
pub struct VmLifecycleKind { /* manager handle */ }
pub struct VmDerivedHosts { /* parent id, manager handle */ }
```

Start body: Info lines "booting <name>", "waiting for SSH on port <p>", the last lines of the qemu
stderr log on failure, "<name> is running"; ends `Completed{0}` or `Failed{reason}`. Stop body:
"powering down <name>", waits (≤ 120 s) for the pid to exit, then `Completed{0}`; past the wait it
reports failure without killing (the operator decides). Record: `vm/<name>/run.json` beside the
manifest.

### Delta

- **tddy-vm**: `registry.rs` (record + reconcile), `qemu.rs` (expose pid/monitor for the record;
  wait-for-exit helper), new `host_lifecycle.rs`, `derived.rs`; `Cargo.toml` (+ `tddy-host-service`;
  `tddy-task` is already a dependency — no cycle: host-service does not depend on tddy-vm).
- **tddy-host-service**: `derived_hosts.rs` `kind_segment` for `Vm`.
- **tddy-service**: `host.proto` enum value.
- **tddy-client-web** / **tddy-rust-typescript-tests**: regenerated `host_pb.ts`.
- **tddy-daemon**: register `VmLifecycleKind` + `VmDerivedHosts`; call `reconcile_run_records` at mount.

## Implementation Milestones

- [x] Run record + reconcile
- [x] Lifecycle provider (start, stop, state)
- [x] Derived source + enum
- [x] Wiring

## Testing Plan

`tddy-vm` integration tests with a fake `Vm` backend and a fake `ProcessProbe`, a tempdir library,
a real `TaskRegistry`. No real qemu.

## Acceptance Tests

**tddy-vm** — `packages/tddy-vm/tests/vm_host_lifecycle_acceptance.rs`
- `starting_a_vm_host_returns_a_task_whose_log_shows_boot_progress_and_ends_completed`
- `a_failed_boot_fails_the_task_with_the_boot_error` (and the error on stderr; the qemu stderr log tail is
  green's addition over the real `QemuVm`)
- `stopping_a_vm_host_returns_a_task_that_ends_when_its_process_is_gone`
- `a_vm_host_advertises_start_and_stop_and_refuses_every_schedule_operation`

**tddy-vm** — `packages/tddy-vm/tests/vm_run_record_acceptance.rs`
- `a_reloaded_manager_whose_vm_process_is_alive_reads_running_and_stops_cleanly`
- `a_reloaded_manager_whose_vm_process_is_gone_reads_stopped_and_removes_the_record`

**tddy-vm** — `packages/tddy-vm/tests/vm_derived_hosts_acceptance.rs`
- `library_vms_are_listed_as_vm_hosts_usable_only_while_running`

## Technical Debt & Production Readiness

_(populated during development)_

**Red-step baseline (2026-12-04):** `./dev cargo clippy -p tddy-vm -p tddy-host-service --all-targets --no-deps -- -D warnings`
clean. Red: 7 acceptance tests at `TODO(vm-lifecycle)` (`vm_host_id`, `reconcile_run_records`, `VmDerivedHosts::list`).

## Decisions & Trade-offs

- **Own node** (operator, 2026-12-04) with restart-surviving state — without it a VM started from the
  roster could not be stopped after a daemon restart.
- **Stop does not escalate to kill** past its wait: a VM's disk is the operator's.

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

### /validate-changes

Restacked onto `origin/master` (only this PR's two commits; base repointed to `master`): the diff
against the merge-base is this PR's files only, no leaked ancestor commits and no unplanned
deletions. Every Scope item and acceptance criterion is implemented (the seven acceptance tests
pass); `## Dependencies` surfaces (n1's task registry, n3's lifecycle port) are consumed, not
reimplemented; `## Boundaries` held (no schedule, `VmService` RPCs unchanged, no tools/UI work —
VMs reach the roster only through the resolver and the derived source the daemon registers).
`QemuVm::boot` now writes qemu's stderr to the console stderr log so a failed start task can carry
its tail.

### /validate-tests

`./test -p tddy-vm` green (387 tests) and `./test -p tddy-daemon` green (832 tests) on the
implemented tree.

### /validate-prod-ready

No `TODO(vm-lifecycle)` stub remains in the delivered surface; no test-only branches or fallbacks
added.

### /analyze-clean-code

This PR grew `packages/tddy-vm/src/registry.rs` from 495 to 552 production lines. The
restructure engine refused the `move_impl_members` seam (the run-record methods use items
private to the `registry` module), so the file is recorded as
`packages/tddy-vm/docs/code-issues/oversized-file-registry.md` and the split was not done by
hand.

## TODO

- [x] Record initial discovery (`2026-12-04-host-roster-vm-lifecycle-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p tddy-vm`, `./test -p tddy-daemon`) — 100% pass
- [x] Validate changes (/validate-changes)
- [x] Refactor issues from change validation
- [x] USER REVIEW — development complete (green-yolo run: the operator reviews the ready PR)
- [x] Validate tests (/validate-tests)
- [x] Refactor test issues
- [x] Validate production readiness (/validate-prod-ready)
- [x] Refactor production readiness issues
- [x] Analyze code quality (/analyze-clean-code)
- [x] Refactor code quality issues
- [x] Final validation (/validate-changes)
- [x] Linting and formatting (`cargo clippy -p tddy-vm -p tddy-daemon --all-targets -- -D warnings`, `cargo fmt`)
- [x] USER REVIEW — scope developed, every gap approved: ready to wrap (green-yolo run)
