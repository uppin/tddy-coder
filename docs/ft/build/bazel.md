# Bazel build of the Rust crates

**Status:** 🚧 Partial — `tddy-fs`, the seven wave-1 leaf crates and seven domain libraries (`tddy-log`, `tddy-graph`, `tddy-workflow`, `tddy-agent-skills`, `tddy-credentials`, `tddy-code-analysis`, `tddy-usage`), and six process crates (`tddy-task`, `tddy-metrics`, `tddy-sandbox`, `tddy-subagent-worktree`, `tddy-acp-stub`, `tddy-git-clone`), and nine runtime crates (`tddy-actions`, `tddy-credential-sync`, `tddy-lsp`, `tddy-metrics-store`, `tddy-process-capture`, `tddy-pty`, `tddy-remote-shell`, `tddy-sandbox-cgroups`, `tddy-semantic-index`), `tddy-rpc` (its `build.rs` runs with a prebuilt protoc from `toolchains_protoc`), and `tddy-code-restructuring`, `tddy-git`, `tddy-session-store` on Bazel, and `tddy-changeset`, `tddy-session-catalog`, `tddy-session-actions` and `tddy-session-worktree` (`tddy-zed-extensions` came later, with its cmake), and the transport crates `tddy-connectrpc`, `tddy-daemon-extensions`, `tddy-room-client`, `tddy-stdio`, `tddy-tauri-rpc` and `tddy-toolcall`, and `tddy-agent-backend`, `tddy-coding-agent-specs` and `tddy-workflow-engine`, and `tddy-core`, `tddy-presenter`, `tddy-tui`, `tddy-ssh-key` and `tddy-sandbox-recipes`, and the test support crates `tddy-testing-commons` and `tddy-sandbox-fixtures`, and the protobuf-codegen roots `tddy-supervisor`, `tddy-build` and `tddy-service`, and the service-client crates built on them (`tddy-accounts`, `tddy-build-docker`, `tddy-build-rust`, `tddy-build-typescript`, `tddy-github`, `tddy-projects`, `tddy-remote-git-repo`, `tddy-session-sync`, `tddy-tui-testkit`, `tddy-github-inbox`, `tddy-session-tool-client`, `tddy-discovery`, `tddy-work-queue`), and the daemon crates (`tddy-acp`, `tddy-coding-subagent`, `tddy-daemon-kernel`, `tddy-daemon-auth`, `tddy-spawn`, `tddy-telegram`, `tddy-terminal-rpc`, `tddy-worktree-service`, `tddy-app-debug`, `tddy-host-service`, `tddy-tool-engine`), and `tddy-workflow-recipes` (its build script is replaced by a test that checks the committed `generated/` files), and the sandbox crates (`tddy-model-registry`, `tddy-sandbox-runner` with its binary, `tddy-screen-sharing`, `tddy-sandbox-darwin`, `tddy-sandbox-testkit`), and the VM and QEMU crates (`tddy-build-qemu`, `tddy-build-buildroot`, `tddy-sandbox-qemu`, `tddy-vm`, `tddy-vm-build`, `tddy-vm-testkit`), and the session crates (`tddy-daemon-sandbox`, `tddy-session-files`, `tddy-integration-tests`, `tddy-bsp`, `tddy-demo-runner`, `tddy-session-activity`, `tddy-session-agents`), and the coder crates (`tddy-coder`, `tddy-agent-launch`, `tddy-cli-sessions`, `tddy-session-driver` with its binary, `tddy-session-split`, `tddy-host-roster`, `tddy-demo`, `tddy-demo-vm-service`), and the crates behind a hermetic cmake (`tddy-zed-extensions`, whose `tree-sitter` wasm build runs `cmake` from `rules_foreign_cc`; `tddy-index-daemon`, `tddy-lsp-executor`, `tddy-tools`, `tddy-sandbox-app`), and the tests that start workspace binaries (`test_bins`); every crate of the workspace has a `BUILD.bazel` as of `#bazel-rust-3` 10/12 (`#1348`), and what is still off is the backlog the TODOs in `docs/dev/todo/` name by cause (the tests recorded per crate)

A build of the Rust workspace **without nix**. Bazel is the only thing that builds this repository's
Rust: the shipped command-line binaries, what the developer commands run, and CI's tests and lint
(the required checks `Rust tests` and `Rust lint`). Every worktree on a host shares one download cache
and one action cache. No product feature changes, and `tddy-build` (the product's own build engine,
[tddy-build.md](tddy-build.md)) is unrelated.

## What a developer gets

- `./release` builds the shipped binaries with Bazel and leaves them in `target/release` under their Cargo names,
  on a host with neither nix nor bun. So do the `Rust build` jobs of CI and the fixtures of the web test shards.
  `bazel/binaries.tsv` is the one list of which target builds which binary.
- `./test` and `./verify` run Rust tests with Bazel, taking cargo's arguments (`-p`, `--test`, `--lib`, a test
  name, what follows `--`), on a host with neither nix nor cargo; the output is in `.verify-result.txt` and a name
  that matches no test fails. A `--test` naming a file Bazel does not run says why, and how to run it. `./web-dev`, `./desktop-dev`, `./run-index-daemon`, `./claude-sandbox` and `./snapshot-mode build-local`
  build the binaries they start with Bazel
  ([guide § Tests and launchers](../../dev/guides/bazel.md#tests-and-launchers)).
- `scripts/bazel-acceptance.sh --all` builds every crate on Bazel and runs its tests, outside nix,
  and exits 0 only when all pass.
- The Bazel check builds and tests every target, in shards, names each failing Rust test on its job,
  and also builds the libraries and binaries with `-c opt`, the configuration master ships, so that code which breaks
  only in a release build fails it. Its sum is the required check `Rust tests` and its lint the required
  `Rust lint`; it runs on every pull request and on `master`
  ([ci.md § Bazel check](../../dev/guides/ci.md#bazel-check)).
- A crate on Bazel builds as a library (and its binaries), with its in-crate tests and each
  `tests/*.rs` file as test targets — the same tests the workspace declares, unchanged.
- A test that reads the workspace as cargo sees it (an architecture test over sibling crates' manifests and
  sources, `cargo metadata` over every member) runs too: every crate declares a `<name>-cargo-files` target,
  and `//:workspace-cargo-files` gathers them all with the root manifest and lock.
- A test that spawns a child process runs too, inside Bazel's sandbox.
- A new worktree starts warm: the toolchain and crate downloads and the compiled actions of every
  other worktree are reused (shared caches under `~/.cache`, the action cache capped at 10 GB).
- One switch decides which git a build or test runs: `TDDY_GIT_BIN`, unset meaning `git` on `PATH`; a bad value is an
  error, never a fall back.
- Every test runs against `tddy-git-stub`, our own git CLI over a real `.git` layout, in cargo and in Bazel; no test
  depends on the host's git outside the fixed 7-test `REAL_GIT_INTEROP_TESTS` set in dedicated `real_git_interop.rs`
  files (real SSH/askpass/pack wire interop). The stub covers local repositories and worktrees, remotes, diffs, patches,
  ignore rules, history queries and merges (`merge`, `merge-tree`, `rebase`, `stash`), writes git's binary v2 index and
  `packed-refs`, honours `GIT_CONFIG_COUNT` env entries, and refuses everything else loudly (exit 2, naming the
  command). The transitional `host_git_until` marker is deleted: a strict guard fails any test or production source that
  spawns git directly or reaches for the host's git outside `tddy-git-exec`, `tddy-git-stub`, and those 7 interop tests.
- Tests whose code spawns `cargo` or `rustfmt` by name (`tddy-code-restructuring`'s unit tests including
  `runner::tidy` and its non-`rust-analyzer` integration suites, and `tddy-index-daemon`'s plan-apply suites) receive
  the Bazel Rust toolchain's own binaries on `PATH` through `test_toolchain = True`, and `tddy-git-clone`'s
  `clone_helper` suite runs its binary against `tddy-git-stub` through `test_bins`.
- The restructure engine's live suites (58 `tests/*.rs` of `tddy-code-restructuring`) run against a real rust-analyzer
  that Bazel pins by SHA-256 from the same Rust release as its compiler (`test_rust_analyzer = True`), with that
  release's `rust-src` and the crates the standard library depends on. No host needs a rust-analyzer installed, and the
  suites need no network. Each suite reserves CPU and memory, so Bazel does not start more language servers than the
  machine holds.
- The LiveKit SDK builds too: `tddy-livekit` and `tddy-livekit-testkit` link a prebuilt libwebrtc that Bazel pins by SHA-256
  for the four host platforms (a Bun test fails when the pin drifts from `Cargo.lock`), so no build downloads it behind
  Bazel's back. On Linux, `bazel_cc_hermetic` delivers Clang + Debian Bullseye sysroots (`linux-x86_64` Chromium Clang 24,
  `linux-aarch64` LLVM 21.1.8) with `common:linux --repo_env=BAZEL_DO_NOT_DETECT_CPP_TOOLCHAIN=1`, and
  `//bazel:linux_sysroot` + `//bazel:libclang` deliver `libpipewire-0.3` (`0.3.65`), `libspa-0.2`, `libxcb`, `libX11`,
  `libglib-2.0`, `libEGL`, `libgbm`, `libwayland-*`, `libfontconfig`, and `libclang1-11` — plus bundled `freetype-sys`
  and `libz-sys` — so no host `clang-21`, PipeWire/SPA/GLib/FreeType/Fontconfig dev packages, or `pkg-config` are
  required on Linux under Bazel (macOS stays on Xcode/CLT).
- The four LiveKit client CLIs (`tddy-remote-git-repo-cli`, `tddy-session-sync-cli`, `tddy-tools-cli`, `tddy-coder-cli`) build and
  test too. A test that starts binaries of several packages (or a target not named like its binary) is handed one staged
  directory of `<name>` symlinks as `TDDY_WORKSPACE_BIN_DIR`, which re-enables `tddy-integration-tests`' ACP test with
  `tddy-coder` and `tddy-acp-stub` side by side.
- The screen-sharing and remote-display bridge crates build and test on Bazel too: `tddy-screenshare` (split with its
  `//packages/tddy-screenshare/api` interface), `tddy-rdp`, `tddy-vnc`, `tddy-ios-emulator` (each library depending only
  on `//packages/tddy-screenshare/api`, with its thin binary in a `packages/<crate>/whole/` wiring part keeping binary
  names `tddy-rdp`, `tddy-vnc`, `tddy-ios-emulator`), and `tddy-livekit-screen-capture` (whose Linux `xcap`/PipeWire/SPA
  dependencies are delivered hermetically by `//bazel:linux_sysroot` and `//bazel:libclang`).
- `tddy-session-lifecycle` (51 workspace dependencies) builds and tests on Bazel, with its `tddy-tools`/`tddy-coder`
  wiring tests in a `packages/tddy-session-lifecycle/whole/tools-cli-tests` part.
- A test that needs something Bazel cannot deliver carries a capability: `host-tools` (the host's `tmux`, OpenSSH,
  `rg`), `host-root` (real root-owned ancestors), `cgroups` (a delegated cgroup v2 subtree and unprivileged user
  namespaces), `seatbelt` (macOS), `qemu` (on Linux the QEMU of `//bazel:qemu`, which Bazel builds; on macOS the
  host's `qemu-img`, with `xorriso` and ssh from the host), or `livekit` (a LiveKit server in Docker, which `scripts/bazel-livekit.sh`
  starts or reuses and stops — the 37 suites that join one, against a single shared server).
  `scripts/bazel-acceptance.sh --capabilities <tag,…>` runs the named
  sets after the hermetic tests, and fails before Bazel starts when a tool one needs is missing; a set not named
  is built and not run. A test of a named set that skips itself (`SKIP: <why>`), or a target of one that leaves no
  log, fails the run, which names it. The `Rust tests` check names `host-tools`, `host-root`, `cgroups` and `qemu`.
- The end-to-end suites build and test on Bazel too: all 24 of `tddy-e2e`'s (the PTY, gRPC and stdio workflows against
  staged `tddy-coder` and `tddy-demo` binaries, and the script contracts against the repository's root scripts and
  templates), and `tddy-livekit-compat-tests`' library and `livekit_test_placement` guard. Its 25 LiveKit-server
  suites are `livekit` targets.
- `tddy-daemon-rpc` (the daemon's RPC-family handlers, 39 workspace dependencies) builds and tests on Bazel: its library
  and unit target, 138 of its 144 integration suites hermetically, its two `:api` contracts (`//packages/tddy-daemon-rpc/api`,
  `//packages/tddy-session-tool-client/api`) and a `packages/tddy-daemon-rpc/whole/wiring-tests` part holding the two
  suites that drive `tddy-session-tool-client`'s implementation. Three suites that run the host's OpenSSH tools or
  ripgrep are `host-tools` tests; its three macOS Seatbelt suites are `seatbelt` tests.
- `tddy-telegram-control` (the daemon's Telegram control plane, 12 workspace dependencies) builds and tests on Bazel:
  its library, unit target and all 26 integration suites hermetically, with no host tool and no exclusion, plus two
  `:api` contracts (`//packages/tddy-telegram/api`, `//packages/tddy-telegram-control/api`) holding only pure traits,
  value types and constants.
- `tddy-daemon` (the multi-user daemon's composition root: 45 workspace dependencies) builds and tests on Bazel:
  its library, `bin-tddy-daemon`, unit target and 41 integration suites hermetically, with no host tool. Its seven
  LiveKit-server suites are `livekit` targets.
- `tddy-desktop` (Tauri Desktop, `packages/tddy-desktop/src-tauri`) builds and tests on Bazel on macOS and Linux, in dev
  mode: its library, binary, unit target and four integration suites. It is the last workspace crate to get a
  `BUILD.bazel`, so every Rust crate is on Bazel. On Linux it builds against a sysroot of its own, pinned Ubuntu 22.04
  packages with WebKitGTK 4.1, so building and testing it need no GTK or WebKit package on the host. The production
  binary and `scripts/bundle-desktop.sh`'s wrapping of it are on Bazel and bun too.
- No `bazel-*` symlinks appear in the checkout.

## What stays out

Tests needing external binaries, containers — a LiveKit server excepted: the 37 suites that join one are
`livekit` targets (`#bazel-only-rust` 13/16) —, Linux-sandbox-incompatible
facilities, or a nix shell — each recorded, one cause per file, in `docs/dev/todo/`. A test left out of a
crate that is otherwise on Bazel gets its own `2026-12-22-bazel-tests-<crate>.md`.

A fixture owned by a web package is not a reason to stay out: the package exports the file from a file-only
`BUILD.bazel`, and Bazel still builds none of the JavaScript. A change to such a file, deleting or renaming it
included, selects the Rust tests that read it: in the Bazel selection, and in the pull request's CI mode, which never
calls it web-only ([ci.md](../../dev/guides/ci.md#rust-inputs-inside-web-packages)).

Git worktree tests run hermetically against the stub git. Each builds its repository in a temporary directory of its
own, so two runs of one test can be alive at once.

## Acceptance criteria

- Every `bazel/acceptance/<node>.txt` list passes with `scripts/bazel-acceptance.sh` on a host with
  no nix on `PATH`.
- Every test left out of Bazel is named, with its reason, in a `docs/dev/todo/` file. (Today no
  `excluded` line exists in any acceptance list.)
- The required lint and the Rust test jobs build with Bazel alone.
- `scripts/bazel-lint.sh` runs clippy with every warning denied, and rustfmt, over every Rust target and format-checks
  every test, example and build script root; it fails when any of its known violations is accepted, or when this host can
  build none of the targets asked for
  ([bazel.md § Lint](../../dev/guides/bazel.md#lint)).

Technical reference: [docs/dev/guides/bazel.md](../../dev/guides/bazel.md).
