# A local VM host starts and stops as a task and keeps its state across daemon restarts - PRD

**Date**: 2026-12-04
**PRD Type**: Enhancement
**Streak**: `#host-roster` 6/10 (`feature/host-roster/vm-lifecycle`)

## Affected Features

- docs/ft/vm/ (VM & image library) — VM state and start/stop
- [docs/ft/web/hosts-screen.md](../../web/hosts-screen.md) — a new derived host kind `vm`

## Summary

A VM of the daemon's VM library is a **host** (`<parent>/vm/<name>`, derived kind `vm`) with a
lifecycle of **start and stop only** (no scheduled shutdown). Start and stop run as tddy tasks: the
task log carries the boot progress and the qemu/serial log lines, and the task ends when SSH answers
(start) or qemu has exited (stop). A VM's run record (pid, monitor socket, SSH port) is written when it
boots, so after a daemon restart a still-running VM reads **running** and can be stopped, and one whose
qemu is gone reads **stopped**.

## Background

`VmManager` keeps state in memory: after a restart every VM reads `Defined`, and a still-running qemu
can no longer be stopped. `StartVm` blocks the RPC until SSH answers; there is no live output.

## Proposed Changes

### What's Changing

- `tddy-vm`: a run record next to the VM manifest, reconciled at load (pid alive → running with the
  monitor socket restored; else stopped, record removed); a `VmHostLifecycle` provider implementing
  n3's port (start/stop as tasks; state from the manager).
- A VM derived-host source so VM hosts are listed and resolvable (roster add, lifecycle resolver).

### What's Staying the Same

`VmService` RPCs and the VMs page; image build; demo VMs.

## Impact Analysis

### Technical Impact

`tddy-vm`, `tddy-host-service` (derived kind + source registration), `tddy-service` (`host.proto`
enum value), daemon wiring.

### User Impact

VMs can be put on a roster and started/stopped from it (n9, n10).

## Implementation Plan

One PR.

## Acceptance Criteria

- [ ] Starting a VM host returns a task whose log shows boot progress and ends completed when SSH answers.
- [ ] Stopping it returns a task that ends when the VM process is gone; state reads stopped.
- [ ] After a manager reload with the VM's process alive, the VM reads running and stops cleanly.
- [ ] After a reload with the process gone, the VM reads stopped and its run record is removed.
- [ ] A VM host advertises start and stop and refuses every schedule operation with a reason.

## References

- `docs/dev/1-WIP/2026-12-04-host-roster-vm-lifecycle.md` (changeset)
