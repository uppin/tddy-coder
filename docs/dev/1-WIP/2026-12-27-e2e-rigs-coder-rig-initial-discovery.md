# Initial Discovery: drive the tddy-coder program from the workflow suites instead of linking it

**Changeset**: [2026-12-27-e2e-rigs-coder-rig.md](./2026-12-27-e2e-rigs-coder-rig.md)
**Date**: 2026-12-27
**Passes**: 1

## Combined Conclusions

- **Every `tddy-e2e` test program links the production graph.** Measured with one `bazel query` at `30fb90743`: each of
  the 24 suites (and the library's unit target) reaches **90** of our own `rust_library` targets and **555** third-party
  crates. That includes the suites which only read a shell script. Each `tddy-livekit-compat-tests` suite reaches 93 and 542.
- **The cause is the package, not the test.** `tddy_rust_crate` (`bazel/rust.bzl`) gives every `tests/*.rs` target
  `lib_deps + normal_deps + test_deps`: all dependencies of its package. A rig is lean only in a lean package of its own.
- **The binary already serves what the in-process rigs rebuild.** `tddy-coder --agent stub --grpc 0` serves
  `tddy.v1.TddyRemote` and `terminal.TerminalService` on one port (`packages/tddy-coder/src/run.rs`, `run_full_workflow_tui`)
  and logs `gRPC server listening on <addr>` to `<session-dir>/logs/debug.log`. `stdio_remote_control_acceptance` uses this today.
- **The wire types are what drags the graph in.** Rigs take `tddy_service::gen` and `tddy_service::proto::terminal` from
  `tddy-service`, which depends on `tddy-core`, `tddy-tui` and `tddy-workflow`. The `.proto` files import nothing else.
- **The flat-dependency guard can hold the result.** `tools/flat-dependencies/guard.py` judges each edge by class;
  a rig needs a class that may reach wire-protocol targets only (operator rule, 2026-12-27). A test that needs a crate's
  `:api` is an integration test.

## Exploration 1

### Classification of the 24 targets #1446 tags `e2e`

| Targets | How they reach the code under test | Treatment |
|---|---|---|
| `askpass_helper_shipping`, `clone_helper_shipping`, `desktop_dev_script`, `dev_livekit_script`, `dev_process_script`, `dev_runtime_binaries`, `install_script`, `sandbox_runner_shipping_acceptance`, `web_dev_script` | read or run repository scripts; import only `tddy_e2e::{dev_script_contract, install_contract, web_dev_contract, test_util}` | lean package, no production edge |
| `install_supervisor` | runs `./install`, then parses the result with `tddy_supervisor::config` and reads `tddy_daemon_kernel::config` constants | package with those two edges only: a config contract, not a rig |
| `grpc_clarification`, `grpc_full_workflow`, `pty_full_workflow` | `Presenter` + tonic server on threads of the test | client of a `tddy-coder` child over gRPC |
| `grpc_terminal_rpc` (8 of 9), `grpc_reconnect_acceptance`, `grpc_concurrent_resize`, `virtual_tui_sessions`, `virtual_tui_snapshot` | the same, plus `TerminalServiceVirtualTui` | the same, over `terminal.TerminalService` |
| `grpc_terminal_rpc::virtual_tui_large_echo_char_by_char_direct_vt100` | `start_virtual_tui_session` directly | in-process by design: belongs beside `tddy-tui-testkit/tests/virtual_tui.rs` |
| `rpc_frontend_resize` | pure functions of `tddy-tui-testkit::input_encoding` | unit test of that library |
| `stdio_remote_control_acceptance`, `pty_clarification` | already spawn the binary | move; swap the wire types |
| `tddy_image_chain_acceptance`, `vm_cgroups_acceptance`, `vm_workspace_tool_sandbox_acceptance` | `tddy-vm-testkit` drives a guest | package with that edge only |
| `tddy-daemon` `relay_e2e_acceptance`, `tddy-lsp-executor` `e2e_test` | call library APIs over in-memory fakes; no program under test | integration tests with a misleading name; #1446 stops running them because of it |

`tddy-livekit-compat-tests`: `livekit_terminal_rpc` and `terminal_service_livekit` use
`tddy_e2e::spawn_presenter_with_view_connection_factory`; the other suites are contract tests of the LiveKit adapter itself.

### Not e2e: 100+ `*_acceptance` suites that start a program

`tddy-daemon-rpc`, `tddy-daemon`, `tddy-index-daemon`, `tddy-code-restructuring`, `tddy-agent-launch` and others start a
stub agent, git or `tddy-tools` *as a collaborator* and call their own crate's API. The crate is the subject, so linking it
is the point. Out of scope.

### Sequence

1. `grep` for `e2e|external|livekit` tags in `BUILD.bazel`/`*.bzl`; PR #1446's `bazel/rust.bzl` patch (`_e2e_tags`).
2. A scan of every `packages/**/tests/*.rs` for spawned programs and `tddy_*::` paths.
3. Read `packages/tddy-e2e/{BUILD.bazel,Cargo.toml,src/lib.rs,src/test_util.rs}` and all 24 suites' imports.
4. Read `bazel/rust.bzl` (`tddy_rust_crate`), `packages/tddy-service/{build.rs,build/core_services.rs,src/lib.rs}`.
5. Read `packages/tddy-coder/src/run.rs` around the gRPC servers; `packages/tddy-demo/src/main.rs`.
6. Read `docs/dev/guides/{bazel,ci,testing,flat-dependencies}.md`, `tools/flat-dependencies/{guard.py,crates.json}`.
7. `packages/tddy-livekit/src`: `client.rs`, `envelope.rs`, `chunking.rs` and `token.rs` use no service type; only
   `room_roster.rs` imports `tddy_service`, and only `participant.rs` imports `tddy_changeset`.
8. `bazel query … --output=graph` over both packages, closures counted per target.

## Exploration 2: the built program against the in-process suites (2026-12-27)

`tddy-coder --agent stub --recipe tdd --stdio --grpc 0`, started in a temporary git repository and driven over stdio by a
throwaway script that answered every question with its first option:

- 19 state transitions, the same list and order as `EXPECTED` in `grpc_full_workflow.rs`, in 0.2 s.
- The questions were `Feature scope`, `Constraints` and `Permission`, and one document to approve.
- `WorkflowComplete` carried `ok`, and `ModeChanged(FeatureInput)` followed it.
- `--prompt "CLARIFY test feature"` gave the same questions and result.
- A subscriber that connects late gets a snapshot of the current mode first (`open_view_stream` in
  `packages/tddy-service/src/service.rs`), so a question that is already open is not lost.

No product change is needed. The recipe must be named: without `--recipe` the program runs `free-prompting`.
