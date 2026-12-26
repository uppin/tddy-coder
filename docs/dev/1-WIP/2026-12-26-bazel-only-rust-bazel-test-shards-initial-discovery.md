# Initial discovery: run the Bazel check as shards with per-test counts, and build what master ships on every pull request (#bazel-only-rust 7/16)

## Combined Conclusions

- State A for this node: One 300-minute `Bazel` job; full runs took 62 to 75 minutes on 2026-12-26. Bazel's `test.xml` holds one case per target. The cargo jobs get their counts from nextest's JUnit through `action-junit-report`. The check builds the default configuration only, while master ships `-c opt`: #1323 broke master's release build after every PR check had passed.
- Exploration 1 is the discovery of the whole streak; it covers more than this node.

## Exploration 1: the whole streak (2026-12-26)

### Conclusions

- Base of the streak: master once #1362 and #1363 have merged. Both were OPEN on 2026-12-26.
- Every workspace crate has a `BUILD.bazel` (`_OFF_BAZEL = []`, root `BUILD.bazel:184`). The brief's "some crates are
  not built" is out of date. What Bazel does not declare: `examples/*.rs` (`tddy-livekit` echo_server and echo_terminal,
  `tddy-e2e` rpc_demo, `tddy-discovery` discover). `echo_server` ships in the snapshot tarball and is a web fixture.
- 150 test files are `excluded` (not built by Bazel), beyond the 35 non-hermetic and 12 qemu tests that are built and not run.
  Causes: rust-analyzer (58), LiveKit server, host tmux/ssh/sshd/rg, `CARGO_BIN_EXE_`/supervisor root, host git, web fixtures.
- The ruleset "Require checks" (id 21793758) requires `Rust tests`, `Rust lint`, `Rust build` by name.
  `scripts/snapshot-release.ts` REQUIRED_CHECKS names the same three.
- Cargo in CI: `ci.yml` (lint, build, arm64, 3 unit shards, e2e archive + 6 shards, LiveKit leg, timings, 2 cache feeds,
  2 desktop jobs through `tauri build`), `web.yml` (tddy-coder, echo_server), `vm-tests.yml` (cargo test).
- Cargo in root scripts: release, test, verify, web-dev, desktop-dev, run-index-daemon, vm-tests, run-vm-testkit,
  snapshot-mode build-local. `install` and `publish.sh` only read `target/release`.
- Product code that runs cargo over a checkout: `tddy-code-restructuring` compile gate and tidy, `tddy-code-analysis`
  coverage (`cargo llvm-cov`), rust-analyzer behind `tddy-index-daemon`. `tddy-build-rust` builds USERS' cargo workspaces.
- `--cfg=tddy_bazel_api` gives 27 files a cargo branch and a Bazel branch; the cargo branch is dead once cargo is gone.

- Shape: 16 nodes. 4 to 10 standalone; stacks 1·11·12, 2·13 and 3·14; 15·16 cut from master after 1 to 14 land.
- Of the 150 excluded files: 37 need a host capability (2/16), 58 a rust-analyzer (4/16), 17 neither (5/16), 37 LiveKit (13/16),
  1 a guest (10/16).

### Exploration 1: workflows, scripts, Bazel layer, TODO records (2026-12-26)

Read: `.github/workflows/{ci,web,vm-tests,snapshot}.yml`, `bazel.yml` and `.bazelrc` at #1363's tip, `bazel/rust.bzl`,
`scripts/bazel-acceptance.sh`, `.config/*`, `docs/dev/todo/2026-12-2*-bazel-*.md`, guides bazel.md and ci.md.

### Exploration 2: engines that run cargo over a checkout (read only, 2026-12-26)

CR = packages/tddy-code-restructuring, ID = packages/tddy-index-daemon, CA = packages/tddy-code-analysis. None has Bazel
or rust-project.json support today.

- Compile gate: `run_check` (CR/src/runner/compile_gate.rs:353) is the one choke point: `cargo check --all-targets
  --message-format short|json --color never -p <pkg>…`, cwd = root. Callers: `failing_check` (:301), tidy.rs:125.
  `described_check` (:444) renders the text users see. `owning_packages` (:267) returns package NAMES from the nearest
  `Cargo.toml`; Bazel needs directories.
- Tidy parses cargo's JSON envelope (tidy/diagnostics.rs:51): `compiler-message` + one `compiler-artifact` per unit, which
  gates `#[cfg(test)]` imports; `MachineApplicable` spans relative to root.
- `rustfmt --edition <ed> <file>` (tidy/format.rs:83); edition comes from Cargo.toml.
- rust-analyzer: `server_settings()` (backends/rust.rs:274) sends only `imports.*`; no `linkedProjects`, so it discovers Cargo.
  `LanguageSupport::launch(&self)` takes no root. Shared-registry launches are bare `rust-analyzer` from PATH.
- `spawn_record/redact.rs:13` ALLOW_LIST lacks `bazel` (it redacts, it does not block).
- Gate tests use real cargo and assert literal `cargo check --all-targets …` text.
- Crate moves edit `Cargo.toml` (crate_move/moving.rs:367,400) and never `BUILD.bazel`.
- ID: `is_rust_workspace` (lib.rs:69), `tree_changes.rs:149` (watches `*.rs`, Cargo.toml, Cargo.lock), warm.rs:107,
  `nearest_workspace_root` (packages/tddy-lsp/src/registry.rs:372). `./run-index-daemon`:344 builds with cargo.
- CA: `build_instrumented_tests` (coverage.rs, spawn at :461) is `cargo test --no-run --message-format=json-render-diagnostics`
  with a RUSTC_WRAPPER; the rest works on harness binaries (llvm-profdata, llvm-cov export JSON) and is builder-neutral.
- Clippy gap (#1376): `use tddy_fs_contract::Fs as _;` unused in `tddy-sandbox-cgroups/src/lib.rs`, a file under
  `#![cfg(target_os = "linux")]`. Cargo's lint failed; the Bazel clippy aspect with -Dwarnings was reported as passing.

### Exploration 3: desktop packaging and VM tests (read only at 343a51092, 2026-12-26)

ST = packages/tddy-desktop/src-tauri, VT = packages/tddy-vm-testkit. "[K]" = general knowledge, not checked here.

Desktop
- Tauri picks dev or production by the Cargo feature `custom-protocol`. ST/Cargo.toml:20 has `features = []`, so Bazel's
  build is always dev and embeds no dashboard, `-c opt` included. Production also needs `packages/tddy-web/dist` at compile
  time (outside the package, no BUILD.bazel there) and `debug_assertions` off (ST/src/config_source.rs:61).
- `@crates//:tauri` is one target: turning `custom-protocol` on flips every consumer.
- `tauri build` adds the bundles only (app, dmg, deb, appimage); no externalBin, custom Info.plist, deb depends or signing.
- Consumers: install:374 (`target/release/bundle/macos/Tddy Desktop.app`), :375 (`target/release/tddy-desktop`), :1198 icon;
  ci.yml snapshot-desktop globs `target/release/bundle/{deb,appimage}`; package.json `e2e:build` uses `--features wdio`.
- Pins: scripts/snapshot-desktop.test.ts:91-107, scripts/webrtc-prebuilt.test.ts:60-69, tddy-e2e install_script.rs:761-1041,
  install_contract.rs:120-190, desktop_dev_script.rs, dev_runtime_binaries.rs, ST/tests/build_staging_unit.rs.
- WebKitGTK routes: a newer pinned sysroot (bookworm or trixie) plus pinned .debs, or a source build against Bullseye.
  Moving the whole workspace's sysroot raises the glibc floor from 2.31 to 2.36 [K], above Ubuntu 22.04's 2.35. A second,
  desktop-only sysroot is not named in the todo.

VM
- Host cargo: vm-tests.yml:290, vm-tests:85, run-vm-testkit:96. Guest cargo: VT/src/builder_vm.rs:253 and :264,
  packages/tddy-vm/src/tddy_host.rs:263.
- `from_dist_dir` (VT/src/builder_vm.rs:86-119) requires nix-closure.tar.gz; ci.yml:869-881 fails when ldd shows no
  /nix/store reference, which is what Bazel's binaries give.
- Guest is Debian 12 genericcloud amd64. Pass counts are grepped from `test result: ok. N passed` (6, 1, 1).
- The real-boot tests are `#[ignore]`d, so their hermetic Bazel targets pass having run 0 tests. Nothing passes `--ignored`.
- VT/src/layout.rs:69 reads `env!("CARGO_MANIFEST_DIR")` in the library: under Bazel that is a dead exec-root path.

### Exploration 4: root scripts, their consumers and the tests that pin them (read only at 343a51092, 2026-12-26)

E2E = packages/tddy-e2e. `target/debug` and `target/release` stay as staging directories; consumers keep reading them.

- `./release`:73-86 builds 13 cargo packages; `--desktop` adds the web bundle and `tauri build`. Writes target/release.
- `./test`:26-41 builds git-stub and 11 packages' bins and examples, then `cargo test --no-fail-fast "$@" -- --test-threads=1`;
  writes .verify-result.txt, sources scripts/ssh-exec-test-fixture.sh. `./verify`:12 is acp-stub plus every test.
- `./web-dev`:248-275 (BUILD_TARGETS are cargo package names; runs `${CARGO_TARGET_DIR:-target}/debug/tddy-daemon`);
  `./desktop-dev`:182-212 (siblings, then `tauri dev`, which runs cargo); `./run-index-daemon`:340-344 (and captures the nix
  env so rust-analyzer finds cargo, :376); `./vm-tests`:85; `./run-vm-testkit`:96.
- `./snapshot-mode` build-local:350-356 = `./release` plus the echo_server example; the wrapper refuses `cargo` only, so
  `./dev bazel build` is not refused today; RUST_PATHS (:192) lists no Bazel file.
- `./install`:374-388 and `publish.sh`:58-93 read target/release; `--build` runs `./release`.
- `scripts/dev-runtime-binaries.sh`:22-32 is a package list turned into `-p` args. The shipped set is restated in eight places
  (docs/dev/todo/2026-09-16-the-shipped-binary-set-is-restated-in-eight-places-and-one-is-pinned.md).
- Pins in E2E: src/dev_script_contract.rs:98 (`contains("cargo build")`), dev_livekit_script.rs:631,
  sandbox_runner_shipping_acceptance.rs:49, askpass_helper_shipping.rs:54 and :102, clone_helper_shipping.rs:42.
- Pins in scripts/*.test.ts: master-release-ci, ci-web-only-ci, snapshot-release:182, snapshot-desktop, snapshot-workflow,
  webrtc-prebuilt:62, nextest-serial-groups, nextest-e2e-archive, livekit-ci-server:152, nextest-windowed, ci-e2e-timing,
  snapshot-mode, snapshot-mode.e2e. The last two, snapshot-guidance and ci-web-only-stacked run in no CI job found.
- Binary lookup: TDDY_WORKSPACE_BIN_DIR, then the executable's directory (packages/tddy-workspace-bins/src/lib.rs:38-119);
  examples under `examples/`. `current_exe()` resolves symlinks on Linux, so staged binaries must be copies.
- flake.nix: rustToolchain (:17, stable.latest; Bazel pins 1.94.1), rust-analyzer (:91), cargo-nextest (:94), cargo-tauri (:98).
- Macro facts: no target for `examples/*.rs`; tddy-sandbox-darwin declares no `bins`; the emulator binary is
  `//packages/tddy-ios-emulator/whole`.


## Exploration 2: the release-only break, reproduced (2026-12-26)

#1323 called `check_ops`, a `#[cfg(debug_assertions)]` function, from a `debug_assert!`. The macro compiles its argument in every
build, so the call has no function to find once debug assertions are off. `tools/release-canary` has that shape. Built with Bazel
9.3.3:

| Command | Result |
|---|---|
| `bazel build //tools/release-canary:debug-only-call` | builds |
| `bazel build -c opt //tools/release-canary:debug-only-call` | `error[E0425]: cannot find function `check_ops` in this scope` |

The target is `manual`: `bazel build //...` skips it and `scripts/bazel-affected.ts` leaves it out of every selection.
