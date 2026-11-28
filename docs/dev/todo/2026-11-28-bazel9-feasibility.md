# Bazel 9 feasibility study (analysis only)

**Date:** 2026-11-28 · **Branch:** `investigate/bazel9-feasibility` · **Scope:** nothing migrated, no dependencies added.
**Recommendation in one line:** stay on cargo and improve caching (option d). In parallel, a **time-boxed 3-crate rules_rust PoC** is worth doing to measure what Bazel would actually buy. A full migration is not justified today.

## Versions checked (web, 2026-11-28)
- **Bazel 9.0 LTS** (Jan 2026): WORKSPACE code is gone, so bzlmod is the only way to declare external deps. The rules that used to be built in now ship as separate modules. 9.1.x docs exist. [blog](https://blog.bazel.build/2026/01/20/bazel-9.html), [migration](https://bazel.build/external/migration)
- **rules_rust 0.73.0 / 0.74.0** on the BCR; `rules_rust_prost` 0.70.0. `rules_rs` (0.0.x) is a newer alternative. [0.74.0](https://registry.bazel.build/modules/rules_rust/0.74.0), [rules_rust_prost](https://registry-preview.bazel.build/modules/rules_rust_prost), [releases](https://github.com/bazelbuild/rules_rust/releases)
- **aspect_rules_js 3.x** reads only `pnpm-lock.yaml`. I found **no support for `bun.lock`**. [pnpm and rules_js](https://aspect.build/docs/bazel/javascript/pnpm_rules_js), [bun.lock](https://bun.com/docs/pm/lockfile)

## 1. Inventory (measured in this worktree)
| Item | Count / evidence |
|---|---|
| Workspace crates | **129** `Cargo.toml` under `packages/` (143 package dirs incl. JS); 3,900 tracked `.rs` |
| Cargo.lock packages | **1,500** |
| Real build scripts | **9**: `packages/{tddy-index-daemon,tddy-build,tddy-service,tddy-rpc,tddy-supervisor,tddy-terminal-rpc,tddy-workflow-recipes,tddy-livekit,tddy-desktop/src-tauri}/build.rs`. The other 3 files named `build.rs` are modules, not scripts |
| — prost/tonic codegen into OUT_DIR | 6 scripts (index-daemon, build, service, rpc, supervisor, terminal-rpc). `tddy-service/build.rs:29-33` compiles 3 descriptor batches plus a tonic adapter, and `:37-39` *patches* prost output when it omits `ExecToolServiceTonicAdapter`. `tddy-terminal-rpc/build.rs:30-43` writes several OUT_DIR subdirs |
| — writes into the source tree | `tddy-workflow-recipes/build.rs:1-16` reads `CARGO_MANIFEST_DIR`, validates `generated/`, and writes `schema-manifest.json` + `generated/*.rs` **next to the sources**. A Bazel sandbox forbids this |
| — link flags | `tddy-livekit/build.rs:9` sets `rustc-link-arg=-ObjC` on macOS |
| — Tauri | `tddy-desktop/src-tauri/build.rs:8` runs `tauri_build` (ACL manifest, embedded config, embeds the web bundle) |
| Workspace proc-macros | **0** (only `proc-macro2` as a library). Third-party proc-macros (serde, tokio, sqlx-macros, async-trait…) come in through crate_universe |
| sys / native crates in lock | ~70, incl. `webrtc-sys` + `webrtc-sys-build` (**downloads prebuilt libwebrtc**), `aws-lc-sys` (cmake+bindgen), `ring`, `openssl-sys`, `libsqlite3-sys`, `zstd-sys`, `libz-sys`, the GTK/webkit2gtk/soup3 stack (Tauri on Linux), `pipewire-sys`/`libspa-sys`/`wayland-sys`/`gbm-sys`/`drm-sys` (screen capture, pkg-config via `flake.nix:64`), `cryptoki-sys`, `libdbus-sys`, `mac-notification-sys` |
| sqlx compile-time macros | 0 files use `query!`, so no `DATABASE_URL`/offline data is needed |
| Checked-in generated code | **44** `packages/tddy-client-web/src/gen/*_pb.ts`; `tddy-workflow-recipes/generated/` + `schema-manifest.json` (committed by policy) |
| `.proto` files | 67 |
| Tests using `CARGO_BIN_EXE_*` | **106 files**: tddy-tools 47, fake_lsp 43, tddy-sandbox-runner 13, tddy-index-daemon 9, tddy-coder 8, … |
| Files referencing `target/(debug\|release)` / `CARGO_TARGET_DIR` | **96** (sibling-binary resolution, e.g. the daemon finds `tddy-sandbox-runner` next to its own exe) |
| Files using `CARGO_MANIFEST_DIR` | **245** (fixtures, goldens) |
| Tests naming the stub/runner binaries | 69 test files mention `tddy-acp-stub`/`tddy-sandbox-runner` |
| `target_os = "macos"` cfg | **67** files |
| JS | Bun workspace with 20 `package.json` (`package.json:3`); `bun.lock` 1,982 lines; Vite, Storybook, Cypress (207 e2e specs) |
| CI | `.github/workflows/ci.yml` (922 lines): rust-cache per shard (`:155-214`), nextest archive for e2e shards (`:167-200`), package-window sharding (`:205-211`); plus web, storybook, vm-tests workflows |

## 2. Rust on Bazel 9
**What would work:** `crate_universe` `crate.from_cargo(cargo_lockfile=Cargo.lock, manifests=[…129…])` on bzlmod generates repos for the 1,500 crates. Build scripts are supported through `cargo_build_script`, and most crates.io `-sys` crates build with the default annotations. `rust_test`, `rust_clippy_aspect`, `rustfmt_aspect` and `gen_rust_project` (rust-analyzer `rust-project.json`) are all available.

**What would need manual work:**
- **129 BUILD files.** You either keep them in sync with Cargo.toml by hand or use `crates_vendor`/gazelle_rust. That is a second source of truth unless Cargo.toml stays canonical.
- **Hand-written annotations** for `webrtc-sys` (network download in its build script; it needs `build_script_env`, or an `http_archive` holding the prebuilt libwebrtc and a link override), `aws-lc-sys` (cmake/clang toolchain), the GTK/webkit/pipewire stack (system libs through pkg-config; Linux-only `select()`), and `openssl-sys`.
- **The 6 codegen scripts.** These either run as `cargo_build_script` with `protoc` from the toolchain, or are rewritten as `rust_prost_library`. The output-patching hack in `tddy-service/build.rs:37` and the multi-dir layouts of terminal-rpc do not map cleanly onto `rust_prost_library` and need a custom rule or a kept build script.
- **`tddy-workflow-recipes/build.rs`** writes into its own source tree. This has to be rewritten into a genrule plus a checked-in golden test.
- **106 `CARGO_BIN_EXE_*` tests**: each needs `data = [":tddy-tools"]` plus `env`, and the paths change to runfiles. **96 `target/` path users** (sibling-binary lookup at runtime) break, because runfiles do not put binaries side by side. This is the **largest code change** and touches production resolution code, not only tests.
- **245 `CARGO_MANIFEST_DIR` users.** rules_rust sets the variable, but fixtures must be declared as `data` or tests fail in the sandbox.
- **macOS cfg** (67 files): these work through `select(@platforms//os:macos)`, but crate_universe must be told every target triple (`supported_platform_triples`: aarch64-apple-darwin, x86_64/aarch64-linux). Cross-compiling to arm64 Linux from macOS also needs a sysroot for the sys crates, which is a hard problem with GTK/webkit.
- **Proc-macros:** none in the workspace, so this is low risk.

**rust-analyzer:** `gen_rust_project` works, but every BUILD change means regenerating it, and the project's restructure engine (`tddy-index-daemon`, `tddy-tools restructure`) drives rust-analyzer **with a Cargo workspace**. It would need a rust-project.json mode. This is a real blocker for the house tooling.

**Cache benefit on weak hosts:** Bazel caches per action, and with a remote cache a dev machine downloads finished rlibs instead of compiling them. This is the main win. sccache with a shared backend gets most of the same benefit for rustc invocations (it cannot cache build scripts' native builds or links as well). Bazel compiles every crate non-incrementally, so edit-compile loops on one crate are often **slower** than cargo's incremental mode.

## 3. JS/TS
rules_js needs `pnpm-lock.yaml`. Bun is not supported, and the memory note says the project has **no public npm registry** (a local mirror is used). Moving JS to Bazel means maintaining a pnpm lockfile beside bun.lock or switching package managers, and wrapping Vite/Storybook/Cypress (Cypress needs a non-sandboxed Electron, per the existing Cypress sandbox note). **Recommendation: keep Bun outside Bazel in every option.** At most, expose `dist/` as a filegroup input to Tauri.

## 4. Nix, Tauri, protobuf, scripts
- **Nix:** you either keep using the dev shell as the host toolchain (non-hermetic, so the cache key is weak unless toolchains are pinned) or adopt `rules_nixpkgs` (which works on bzlmod but adds complexity, and macOS support is thinner). With hermetic rules_rust toolchains, rustc 1.94.1 from Nix and from Bazel would be two toolchains, and the clippy-version trap would come back.
- **Tauri:** `tauri build` drives cargo itself (bundling, codesign, `.app`). There is no maintained Bazel rule, so it would stay a script that calls cargo, or a large custom rule.
- **protobuf:** Bazel 9 has upstream prebuilt protoc ([note](https://hashnode.com/posts/bazel-9-protobuf/696a40b76e1043fe1a310eec)), and `rules_rust_prost` covers the simple cases. TS `_pb.ts` generation could move too, but it is checked in today, which is fine.
- **./release / ./install / ./test:** these would become `bazel build //:release` + `bazel run` wrappers. The `./install` sibling-binary layout is unaffected, because install copies files. `./test -p pkg` maps onto `bazel test //packages/pkg/...`, which fits the "scoped gates" policy well, and `bazel test //...` with a cache makes "full" cheap.

## 5. CI
**Wins:** a remote cache would replace the ~N `rust-cache` keys and the nextest-archive plumbing (`ci.yml:155-214`). Affected-target test selection (`bazel test` after `target-determinator`) would replace package-window sharding. With RBE, sharding becomes a `shard_count`.
**Costs:** you need a cache/RBE service (BuildBuddy, EngFlow, or self-hosted bazel-remote), its auth, and a cache-poisoning policy for fork PRs. The VM tests and LiveKit tests (Docker, QEMU, fixed ports) need `tags=["exclusive","no-sandbox","requires-network"]`, so they gain nothing.

## 6. Options
| Option | Effort (1 engineer) | Main risks / blockers |
|---|---|---|
| **(a) Full Bazel** (Rust + JS + Tauri) | 4–6 months | Bun unsupported; Tauri has no rule; runfiles rewrite of 96+106 files; restructure tooling is cargo-bound; two sources of truth for deps |
| **(b) Bazel for Rust only** | 2–3 months + ongoing BUILD upkeep | webrtc/aws-lc/GTK annotations; sibling-binary resolution; rust-analyzer tooling; Tauri still on cargo, so two Rust build systems |
| **(c) Hybrid: Bazel orchestrates cargo** (`genrule`/rules_cargo calling cargo) | 2–4 weeks | Little caching gained, since cargo is one opaque action; not worth it |
| **(d) Stay on cargo + caching** | 1–2 weeks | Smaller ceiling than a Bazel remote cache. Steps: sccache with a shared S3/GHA backend in CI and on dev hosts; `cargo nextest --partition` or the existing windowing; `cargo-hakari` workspace-hack to stop feature-unification rebuilds; a per-worktree `CARGO_TARGET_DIR` with `CARGO_INCREMENTAL=0` in CI |

**Recommended path:** do **(d)** now. Separately, a **2–3 day rules_rust PoC** in a throwaway branch, to put numbers on (b).

### PoC scope
Three crates on Bazel 9.1 + rules_rust 0.74 + crate_universe from the real Cargo.lock:
1. **`tddy-rpc`**: smallest prost build script (`build.rs`, 11 lines), tried both as `cargo_build_script` and as `rust_prost_library`.
2. **A crate pulling serde/tokio/async-trait**, to exercise third-party proc-macros (the workspace has no proc-macro of its own).
3. **`tddy-tools-cli` + one test using `CARGO_BIN_EXE_tddy-tools`**, to prove the runfiles/data wiring.

Stretch goal: `tddy-livekit`, to see what webrtc-sys costs.

### Success criteria
- Builds and tests pass under `bazel test` on macOS arm64 and Linux x86_64, with a hermetic toolchain matching rustc 1.94.1.
- crate_universe repins from Cargo.lock with no hand edits apart from the annotations, and the annotations are listed.
- A clean build with a warm remote cache is **≥3× faster** than cargo with sccache warm on the same host. An incremental edit of one crate is no more than 1.5× slower than cargo.
- `gen_rust_project` gives working rust-analyzer navigation for those crates.
- A written estimate of the per-crate cost of migrating the remaining 126 crates, based on what the PoC actually took.

If the speed criterion fails, close (b) for good.
