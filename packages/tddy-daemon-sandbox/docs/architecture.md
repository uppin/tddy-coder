# tddy-daemon-sandbox architecture

`tddy-daemon-sandbox` orchestrates jailed sessions and workspace tool sandboxes (see
[task-and-action-services.md](task-and-action-services.md) for the two RPC services it serves and
[jail-exit-watch.md](jail-exit-watch.md) for exit watching). Since `#flat-t4` 11 (PR #1550) it
names no platform backend: the backend choice lives in wiring, behind a port in its interface.

## Parts

| Part | Class | Role |
|------|-------|------|
| `packages/tddy-daemon-sandbox/api` (`tddy_daemon_sandbox_api`) | `:api` | Values and ports only — no state, no spawn. Holds `SessionScopedResource`, `RUNNER_PID_FILE`, `workspace_sandbox_platform_support()`, the `SandboxBackend` port, `NoSandboxBackend` / `SandboxBackendAlreadyInstalled`, and the workspace jails (`workspace_jail.rs`): `ToolDispatchOutcome`, `WorkspaceSandboxSpec` and the `WorkspaceSandbox`, `WorkspaceSandboxProvisioner` and `WorkspaceJails` ports. |
| `packages/tddy-daemon-sandbox` (`tddy_daemon_sandbox`) | deep | Plan building, session and tool-sandbox orchestration, and spawning through the port. It re-exports the api as `tddy_daemon_sandbox::api`, holds the jail registry and `HostWorkspaceJails` (`src/workspace_jails.rs`, `WorkspaceJails` over the registry and a provisioner), and holds the backend install slot (`src/sandbox_backend_slot.rs`, beside the stdio-framing slot). It depends on no backend crate. |
| `packages/tddy-daemon-sandbox/whole` (`tddy_daemon_sandbox_whole`) | wiring | `PlatformSandboxBackend`: QEMU when `TDDY_SANDBOX_BACKEND=qemu`, else Seatbelt on macOS and cgroups + namespaces on Linux, checked per spawn. `install_platform_sandbox_backend()` installs it. |

Light callers that need only the shared values depend on the `:api`, not the deep crate:
`tddy-cli-sessions` (`SessionScopedResource`), `tddy-daemon-livekit` and `tddy-session-activity`
(`RUNNER_PID_FILE`, `workspace_sandbox_platform_support`), `tddy-daemon-rpc` and
`tddy-session-split` (the workspace jails). `tddy-session-lifecycle` builds `HostWorkspaceJails`
over the host's own registry and provisioner and hands it to the split topic, so a jail a split
start provisions is the one tool dispatch finds.

## The backend port and install slot

`SandboxBackend::spawn_plan(fs, plan, materializer)` spawns an already-assembled `SandboxPlan`
(the plan, materializer and handle types come from `tddy-sandbox/api`). `tddy-daemon-sandbox`
reads the installed backend from a process-wide `OnceLock` slot:

- `install_sandbox_backend(backend)` — called once at startup by the binary, because the binary
  chooses the implementation; a second install fails with `SandboxBackendAlreadyInstalled`.
- `sandbox_backend()` — fails with `NoSandboxBackend` until installed, which converts to
  `SandboxError::Unsupported` naming the missing install, so a caller that forgot it fails
  loudly rather than falling back to an unconfined spawn.

Programs that install the platform backend: `tddy-daemon` (`runtime/build_context.rs`),
`tddy-sandbox-app` and `tddy-tools-cli` (each `let _ =` beside the stdio-framing install).
The slot shape follows the crate's existing stdio-framing slot; a parameter was rejected because
`SandboxPorts` is a contract that cannot name `SandboxPlan`, and threading a second handle would
change every caller in agent-launch, session-lifecycle, daemon-rpc, session-split and sandbox-app.

The macOS toolchain probe `detect_allow_read_paths` lives in the deep crate's `runner_paths.rs`
(beside its own `otool` probe), so building a plan never needs a backend.

## The stdio framing slot

`src/stdio_framing.rs` is this crate's install slot for the `StdioFraming`
port (`tddy-stdio-contract`): a process-wide `FramingSlot` behind
`install_stdio_framing(framing)` / `stdio_framing()`, re-exported from
`src/lib.rs`. `bridge_sandbox_stdio` reads it, and so does every jail the
daemon talks to over its pipes. The binary installs
`tddy_stdio::framing()` once at startup; a missing install fails with
`NoStdioFraming`, a second with `StdioFramingAlreadyInstalled`. There is no
fallback.

This slot is the template the other free-function readers copy:
`tddy-sandbox-runner` and `tddy-supervisor` each hold their own
`src/stdio_framing.rs` of the same shape since `#flat-t4` 12 (PR #1571),
which cut their direct `tddy-stdio` dependencies (rows `P508`, `P553`).
The full slot and installer table lives in
[`tddy-stdio`'s endpoint doc](../../tddy-stdio/docs/stdio-endpoint.md#the-stdioframing-port).

## Tests that spawn a real jail are wiring tests

A suite that spawns a real jail must install a backend, so it cannot live in a deep package:

- daemon-sandbox jail suites: `packages/tddy-daemon-sandbox/whole/wiring-tests`
- session-lifecycle jail suites: `packages/tddy-session-lifecycle/whole/jail-tests`
- daemon-rpc jail suites: `packages/tddy-daemon-rpc/whole/wiring-tests`
- darwin's `profile_loopback_validity` suite: `packages/tddy-sandbox-darwin/whole/wiring-tests`

Each installs the platform backend (beside its framing install) before spawning.

## Still open

`tddy-daemon-sandbox` still depends on `tddy-sandbox-recipes` (row `P160`): five of its files build
jail plans with the recipes. It is follow-up node 47c of `#flat-t4`. The preferred way to cut it is
to move the plan values into a contract and make the lowering a library, so that no session host gets
an argument; that is not proven yet. The other way is a recipes `:api` plus a `SandboxRecipes` port
installed beside `SandboxBackend`. Folding recipes into daemon-sandbox was rejected: it deletes a
crate and grows a deep module.
