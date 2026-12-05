# 2026-12-05 — A local VM host starts and stops as a task and keeps its state across daemon restarts

The sixth node of the `#host-roster` streak ([#1125](https://github.com/uppin/tddy-coder/pull/1125)):
a library VM is a host with a start/stop lifecycle, and its state survives a daemon restart.

- **tddy-vm** — `VmRunRecord` (`run.json` beside the VM's manifest, written on boot and removed
  on stop), `ProcessProbe` / `OsProcessProbe`, and `VmManager::reconcile_run_records`, which
  restores a VM whose qemu is still alive as running (and stoppable through its monitor socket)
  and reads a dead one stopped, dropping its record. `VmHostLifecycle` and `VmLifecycleKind`
  implement the lifecycle port from #1122: start and stop run as kept, `host`-labelled tasks
  whose log carries the boot progress (and the qemu stderr tail on failure); stop waits for the
  qemu process to exit and refuses every schedule operation. `VmDerivedHosts` lists library VMs
  as derived hosts of kind `vm`, usable only while running.
  See `packages/tddy-vm/docs/changesets/2026-12-05-host-roster-vm-lifecycle.md`.
- **tddy-service** — `host.proto`: `DERIVED_HOST_KIND_VM = 3`; the generated `host_pb.ts` in
  `tddy-client-web` and `tddy-rust-typescript-tests` regenerated.
- **tddy-host-service** — `kind_segment` maps the `vm` kind.
- **tddy-daemon** — one `VmManager` is built in `open_served` and shared by `VmService`, the
  hosts roster and the lifecycle resolver; `wire_host_roster` registers the `vm` kind provider
  and the VM derived source, and `mount_session_services` reconciles the run records before
  anything serves.

Decisions worth finding later: stop never escalates to a kill past its wait (a VM's disk is the
operator's); a run-record write failure is logged, never failed into a boot that already
succeeded. This PR also grew `packages/tddy-vm/src/registry.rs` past 500 production lines
(495 → 552); the restructure engine refused the `move_impl_members` seam into `run_record.rs`
(the methods use items private to the `registry` module), so the split is recorded open in
`packages/tddy-vm/docs/code-issues/oversized-file-registry.md` rather than done by hand. The
streak's successors consume this surface: n7 (schedules), n8–n10.
