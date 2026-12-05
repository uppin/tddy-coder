# 2026-12-05 — VM hosts: start/stop as tasks, run record across restarts
**Type:** Feature

A library VM is a host (`<parent>/vm/<name>`, derived kind `vm`) with start and stop only.

- `run_record` — `VmRunRecord { pid, monitor_socket, ssh_host_port }` in `run.json` beside the
  VM's manifest, written by `VmManager::start` and removed by `stop`; `ProcessProbe` /
  `OsProcessProbe` (`kill(pid, 0)`); `VmManager::reconcile_run_records` restores a live VM as
  `Running` with its `RunningVm` rebuilt from the record and counts it, and reads a dead one
  `Stopped` with the record removed.
- `host_lifecycle` — `VmHostLifecycle` (start/stop as kept, `host`-labelled tasks with an
  info line per step and the qemu stderr tail on a failed boot; stop waits up to `STOP_WAIT`
  for the process to exit and fails past it without killing; every schedule operation refused),
  `VmLifecycleKind` resolving `<parent>/vm/<name>`, `vm_host_id`, `VM_HOST_SEGMENT`.
- `derived` — `VmDerivedHosts` lists the library's VMs, usable only while running.
- `QemuVm::boot` keeps qemu's stderr in the console stderr log instead of discarding it, so a
  failed start task can carry its tail.

Open after this change: `oversized-file-registry.md` in this package's `docs/code-issues/` —
`registry.rs` is 552 production lines and the engine refused the run-record seam.
