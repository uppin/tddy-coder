# 2026-12-22 — Bazel: `tddy-zed-extensions` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 19/19 (`feature/bazel-rust-2/zed-cmake`, PR #1317) — build(bazel): build tddy-zed-extensions with a hermetic cmake, then index-daemon, lsp-executor, tools and sandbox-app

## Why it was deferred

`tddy-zed-extensions` builds under Bazel (its `tree-sitter` wasm build runs the hermetic cmake) and 2 of its 3 planned exclusions pass as they are. One file stays out. cargo still runs it (`./test -p tddy-zed-extensions`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-zed-extensions/tests/language_server_acceptance.rs` | the test process **aborts (SIGABRT)** about 1 run in 20 when the host is loaded (load average 60-80; `--runs_per_test=20 --local_test_jobs=8`; twice in two stress runs, once alone at 20 runs, never in 40 or 120 runs of the target alone). The macOS crash report puts the abort in `wasmtime::runtime::vm::sys::unix::machports::handler_thread` (wasmtime 36.0.19's Mach-port trap-handler thread, `abort()` at its `mach_msg` failure or unexpected-message branches), with the main thread inside a signal frame in `Stdout::flush`; no message reached `test.log`. |

`bazel/acceptance/zed-cmake.txt` lists the file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

The cause is not found, and it may be a real crash on macOS rather than a test one: the daemon and Tddy Desktop load the same wasm grammars through the same wasmtime. `./test` runs cargo with `--test-threads=1`, which would hide it; Bazel runs a test binary's tests on threads.

- Reproduce: `bazel test //packages/tddy-zed-extensions:all --runs_per_test=20 --nocache_test_results --local_test_jobs=8 --test_env=RUST_BACKTRACE=1` while the host is busy; the reports are in `~/Library/Logs/DiagnosticReports/test-language_server_acceptance-*.ips`.
- Try `Config::macos_use_mach_ports(false)` (wasmtime's signal-handler mode) on both engines — `src/grammar.rs` (`tree_sitter::wasmtime::Engine::default()`) and `src/wasm/host.rs` (`Engine::new(&config)`) must agree, wasmtime asserts it — and one shared process-wide engine instead of one per grammar load; run it 100 times at 8 jobs.
- If it still aborts, file it upstream with the crash report. Then drop the `excluded` line.
