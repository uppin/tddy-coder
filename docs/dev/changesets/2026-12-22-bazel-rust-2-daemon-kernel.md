# 2026-12-22 — Bazel: daemon-kernel

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 9/19 (`daemon-kernel`, #1311, stack `sibling-sources` position 4 of 10, on `master`)

- **11 crates on Bazel**, each a `packages/<crate>/BUILD.bazel` of one `tddy_rust_crate` call with `deps` and `dev_deps` taken from `cargo metadata`:
  `tddy-acp`, `tddy-app-debug`, `tddy-coding-subagent`, `tddy-daemon-kernel`, `tddy-daemon-auth`, `tddy-spawn`, `tddy-telegram`, `tddy-terminal-rpc`,
  `tddy-worktree-service`, `tddy-host-service`, `tddy-tool-engine`. They moved from `_OFF_BAZEL` to `_ON_BAZEL` in the root `BUILD.bazel` (n1's rule).
  `tddy-terminal-rpc` is the third codegen build script: `build_script = True`, `protoc = True`, `build_deps = ["//packages/tddy-codegen"]`; its
  prost pass, the tonic pass into `OUT_DIR/tonic_terminal_session/` and the descriptor set all work with n2's options. `tddy-coding-subagent` starts the
  `tddy-acp-stub` binary (`test_bins`). The root exports `dev.daemon.yaml` and `dev.desktop.yaml`, which `tddy-daemon-auth`'s tests copy; its `dependency_boundary_unit` and
  `tddy-daemon-kernel`'s `telegram_extraction_shape` run `cargo metadata` / read sibling sources (`test_data` plus `CARGO`).
- **211 test targets, 17 test files left out.** The plan excluded 64 files; 47 passed as they were and moved to `test` lines. Left out (the TODOs say the real cause per file):
  `tddy-daemon-auth` 2 (`tddy-daemon-livekit` and `tddy-livekit` are off Bazel); `tddy-spawn` 2 (each `include_str!`s a sibling crate's source at compile time, which needs a
  `test_compile_data` macro option); `tddy-tool-engine` 7 (`rg` is a host tool, a real `ssh` alias, three tests reading web packages that have no BUILD, one needing
  `tddy-session-lifecycle`); `tddy-worktree-service` 6 (LiveKit and `tddy-session-lifecycle` off Bazel for three, the stub git has no `upload-pack` for one, `tmux` is a host tool for two).
  Three TODOs deleted (nothing left out: `coding-subagent`, `daemon-kernel`, `host-service`).
- **One test returns:** `tddy-service`'s `unbundle_service_split` reads `tddy-terminal-rpc`'s `.proto`; a `proto` filegroup in the moved crate joins its `test_data`,
  and the file leaves `codegen.txt`'s exclusions for this list. `2026-12-22-bazel-protobuf-codegen-build-scripts.md` drops `tddy-terminal-rpc`; only `tddy-index-daemon` (19/19) remains.
- **List:** `bazel/acceptance/daemon-kernel.txt` (211 `test` lines, 11 `build`, 17 `excluded`); `scripts/bazel-acceptance.sh --all` passes (21 lists, 728 tests).
- **Rebased onto #1320** (the stub git): the macro's `git_stub = True` default put `tddy-git-stub` and `TDDY_GIT_BIN` into these crates' tests, and `tddy-spawn` and
  `tddy-worktree-service` gained the `tddy-workspace-bins` dev-dependency in Cargo, so their BUILD files did too.
- **Stressed** (sandboxed, uncached, load 35-80): `tddy-host-service-unit` 20 runs, `tddy-spawn` (20 targets) and `tddy-worktree-service` (21 targets) 5 runs each: 0 failures. A first `--runs_per_test=3` over four crates at load 120-245 had failed `tddy-host-service-unit` 3 of 3 (a fake `gh` "did not answer within 5s"); it was load.
- **Checked:** negative control on `tddy-coding-subagent`'s `fs_port` guard: a planted `std::fs::read` in `src/lib.rs` failed the guard naming `src/lib.rs:39`; restored.
- **One Rust change, no cargo or CI change:** `tddy-spawn/tests/grpc_spawn_contract.rs` reads `../src/spawner.rs` with a relative `include_str!` (the same file for cargo). Skill lesson 49.
