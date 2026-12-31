# tddy-sandbox-runner architecture

`tddy-sandbox-runner` is the in-jail runner: it hosts the tool IPC service
and, under `--stdio`, the `SandboxService`, for the process that spawned it.
Since `#flat-t4` 12 (PR #1571) it builds no framed endpoint itself: it opens
both channels through the `StdioFraming` port.

## The exec plan

`ExecPlan` and `ExecPlanFile`, the values a launcher writes and `--exec-plan` reads, are in the
crate's `:api` (`api/exec_plan.rs`), so a launcher names them without linking the runner. What
touches the disk with a plan (reading it, resolving and unlinking its secret files, writing its
files) stays in `src/exec_plan.rs`; the crate root exports `run_exec_plan`.

## The stdio framing slot

`src/stdio_framing.rs` is an install slot copied from
`tddy-daemon-sandbox`'s: a process-wide `FramingSlot`
(`tddy-stdio-contract`) behind `install_stdio_framing(framing)` /
`stdio_framing()`. The library names no implementation; the binary chooses
one, because it is the one that knows what it is.

- `tddy-sandbox-runner-whole` (`whole/src/main.rs`) installs
  `tddy_stdio::framing()` once at startup.
- Tests that run the runner in-process install before they call:
  `tddy_stdio::framing()` in `tddy-integration-tests`'
  `sandbox_egress_relay_tls`, and `tddy_stdio_testing::framing()` in the
  daemon-sandbox egress-allowlist suite, the darwin wiring-tests'
  `sandbox_runner_acceptance`, and `tddy-sandbox-testkit`'s behaviour suite.
- A missing install fails loudly with `NoStdioFraming`; a second install is
  refused with `StdioFramingAlreadyInstalled` and keeps the first. There is
  no fallback to building an endpoint directly — that was allowlist row
  `P508` (`tddy-sandbox-runner` → `tddy-stdio`), now cut.

## Channels

Both call sites are in `src/runner.rs` and keep only which channel to open
and what to host on it; the framed pump stays in `tddy-stdio`:

| Call site | Channel | Transport stamped |
|---|---|---|
| `start_tool_ipc_server` | each accepted tool-IPC socket connection | `UnixSocket` |
| `serve_over_stdio` | this process's stdin/stdout | `Pipe` |

The framing is read once, before the accept loop, and cloned into each
connection task.
