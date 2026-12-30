# `tddy-demo-vm-service`

The `demo_vm.DemoVmService` handlers: per-session demo VM start, stop and status. About 330 production
lines in three modules; the longest function, `start_demo_vm_at_coordinate`, is 132 lines.

| Module | Holds |
|---|---|
| `activity_hub.rs` | `DemoVmState` and `DemoVmHandle`: the per-session VM table (shared with the host), `tddy_data_dir`, `user_resolver`, `rpc_activity` (shared) and `config` (a clone) |
| `demo_vm_coordinate_handlers.rs` | `impl DemoVmState`: start, stop and status at a coordinate |
| `demo_vm_service.rs` | `DemoVmServiceImpl`, the thin `DemoVmService` adapter over a `DemoVmState`; `DemoVmServiceImpl::new(state)` |

The daemon host builds the state (`DaemonSessionHost::demo_vm_service_state()` in
`tddy-session-lifecycle`) and hands it to the constructor; the constructor takes the state, not the host, so
the type lives in this crate. It depends on `tddy-daemon-kernel`, `tddy-session-activity`, `tddy-vm/api` and
`tddy-workflow-recipes/api` and on none of the session crates. `tddy_session_lifecycle` re-exports the three
modules.

## The VM backend

The handlers boot and shut down through the `Vm` port of `tddy-vm/api`, held as `DemoVmState.vm`. The
daemon installs `QemuVm` with session-lifecycle's `with_demo_vm`. With none installed a start is refused with
`FAILED_PRECONDITION`; there is no fallback.

The same call installs the `DemoPlans` port of `tddy-workflow-recipes/api`, which reads the session's
`demo-plan.md`; the daemon passes `SessionDemoPlans`. A start on a host without one is refused the same way.
