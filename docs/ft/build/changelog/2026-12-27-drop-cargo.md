# 2026-12-27 — Bazel is the only thing that builds the Rust

**Type:** Feature (build infrastructure)
**Branch:** `feature/bazel-only-rust/drop-cargo` (local preview of master; no pull request)

- **The required checks are Bazel's.** `Rust tests` is `bazel.yml`'s sum: the affected selection
  built and tested in four shards plus a `-c opt` release build. `Rust lint` is its lint:
  `scripts/bazel-lint.sh`, clippy with `-Dwarnings` and rustfmt over every Rust target. Both run on
  every ready pull request and on `master`. `#forcebuild` on a draft dispatches `ci.yml`,
  `bazel.yml` and `vm-tests.yml`; the old comment-started Bazel-only check and its workflow are
  gone.
- **The cargo jobs of CI are gone**, with their caches, the runner configuration and the two
  filtersets. `ci.yml` keeps the build and packaging jobs, the LiveKit leg and `Generated code`.
  No workflow, action or root script builds Rust with cargo; `scripts/cargo-free.ts` is the guard.
- **The commands**: `./test -p <pkg>` (`--test <name>`, `--lib`, a name filter, `--` for the test
  binary's arguments) runs Rust tests with Bazel; `scripts/bazel-lint.sh //packages/<pkg>:all` is
  the scoped lint; `scripts/bazel-acceptance.sh --all` checks every crate;
  `scripts/bazel-livekit.sh` runs the suites that join a LiveKit server; `scripts/bazel-run.sh`
  builds and runs. A test that needs a host capability is run by its label with `--config=<tag>`
  (`scripts/bazel-run.sh test --config=qemu //packages/<pkg>:nonhermetic-test-<stem>`), and a
  LiveKit suite through `scripts/bazel-livekit.sh //packages/<pkg>:nonhermetic-test-<stem>`.
- **The lock file is checked.** `scripts/cargo-lock.ts` refuses a `Cargo.lock` that lags the
  manifests and the check fails `Generated code`: Bazel resolves what the lock file is missing by
  itself and says nothing, so bring `Cargo.lock` with every dependency change, by hand.
- **The nix shell carries no cargo tooling for this repository's build**: the CI test runner and
  the Tauri CLI are out, and its Rust is the 1.94.1 release Bazel pins, so rust-analyzer and the
  compiler agree. The shell still has cargo for the product's own cargo features (the restructure
  engine's compile gate, `tddy-tools analyze coverage` over a users' cargo project).
- **Docs:** [`docs/ft/build/bazel.md`](../bazel.md),
  [`docs/dev/guides/bazel.md`](../../../dev/guides/bazel.md),
  [`docs/dev/guides/ci.md`](../../../dev/guides/ci.md), and AGENTS.md.
