# `tddy-demo-vm-service`

The `demo_vm.DemoVmService` handlers: per-session demo VM start, stop and status. About 330 production
lines in three modules; the longest function, `start_demo_vm_at_coordinate`, is 132 lines.

| Module | Holds |
|---|---|
| `activity_hub.rs` | `DemoVmState` and `DemoVmHandle`: the per-session VM table, `tddy_data_dir`, `user_resolver`, `rpc_activity` (shared) and `config` (a clone) |
| `demo_vm_coordinate_handlers.rs` | `impl DemoVmState`: start, stop and status at a coordinate |
| `demo_vm_service.rs` | `DemoVmServiceImpl`, the thin `DemoVmService` adapter over a `DemoVmState`; `DemoVmServiceImpl::new(state)` |

`tddy-daemon` builds the one service (`runtime/mount_demo_vm.rs`), over the session host's data root, caller
resolver, idle tracker and config, gives it to the host with `DaemonSessionHost::with_demo_vm`, and serves the
same one on its local socket, so every transport reads one VM table. `tddy-session-lifecycle` does not depend on
this crate. This crate depends on `tddy-daemon-kernel/api` and `/config`, `tddy-changeset/api`, `tddy-vm/api` and
`tddy-workflow-recipes/api`, and on none of the session crates.

## The VM backend

The handlers boot and shut down through the `Vm` port of `tddy-vm/api`, held as `DemoVmState.vm`. The
daemon puts `QemuVm` in the state it builds. With none installed a start is refused with
`FAILED_PRECONDITION`; there is no fallback.

The state also holds the `DemoPlans` port of `tddy-workflow-recipes/api`, which reads the session's
`demo-plan.md`; the daemon passes `SessionDemoPlans`. A start on a host without one is refused the same way.
