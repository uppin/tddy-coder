# Initial discovery — `#bazel-rust 7/11` restructure-git

## Exploration 1 — streak whole-work discovery (copied in full)

**Date:** 2026-12-22 · **Planning worktree:** `plan/bazel-rust` · **Streak slug:** `#bazel-rust`

> Companion of `2026-12-22-bazel-rust-restructure-git.md`. Exploration 1 below is the streak's whole-work discovery, copied in full;
> the node-specific findings follow it.

### Combined conclusions

- **Bazel on this host:** `/usr/local/bin/bazel` is **bazelisk v1.12.0** (5 MB Mach-O arm64; `bazel version`
  prints `Bazelisk version: v1.12.0`). With no `.bazelversion` it fetched Bazel **9.4.0** (released
  2026-12-18). Nothing else to install: a committed `.bazelversion` pins the version bazelisk runs.
  `ibazel` is also installed (brew).
- **Versions chosen (≥ 2 weeks old):** Bazel **9.3.3** (2026-11-19; 9.4.0 is 4 days old, 10.0 is rc),
  rules_rust **0.75.0** (2026-10-26; 0.76.0–0.76.2 are 1–4 days old). Rust toolchain **1.94.1**, the
  version the nix shell's `rust-bin.stable.latest` resolves to under `flake.lock` (the `./dev clippy`
  gate), downloaded by rules_rust — no nix involved.
- **Workspace:** 132 Rust crates (`cargo metadata` workspace members), **30 dependency waves** over
  normal + build dependencies. All crates are edition 2021; there are no workspace proc-macros.
- **Hard roots** (a workspace `build.rs`, LiveKit/webrtc, or Tauri) — 22 crates:
  `tddy-build`, `tddy-coder-cli`, `tddy-daemon`, `tddy-daemon-livekit`, `tddy-desktop`, `tddy-e2e`, `tddy-index-daemon`, `tddy-ios-emulator`, `tddy-livekit`, `tddy-livekit-screen-capture`, `tddy-rdp`, `tddy-remote-git-repo-cli`, `tddy-room-testkit`, `tddy-rpc`, `tddy-screenshare`, `tddy-service`, `tddy-session-sync-cli`, `tddy-supervisor`, `tddy-terminal-rpc`, `tddy-tools-cli`, `tddy-vnc`, `tddy-workflow-recipes`.
- **Clean set:** 41 crates (waves 1–6) depend on no hard root; 2 of them are LiveKit test infrastructure
  (`tddy-livekit-testkit`, `tddy-livekit-compat-tests`) and are left out with the LiveKit TODO → **39**.
- **`tddy-rpc`** (wave 3) has an 11-line `build.rs` that runs `prost_build` on one proto
  (`proto/rpc_envelope.proto`), needing only `protoc`. With it on Bazel, **14 more crates** become
  reachable: connectrpc, daemon-extensions, room-client, stdio, tauri-rpc, toolcall, agent-backend,
  coding-agent-specs, workflow-engine, presenter, core, sandbox-recipes, ssh-key, tui.
- **Streak reach:** 39 + 1 + 14 = **54 crates**. **78 crates** stay excluded, each recorded in a
  cause TODO by the bootstrap node.
- **Cargo proxy:** `~/.cargo/config.toml` replaces crates-io with `sparse+http://127.0.0.1:3080/index/`
  (crates-io-proxy, launchd). Repo `.cargo/config.toml` holds only the `-ObjC` link arg (LiveKit only).
  crate_universe runs cargo in an isolated `CARGO_HOME`; the bootstrap must prove that resolution and
  `.crate` downloads go through `:3080` (proxy log), or fall back to a host-only
  `--downloader_config` rewrite in an uncommitted `user.bazelrc`.
- **Shared cache precedent:** tinker-studio `ded149ca` — `.bazelrc` `build --disk_cache=~/.cache/bazel-disk-cache`,
  `--experimental_disk_cache_gc_max_size=20G`, `--experimental_disk_cache_gc_max_age=30d`; doc section
  "Sharing build outputs between checkouts" (10 s vs 98 s on a second worktree; output base 121 MB vs
  1.5 GB; `bazel clean --expunge` before deleting a worktree; delete the cache after a host toolchain
  upgrade). This repo: cap **10G** (operator, 2026-12-22: host has 40 GiB free).
- **Repo hazards for Bazel files:** `BUILD.yaml` files already exist (tddy-build's own manifests) — Bazel
  ignores them; always name Bazel files `BUILD.bazel` (macOS is case-insensitive: `BUILD` would collide
  with a `build/` directory). Repo-walking tests exist (`tddy-sandbox/tests/no_agent_vocabulary.rs`,
  `tddy-e2e/tests/install_*.rs`, `tddy-discovery`, `tddy-vm`) — so no `bazel-*` convenience symlinks in
  the tree (`--experimental_convenience_symlinks=ignore`). `node_modules`, `target/`, `.worktrees/`
  must be ignored by Bazel (`REPO.bazel` `ignore_directories`).
- **CI:** `scripts/ci-web-only.ts` fails closed, so a Bazel-only diff classifies as `full` and runs
  the whole cargo CI. That is the proof each node keeps cargo green; no CI change.

### Exploration 1 — dependency graph (`cargo metadata --format-version 1`)

Waves over normal + build workspace dependencies (dev-dependencies excluded):

| Wave | Crates | Members |
|---|---|---|
| 1 | 10 | `tddy-askpass`, `tddy-automations`, `tddy-codegen`, `tddy-demo-tui`, `tddy-fs`, `tddy-limits`, `tddy-livekit-compat-tests`, `tddy-livekit-testkit`, `tddy-users-file`, `tddy-workspace-bins` |
| 2 | 13 | `tddy-acp-stub`, `tddy-agent-skills`, `tddy-code-analysis`, `tddy-credentials`, `tddy-git-clone`, `tddy-graph`, `tddy-log`, `tddy-metrics`, `tddy-sandbox`, `tddy-subagent-worktree`, `tddy-task`, `tddy-usage`, `tddy-workflow` |
| 3 | 10 | `tddy-actions`, `tddy-credential-sync`, `tddy-lsp`, `tddy-metrics-store`, `tddy-process-capture`, `tddy-pty`, `tddy-remote-shell`, `tddy-rpc`, `tddy-sandbox-cgroups`, `tddy-semantic-index` |
| 4 | 10 | `tddy-build`, `tddy-code-restructuring`, `tddy-connectrpc`, `tddy-daemon-extensions`, `tddy-git`, `tddy-room-client`, `tddy-session-store`, `tddy-stdio`, `tddy-tauri-rpc`, `tddy-test-hosts` |
| 5 | 9 | `tddy-build-buildroot`, `tddy-build-docker`, `tddy-build-qemu`, `tddy-build-rust`, `tddy-build-typescript`, `tddy-changeset`, `tddy-session-catalog`, `tddy-supervisor`, `tddy-zed-extensions` |
| 6 | 2 | `tddy-session-actions`, `tddy-session-worktree` |
| 7 | 1 | `tddy-toolcall` |
| 8 | 1 | `tddy-agent-backend` |
| 9 | 2 | `tddy-coding-agent-specs`, `tddy-workflow-engine` |
| 10 | 1 | `tddy-presenter` |
| 11 | 1 | `tddy-core` |
| 12 | 3 | `tddy-sandbox-recipes`, `tddy-ssh-key`, `tddy-tui` |
| 13 | 1 | `tddy-service` |
| 14 | 8 | `tddy-accounts`, `tddy-github`, `tddy-index-daemon`, `tddy-livekit`, `tddy-projects`, `tddy-remote-git-repo`, `tddy-session-sync`, `tddy-tui-testkit` |
| 15 | 8 | `tddy-github-inbox`, `tddy-livekit-screen-capture`, `tddy-lsp-executor`, `tddy-remote-git-repo-cli`, `tddy-screenshare`, `tddy-session-sync-cli`, `tddy-session-tool-client`, `tddy-workflow-recipes` |
| 16 | 6 | `tddy-discovery`, `tddy-e2e`, `tddy-ios-emulator`, `tddy-rdp`, `tddy-vnc`, `tddy-work-queue` |
| 17 | 3 | `tddy-acp`, `tddy-coding-subagent`, `tddy-daemon-kernel` |
| 18 | 5 | `tddy-daemon-auth`, `tddy-spawn`, `tddy-telegram`, `tddy-terminal-rpc`, `tddy-worktree-service` |
| 19 | 3 | `tddy-app-debug`, `tddy-host-service`, `tddy-tool-engine` |
| 20 | 5 | `tddy-model-registry`, `tddy-sandbox-runner`, `tddy-screen-sharing`, `tddy-session-files`, `tddy-vm` |
| 21 | 6 | `tddy-demo-runner`, `tddy-sandbox-darwin`, `tddy-sandbox-qemu`, `tddy-session-agents`, `tddy-vm-build`, `tddy-vm-testkit` |
| 22 | 2 | `tddy-daemon-sandbox`, `tddy-testing-commons` |
| 23 | 4 | `tddy-bsp`, `tddy-integration-tests`, `tddy-sandbox-app`, `tddy-session-activity` |
| 24 | 6 | `tddy-cli-sessions`, `tddy-coder`, `tddy-daemon-livekit`, `tddy-demo-vm-service`, `tddy-host-roster`, `tddy-tools` |
| 25 | 5 | `tddy-coder-cli`, `tddy-demo`, `tddy-room-testkit`, `tddy-session-split`, `tddy-tools-cli` |
| 26 | 1 | `tddy-agent-launch` |
| 27 | 2 | `tddy-session-driver`, `tddy-session-lifecycle` |
| 28 | 2 | `tddy-daemon-rpc`, `tddy-telegram-control` |
| 29 | 1 | `tddy-daemon` |
| 30 | 1 | `tddy-desktop` |

### Why everything above wave 3 is blocked

Workspace `build.rs` scripts (from `docs/dev/todo/2026-11-28-bazel9-feasibility.md` § 1, re-checked):
`tddy-rpc` (1 proto, prost), `tddy-supervisor` (prost + `tddy_codegen::TddyServiceGenerator`),
`tddy-terminal-rpc` and `tddy-index-daemon` (prost + tonic passes, generator, tonic adapter),
`tddy-build` (prost with enum-string config), `tddy-service` (3 descriptor batches + tonic + output
patching), `tddy-workflow-recipes` (writes `generated/` and `schema-manifest.json` into its own source
tree), `tddy-livekit` (`-ObjC` link arg, webrtc-sys), `tddy-desktop/src-tauri` (tauri_build).
Nearly every crate from wave 4 up reaches `tddy-rpc` transitively.

### Excluded crates (78)

`tddy-accounts`, `tddy-acp`, `tddy-agent-launch`, `tddy-app-debug`, `tddy-bsp`, `tddy-build`, `tddy-build-buildroot`, `tddy-build-docker`, `tddy-build-qemu`, `tddy-build-rust`, `tddy-build-typescript`, `tddy-cli-sessions`, `tddy-coder`, `tddy-coder-cli`, `tddy-coding-subagent`, `tddy-daemon`, `tddy-daemon-auth`, `tddy-daemon-kernel`, `tddy-daemon-livekit`, `tddy-daemon-rpc`, `tddy-daemon-sandbox`, `tddy-demo`, `tddy-demo-runner`, `tddy-demo-vm-service`, `tddy-desktop`, `tddy-discovery`, `tddy-e2e`, `tddy-github`, `tddy-github-inbox`, `tddy-host-roster`, `tddy-host-service`, `tddy-index-daemon`, `tddy-integration-tests`, `tddy-ios-emulator`, `tddy-livekit`, `tddy-livekit-compat-tests`, `tddy-livekit-screen-capture`, `tddy-livekit-testkit`, `tddy-lsp-executor`, `tddy-model-registry`, `tddy-projects`, `tddy-rdp`, `tddy-remote-git-repo`, `tddy-remote-git-repo-cli`, `tddy-room-testkit`, `tddy-sandbox-app`, `tddy-sandbox-darwin`, `tddy-sandbox-qemu`, `tddy-sandbox-runner`, `tddy-screen-sharing`, `tddy-screenshare`, `tddy-service`, `tddy-session-activity`, `tddy-session-agents`, `tddy-session-driver`, `tddy-session-files`, `tddy-session-lifecycle`, `tddy-session-split`, `tddy-session-sync`, `tddy-session-sync-cli`, `tddy-session-tool-client`, `tddy-spawn`, `tddy-supervisor`, `tddy-telegram`, `tddy-telegram-control`, `tddy-terminal-rpc`, `tddy-testing-commons`, `tddy-tool-engine`, `tddy-tools`, `tddy-tools-cli`, `tddy-tui-testkit`, `tddy-vm`, `tddy-vm-build`, `tddy-vm-testkit`, `tddy-vnc`, `tddy-work-queue`, `tddy-workflow-recipes`, `tddy-worktree-service`

### Exploration 2 — test inventory of the streak crates

Markers grepped per test file (and its `mod x;` support modules): `Command::new|process::Command|tokio::process`
(child process), `CARGO_BIN_EXE|workspace_bin` (workspace binary), `testcontainers|docker`, `"git"`,
`sandbox-exec|unshare|cgroup`, use of an excluded dev-dependency (`tddy-testing-commons`,
`tddy-tool-engine`, `tddy-service`). A marked file is excluded; everything else is planned as a Bazel
test target. 41 crates carry a `tests/fs_port.rs` guard that scans the crate's own `src/` through
`env!("CARGO_MANIFEST_DIR")` — included, with the package files as test data (operator decision).

`include_str!` users: `tddy-actions` (`../../tools/*.yaml`, inside its package), `tddy-coding-agent-specs`
(`../specs/*.yaml`), `tddy-code-restructuring` unit tests (`tests/fixtures/…`), `tddy-tui` test
(`concat!(env!("CARGO_MANIFEST_DIR"), …)`), `tddy-session-worktree` test reading
`../../tddy-service/proto/tddy/v1/remote.proto` (cross-package), `tddy-livekit-testkit`
(`../../../.config/livekit-server.image`, excluded). Within-package reads need `compile_data`/`data`;
the one cross-package read needs the file exported (or the test excluded).

Third-party native builds reached by streak crates: `ring` + `aws-lc-sys` (via rustls: actions,
session-store, test-hosts, changeset, session-catalog, zed-extensions, session-*),
`libsqlite3-sys` bundled (usage, metrics-store, semantic-index, agent-backend…), `tree-sitter` +
`wasmtime` 36 through `tree-sitter`'s `wasm` feature (zed-extensions) — the highest-risk crate.
`sqlx` is used without `query!` macros (no `DATABASE_URL`).

### Exploration 3 — deferred-work cross-check (Step 2b)

- `docs/dev/todo/2026-11-28-bazel9-feasibility.md` — **informs, not resolved.** Its PoC proposal
  (rules_rust on 3 crates incl. `tddy-rpc` and a `CARGO_BIN_EXE` test) is partly delivered here; the
  analysis stays valid for the excluded crates. Referenced by the bootstrap node; nobody deletes it.
- `docs/dev/todo/2026-06-16-tddy-build.md` — tddy-build's own Bazel-*inspired* engine; unrelated.
- Code issues in streak crates (users-file, log, graph, credentials, task×2, sandbox, pty×3,
  sandbox-cgroups, code-restructuring×11, git, changeset, zed-extensions, session-actions,
  session-worktree×2, connectrpc, toolcall, agent-backend×6, workflow-engine, presenter×9, tui×16):
  all are code-shape findings; this streak adds `BUILD.bazel` files with globbed sources and changes no
  Rust code except Bazel-required path lookups → **unrelated**. None is claimed by an open PR
  (`**Claimed by:** none` on the four that carry the field).

### Exploration 4 — work queue

Queue `01a29ab0-23a3-72c0-b565-7f7058cd660c` holds one item (the planning task). This session may only
read it (`work_queue_status`); `work_queue_list` / `work_item_add` answer `PERMISSION_DENIED … only
addressed by a work queue`. The orchestrator records the items from the pass-1 node list.

## Exploration 2 — this node's crates and targets

Derived from `cargo metadata` (targets, cargo-resolved features) and a scan of every `tests/*.rs` file
plus the support modules it declares.

| Crate | Targets | In-crate tests | `tests/*.rs` | Features (cargo-resolved) | Workspace deps |
|---|---|---|---|---|---|
| [`tddy-code-restructuring`](../../../packages/tddy-code-restructuring/) | lib · bin: fake_lsp | 1181 | 99 | — | `tddy-fs`, `tddy-lsp`, `tddy-task` |
| [`tddy-git`](../../../packages/tddy-git/) | lib | 22 | 7 | — | `tddy-fs`, `tddy-remote-shell` |
| [`tddy-session-store`](../../../packages/tddy-session-store/) | lib | 17 | 1 | — | `tddy-actions`, `tddy-fs`, `tddy-task`, `tddy-workflow` |
| [`tddy-test-hosts`](../../../packages/tddy-test-hosts/) | lib | 4 | 0 | — | `tddy-actions` |

Planned Bazel labels: 5 build, 31 test. Excluded test files: 80.

| Test | Why it is left out (detected) | TODO |
|---|---|---|
| `packages/tddy-code-restructuring/tests/anchors_command_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/anchors_package_relative_path.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/apply_code_action.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/apply_compile_gate_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/apply_preflight_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/apply_tidy_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/cancellation_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/cluster_move_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/crate_move_test_modules.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/detach_method_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/escaping_types_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/every_spawn_is_recorded.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/extract_facade_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/extract_method_clean_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/extract_method_control_flow_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/extract_method_guard_lift_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/extract_method_signature_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/extract_variable_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/extraction_defects_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/facade_cycle_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/impl_item_anchor_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/impl_seam_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/import_pass_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/index_health_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/inline_paths_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/item_anchor_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/language_support_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/library_returns_its_results.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/live_plans_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_facades_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_fidelity_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_impl_members_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_item_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_item_beyond_the_basics_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_item_creates_module_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_item_into_an_existing_module_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_item_of_an_item_the_destination_imports_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_item_outside_facade_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_item_path_attribute_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_item_paths_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_module_to_crate_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_paths_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_to_crate_widening_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/multi_seam_extract_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/nested_module_move_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/plan_store_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/plan_store_resume_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/prelude_shadow_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/read_fields_through_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/read_fields_through_plan_lines.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/relative_visibility_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/rename_cross_file_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/reparent_module_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/reparent_module_beyond_the_basics_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/reparent_module_through_the_old_parents_import_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/repoint_call_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/repoint_call_plan_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/repoint_facade_imports_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/repoint_facade_imports_live_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/retarget_impl_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/retarget_impl_delegator_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/retarget_impl_plan_lines.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/same_crate_deep_check_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/same_crate_widening_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/sibling_module_paths_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/signature_assists_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/signature_rewrites_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/silent_server_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/spawn_record_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/static_check_item_anchors.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/test_module_reference_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/transactional_groups_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/unlinked_file_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/verify_by_support.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/wait_heartbeat_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/wedged_request_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/workspace_root_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-git/tests/as_user_worktree.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-git.md` |
| `packages/tddy-git/tests/bounded_remote_git.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-git.md` |
| `packages/tddy-git/tests/branch_worktree_resolution.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-git.md` |
