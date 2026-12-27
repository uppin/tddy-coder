# 2026-12-26 — The live rust-analyzer suites run under Bazel

**Type:** Architecture Change
**Streak:** `#bazel-only-rust` 4/16 ([#1404](https://github.com/uppin/tddy-coder/pull/1404))

`tddy-code-restructuring`'s 58 suites that drive a live rust-analyzer are Bazel tests, with rust-analyzer, `rust-src`
and the standard library's dependencies pinned by SHA-256 to the workspace's Rust release. Running them showed four
defects, fixed with them.

| Package | Change |
|---|---|
| `tddy-code-restructuring` | the engine asks nothing typed of a loading server, does not believe its empty outline, and holds the close of a document not on disk until it has loaded |
| `tddy-lsp` | a server that exits fails its requests; rust-analyzer is started with cache priming off |
| `tddy-index-daemon` | `Warm` says ready only after it has searched the symbols |
| `tddy-workspace-bins` | `toolchain_on_path` also places rust-analyzer and names `rust-src` |
| `bazel/`, `tools/flat-dependencies` | `rust_analyzer.bzl`, `test_rust_analyzer = True`; `//bazel:rust-analyzer` is a build tool to the flat-dependency guard |

Open: [the agents' LSP tools give up on a cold server](../todo/2026-12-26-agents-lsp-tools-give-up-on-a-cold-server.md),
[queries reach a loading server](../todo/2026-12-26-index-daemon-queries-reach-a-loading-rust-analyzer.md), and two
rust-analyzer defects not reported upstream
([`didClose`](../todo/2026-12-26-rust-analyzer-exits-on-a-didclose-during-load.md),
[cache priming](../todo/2026-12-26-rust-analyzer-priming-end-poisons-a-cycle.md)).

Permanent docs: [build/bazel.md](../../ft/build/bazel.md),
[coder/rust-code-restructuring.md](../../ft/coder/rust-code-restructuring.md),
[coder/warm-code-intelligence-daemon.md](../../ft/coder/warm-code-intelligence-daemon.md),
[guides/bazel.md](../guides/bazel.md).
