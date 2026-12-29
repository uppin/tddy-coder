# 2026-12-28 — The sandbox runner, the build plugins and the VM behind interfaces and wiring

**Type:** Refactor

PR #1544 (`#flat-t4`) cuts the allowlist rows `P45`-`P49` (`tddy-bsp` → the five `tddy-build-*` plugins),
`P387` (`tddy-vm` → `tddy-build-qemu`), `P169` (`tddy-demo-vm-service` → `tddy-vm`), `P161`, `P225`, `P227` and
`P377` (`tddy-daemon-sandbox`, `tddy-sandbox-darwin`, `tddy-sandbox-qemu`, `tddy-tools` →
`tddy-sandbox-runner`). No wire or file format changes.

- `tddy-build-plugins` (`tddy-build/plugins`) is new wiring: it assembles the plugin registry, which the
  programs hand to the build server, the `build` dispatch and `tddy_vm::build_vm_image`. `tddy-coder` receives it
  in `RunEngines`.
- `tddy-vm/api` holds the `Vm` port and its values. `VmAccel::host_default()` is `tddy_vm::host_default_accel()`.
  The daemon installs `QemuVm` with `with_demo_vm`; a host without one refuses a demo VM start.
- `tddy-sandbox-runner/api` holds the host side's traits, values and the `HostRelay` port. The daemon installs
  `RunnerHostRelay` with `install_host_relay`; `tddy-sandbox-qemu` takes it from its `whole/`.
- The egress log's helpers and the runner env (`process_jail_env`, `scratch_runner_env`) are in the library
  `tddy-sandbox-rules`, which their callers name directly. They had landed in `tddy-sandbox-runner` with #1483,
  which re-created `P225` and `P161`; behaviour unchanged.
- `tddy-sandbox-darwin` no longer re-exports the runner; `tddy-tools` has its own AF_UNIX connector.
- The jail suites that drive a real relay are in `tddy-daemon-sandbox/whole/wiring-tests`.
- `tddy-build-plugins`, the two interfaces and the moved suites add no allowlist row.

Durable reference: [the sandbox](../../packages/tddy-sandbox/docs/architecture.md),
[the build](../../packages/tddy-build/docs/architecture.md),
[the demo VM service](../../packages/tddy-demo-vm-service/docs/demo-vm-service.md).
