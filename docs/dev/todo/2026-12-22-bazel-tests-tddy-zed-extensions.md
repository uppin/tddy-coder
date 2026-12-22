# 2026-12-22 — Bazel: `tddy-zed-extensions` is not built by Bazel

**Category:** Future enhancement
**Source:** `#bazel-rust` 8/11 (PR #1299, `feature/bazel-rust/session-libs`)

## Why it was deferred

The whole crate is left out of the Bazel build: it has no `BUILD.bazel`, and neither it nor its tests are in
`bazel/acceptance/session-libs.txt`. cargo still builds and tests it (`./test -p tddy-zed-extensions`, CI).

Its dependency `tree-sitter` (feature `wasm`) pulls `wasmtime-c-api-impl` 36, whose `build.rs` runs
`cmake -P cmake/install-headers.cmake` to install the C API headers (and to configure `wasmtime/conf.h`
from `conf.h.in`), and tree-sitter's own build script compiles its wasm support against those headers.
`cmake` is not on the runner's PATH — `scripts/bazel-acceptance.sh` runs under `env -i` with a nix-free
PATH — so the build script fails with `failed to spawn cmake: No such file or directory`.

That is more than a `crate.annotation`: a hermetic cmake (BCR `rules_foreign_cc` prebuilt cmake, handed to the
build script as a tool) is a new dependency the operator has not approved, and the other way — replacing the
build script with a hand-written `conf.h` and `DEP_WASMTIME_C_API_INCLUDE` — has to track the crate's feature
list. Decision, 2026-12-22 (the planning rule for native builds): leave the crate out and record it here.

Dependents that are blocked the same way: `tddy-tools-cli` and `tddy-index-daemon` (both depend on `tddy-zed-extensions`).

## What would close it

- **Provide cmake hermetically** — add `rules_foreign_cc` (its prebuilt cmake toolchain) as a `bazel_dep`, expose the cmake
  binary as `build_script_tools` of `wasmtime-c-api-impl` through a `crate.annotation`, and set
  `CMAKE` / `PATH` for that build script. Then add `packages/tddy-zed-extensions/BUILD.bazel`.
- **Tests left out once it builds** — `tests/code_actions.rs`, `tests/language_server_acceptance.rs`
  (both start the `fake_lsp` binary and, through `tddy-code-restructuring`, may run git/rust-analyzer) and
  `tests/wasm_command_acceptance.rs` (runs a workspace binary): give the crate `test_bins = {"fake_lsp": "//packages/tddy-lsp:bin-fake_lsp"}` (`#bazel-rust-2` 4/19, skill lesson 46)
  and hand the path through `tddy_workspace_bins::absolute_program` where the test gives the child another working directory. Its `[[bin]] fake_lsp` is `tddy-lsp`'s `tests/bin/fake_lsp.rs`: an `alias` to
  `//packages/tddy-lsp:bin-fake_lsp`, as `tddy-code-restructuring` does.

## Tests left out once the crate builds (`#bazel-rust-2` 19/19)

| Test | Why it is left out |
|---|---|
| `packages/tddy-zed-extensions/tests/code_actions.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-zed-extensions/tests/language_server_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-zed-extensions/tests/wasm_command_acceptance.rs` | runs a workspace binary |

`bazel/acceptance/zed-cmake.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.
