# Initial Discovery: Bazel for the Rust Crates, Streak 3 — n5 `session-lifecycle`

**Changeset**: [2026-12-23-bazel-rust-3-session-lifecycle.md](./2026-12-23-bazel-rust-3-session-lifecycle.md)
**Date**: 2026-12-23
**Passes**: 2

## Combined Conclusions

Node `n5` (`session-lifecycle`, `#bazel-rust-3 5/10`) moves `tddy-session-lifecycle` onto Bazel.

Move `tddy-session-lifecycle` (51 workspace deps, 143 integration tests + unit tests) onto Bazel with its full `dev_deps` and `test_bins`, and re-enable the already-on-Bazel tests waiting on it in `tddy-tool-engine` (`tool_engine_acceptance.rs`) and `tddy-worktree-service` (`branch_owner_unit.rs`, `remote_git_relay_acceptance.rs`).

- **Code issues (Step 2b):** `packages/tddy-session-lifecycle/docs/code-issues/` has 3 unclaimed code-shape findings (`complexity-daemon-rpc-handler-handle-rpc.md`, `oversized-file-svc-session-lifecycle-ports.md`, `oversized-file-test-util.md`) — unrelated to adding Bazel files.
- **Planner host note:** Planning ran on `mantas-udoo-ros` (Ubuntu 24.04 x86_64, 13G free on `/dev/sdb4`, no non-nix `bazel`/`clang`/GTK/pipewire). Per operator decision (2026-12-23), Pass 2 verifies `excluded` TODO links and any Cargo/Bun tests locally while leaving `bazel` execution to the macOS `/green` host.

## Exploration 1: Whole-work Bazel streak 3 inventory, native SDK build scripts, and Step 2b scan — 2026-12-23

**Agent**: parent Read / Python / git / gh inspection
**Scope**: All 20 `_OFF_BAZEL` crates, `MODULE.bazel`, `BUILD.bazel`, `bazel/*.bzl`, `scripts/bazel-acceptance.sh`, `.github/actions/webrtc-prebuilt/action.yml`, `scripts/webrtc-prebuilt.test.ts`, `.cargo/config.toml`, `flake.nix`, `webrtc-sys 0.3.55/build.rs`, `webrtc-sys-build 0.3.21/src/lib.rs`, `tauri-build 2.7.4/src/{lib,acl}.rs`, `tauri 2.12.5/{Cargo.toml,build.rs}`, `tauri-codegen 2.7.4/src/context.rs`, `docs/dev/todo/`, `packages/*/docs/code-issues/`, and open PRs.

### Sequence

1. Checked `df -h .`, `git status -sb`, `git log --oneline -15`, `gh auth status`, `gh extension list`.
2. Read `AGENTS.md`, `pr-stack/SKILL.md`, `tdd/SKILL.md`, `deferred-work/SKILL.md`, `deferred-work/references/planning-cross-check.md`, `migration-to-bazel/SKILL.md`, `behaviour-modifiers/SKILL.md`, `.agents/commands/plan-streak.md`, `planning-phase.md`, `initial-discovery.md`, `.cursor/rules/changeset-doc.mdc`, `fluent-tests` guides.
3. Read `docs/dev/todo/2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-tauri-desktop.md`, `2026-12-22-bazel-rust-3-native-sdks.md`, `2026-11-28-bazel9-feasibility.md`, `docs/dev/guides/bazel.md`, `docs/ft/build/bazel.md`, `MODULE.bazel`, `BUILD.bazel`, `.bazelrc`, `bazel/{BUILD.bazel,rust.bzl,cmake.bzl,protoc.bzl}`, `scripts/bazel-acceptance.sh`.
4. Read `.github/actions/webrtc-prebuilt/action.yml`, `scripts/webrtc-prebuilt.test.ts`, `.cargo/config.toml`, `flake.nix`, `Cargo.toml`.
5. Queried `gh pr list --state open`, `gh pr view 1317`, `gh pr view 1316`, `gh api repos/livekit/rust-sdks/releases/tags/webrtc-a545de4`, and `git show origin/feature/bazel-rust-2/restructuring-tests:...` for exact `#bazel-rust-2` PRD/changeset conventions.
6. Read `webrtc-sys-0.3.55/build.rs`, `webrtc-sys-build-0.3.21/src/lib.rs`, `tauri-build-2.7.4/src/{lib,acl}.rs`, `tauri-2.12.5/{Cargo.toml,build.rs}`, `tauri-codegen-2.7.4/src/context.rs`.
7. Ran Python scans over all 20 `_OFF_BAZEL` crates (`Cargo.toml`, `Cargo.lock`, `src/**/*.rs`, `tests/*.rs`, `tests/*/**/*.rs`, `docs/code-issues/`) and all 10 `docs/dev/todo/2026-12-22-bazel-tests-*.md` files referencing any of the 20 crates.
8. Read `packages/tddy-livekit/{Cargo.toml,build.rs,tests/{fs_port,room_roster_deadline,signal_tls}.rs}`, `packages/tddy-livekit-testkit/{Cargo.toml,src/livekit_testkit.rs,tests/{unique_room,livekit_tests_use_unique_rooms,livekit_testkit_integration}.rs}`, `packages/tddy-livekit-compat-tests/{Cargo.toml,src/lib.rs,tests/livekit_test_placement.rs}`, `packages/tddy-desktop/src-tauri/{Cargo.toml,build.rs,tauri.conf.json,src/{lib,main,config_source}.rs,tests/{quit_flow_terminations,native_notifications_acceptance,native_notifications_unit}.rs}`, `packages/tddy-daemon-extensions/tests/livekit_is_a_satellite.rs`, `packages/tddy-e2e/Cargo.toml`, `packages/tddy-session-lifecycle/Cargo.toml`, `packages/tddy-daemon-rpc/Cargo.toml`, `packages/tddy-telegram-control/Cargo.toml`, `packages/tddy-daemon/Cargo.toml`, `packages/tddy-livekit-screen-capture/Cargo.toml`.

### Grep / glob

| Tool | Pattern / glob | Path scope | Notable hits |
|---|---|---|---|
| `git grep` | `LK_CUSTOM_WEBRTC\|webrtc-sys\|libwebrtc` | repo (excl. `Cargo.lock`) | `.github/actions/webrtc-prebuilt/action.yml`, `scripts/webrtc-prebuilt.test.ts`, `.cargo/config.toml`, `docs/dev/guides/{bazel,ci,tech-stack}.md` |
| Python TOML scan | `packages/<off>/Cargo.toml` | 20 `_OFF_BAZEL` crates + 116 `_ON_BAZEL` crates | Exact workspace dependency graph, feature activations (`tddy-e2e` `livekit` unified via `tddy-livekit-compat-tests`), 6 already-on-Bazel crates dev-depending on off-Bazel crates |
| Python code scan | `tddy_livekit_testkit\|CARGO_BIN_EXE_\|workspace_bin\|CARGO_MANIFEST_DIR\|Command::new\|seatbelt\|temp_dir\(\)\.join\|fs_port` | `packages/<off>/{src,tests}/**/*.rs` | 36 Docker/LiveKit-container tests, 0 real off-Bazel dev-dep imports in `src/`, 6 `tddy-session-lifecycle` test support modules invoking `tddy-tools` |
| Python Step 2b scan | `Claimed by:\|Restructure:` | `packages/<off>/docs/code-issues/*.md` | 29 files in 6 crates, **0 claimed**, 14 crates unanalyzed |
| Python TODO scan | crate names + `bazel` | `docs/dev/todo/*.md` | 3 cause TODOs (`bazel-livekit-webrtc`, `bazel-tauri-desktop`, `bazel-rust-3-native-sdks`), 10 per-crate test TODOs referencing our 20 crates |

### Inspected files

#### `~/.cargo/registry/src/.../webrtc-sys-0.3.55/build.rs` & `webrtc-sys-build-0.3.21/src/lib.rs`

**Why**: Verify exact `LK_CUSTOM_WEBRTC` consumption, linker outputs, and macOS vs Linux build-script host requirements.
**Excerpt**:

```rust
// webrtc-sys-build-0.3.21/src/lib.rs
pub const WEBRTC_TAG: &str = "webrtc-a545de4";
pub fn webrtc_dir() -> path::PathBuf {
    if let Some(path) = custom_dir() { return path; } // reads LK_CUSTOM_WEBRTC
    prebuilt_dir()
}
// webrtc-sys-0.3.55/build.rs
println!("cargo:rustc-link-search=native={}", webrtc_lib.to_str().unwrap());
println!("cargo:rustc-link-lib=static=webrtc");
// macOS: xcrun --sdk macosx --show-sdk-path, cc --print-search-dirs, -ObjC, 16 frameworks
// Linux: configure_hermetic_libcxx -> requires clang++ >= 21 (rejects GCC), DEP_CXXBRIDGE1_HEADER/src/cxx.cc, pkg-config glib-2.0/gobject-2.0/gio-2.0
```

#### `~/.cargo/registry/src/.../tauri-build-2.7.4/src/{lib,acl}.rs` & `tauri-codegen-2.7.4/src/context.rs`

**Why**: Verify exact Bazel compatibility hazards of `tauri_build::try_build` and `tauri::generate_context!()`.
**Excerpt**:

```rust
// tauri-build-2.7.4/src/lib.rs:259, 732
fn target_dir_from_out_dir(out_dir: &Path) -> Option<&Path> {
  out_dir.ancestors().find(|path| path.file_name() == Some(OsStr::new("build"))).and_then(|b| b.parent())
}
// tauri-build-2.7.4/src/acl.rs:256
let autogenerated_path = Path::new("./permissions/autogenerated");
// tauri-codegen-2.7.4/src/context.rs:178
} else if dev && config.build.dev_url.is_some() {
  let assets = EmbeddedAssets::default(); // frontendDist NOT required in dev mode
```

#### `packages/tddy-livekit/build.rs` & `.cargo/config.toml`

**Why**: Confirm macOS `-ObjC` link flag requirement.
**Excerpt**:

```rust
// packages/tddy-livekit/build.rs
if target_os == "macos" || target_os == "ios" {
    println!("cargo:rustc-link-arg=-ObjC");
}
// .cargo/config.toml
[target.aarch64-apple-darwin]
rustflags = ["-C", "link-arg=-ObjC"]
```

### Findings

All 20 remaining `_OFF_BAZEL` crates form one connected dependency component rooted at `tddy-livekit` (+ `tddy-livekit-testkit`), decomposing cleanly into 10 independently reviewable, independently mergeable PRs across 6 green waves in a single linear `gh stack` (`stack libwebrtc-livekit`, slug `#bazel-rust-3`). Zero code-issues are claimed by in-flight PRs. External `MODULE.bazel` additions (`http_archive` for `webrtc-a545de4`, plus `platforms` / `rules_cc` `bazel_dep`s if needed), platform scope (macOS vs Linux system libs), Docker container test policy, Tauri Desktop scope, multi-package `test_bins`, and Pass 2 red verification on this Linux planning host are ready for operator confirmation before drafting Pass 1 node PRDs/changesets.

## Exploration 2: Per-node crate targets, workspace deps, features, and test screen (`n5` `session-lifecycle`) — 2026-12-23

**Agent**: parent Python TOML & Rust test scanner (`scratch/bazel_rust_3_inventory.json`)
**Scope**: `tddy-session-lifecycle` and already-on-Bazel crates unblocked by this node

### Sequence

1. Parsed `Cargo.toml` for `tddy-session-lifecycle` and all 136 workspace members to extract exact workspace `deps`, `dev_deps`, target-conditional deps, `bins`, `build.rs`, and workspace-unified features.
2. Scanned every `src/**/*.rs`, `tests/*.rs`, and `tests/*/**/*.rs` file in this node's crates for Docker/LiveKit container calls, nested seatbelt, host tools (`tmux`, `sshd`, `ssh-keygen`, `ssh-agent`, `rg`, `qemu`, `xcrun`), `CARGO_BIN_EXE_*` / `workspace_bin`, `CARGO_MANIFEST_DIR`, `include_str!`, `temp_dir().join`, and `fs_port` guards.
3. Read existing `BUILD.bazel` and `docs/dev/todo/2026-12-22-bazel-tests-*.md` for every already-on-Bazel crate unblocked by this node.

### Target inventory

| Crate | Path | `lib` | `bins` | `build.rs` | Features | WS deps | WS dev-deps | Integration tests |
|---|---|---|---|---|---|---:|---:|---|
| `tddy-session-lifecycle` | `packages/tddy-session-lifecycle` | `True` | `{}` | `False` | `[]` | 51 | 15 | 130 incl / 13 excl |

### Inspected manifests & dependency details

#### `tddy-session-lifecycle` (`packages/tddy-session-lifecycle/Cargo.toml`)

- **Workspace `deps` (51):** `//packages/tddy-accounts`, `//packages/tddy-actions`, `//packages/tddy-agent-launch`, `//packages/tddy-automations`, `//packages/tddy-cli-sessions`, `//packages/tddy-coder`, `//packages/tddy-coding-agent-specs`, `//packages/tddy-coding-subagent`, `//packages/tddy-connectrpc`, `//packages/tddy-core`, `//packages/tddy-credentials`, `//packages/tddy-daemon-auth`, `//packages/tddy-daemon-extensions`, `//packages/tddy-daemon-kernel`, `//packages/tddy-daemon-sandbox`, `//packages/tddy-demo-vm-service`, `//packages/tddy-discovery`, `//packages/tddy-fs`, `//packages/tddy-git-exec`, `//packages/tddy-github`, `//packages/tddy-github-inbox`, `//packages/tddy-host-service`, `//packages/tddy-metrics`, `//packages/tddy-metrics-store`, `//packages/tddy-model-registry`, `//packages/tddy-process-capture`, `//packages/tddy-projects`, `//packages/tddy-remote-shell`, `//packages/tddy-rpc`, `//packages/tddy-sandbox`, `//packages/tddy-sandbox-runner`, `//packages/tddy-semantic-index`, `//packages/tddy-service`, `//packages/tddy-session-activity`, `//packages/tddy-session-agents`, `//packages/tddy-session-files`, `//packages/tddy-session-split`, `//packages/tddy-session-sync`, `//packages/tddy-spawn`, `//packages/tddy-ssh-key`, `//packages/tddy-stdio`, `//packages/tddy-subagent-worktree`, `//packages/tddy-supervisor`, `//packages/tddy-task`, `//packages/tddy-terminal-rpc`, `//packages/tddy-test-hosts`, `//packages/tddy-tool-engine`, `//packages/tddy-work-queue`, `//packages/tddy-workflow`, `//packages/tddy-workflow-recipes`, `//packages/tddy-worktree-service`
- **Workspace `dev_deps` (15):** `//packages/tddy-changeset`, `//packages/tddy-daemon-livekit`, `//packages/tddy-fs`, `//packages/tddy-github`, `//packages/tddy-host-roster`, `//packages/tddy-livekit`, `//packages/tddy-livekit-testkit`, `//packages/tddy-remote-shell`, `//packages/tddy-sandbox-cgroups` (`cfg(target_os = "linux")`), `//packages/tddy-sandbox-fixtures`, `//packages/tddy-session-tool-client`, `//packages/tddy-supervisor`, `//packages/tddy-testing-commons`, `//packages/tddy-usage`, `//packages/tddy-workspace-bins`
- **Cargo-resolved features:** `[]`
- **Initially screened exclusions:** `claude_cli_tmux_session_acceptance.rs` (uses-tmux-support), `close_session.rs` (uses-tmux-support), `delete_session.rs` (uses-tmux-support), `primary_checkout_claim_acceptance.rs` (uses-tmux-support), `resume_tab_roster_acceptance.rs` (uses-tmux-support), `sandbox_behavior_acceptance.rs` (nested-seatbelt-or-sandbox), `sandboxed_session_lifecycle_acceptance.rs` (nested-seatbelt-or-sandbox), `session_room_acceptance.rs` (docker-livekit-container), `session_sync_livekit_acceptance.rs` (docker-livekit-container), `shutdown_terminations.rs` (uses-tmux-support), `target_agent_tab_acceptance.rs` (uses-tmux-support), `target_git_key_session_acceptance.rs` (host-tool:ssh-keygen), `target_shell_tab_acceptance.rs` (uses-tmux-support)


### Findings

All workspace dependencies of `n5` are either already on `master` or delivered by this node's ancestors in `stack libwebrtc-livekit`. No claimed code issues block this node.
