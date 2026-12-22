# Initial discovery — `#bazel-rust-2 9/19` daemon-kernel

## Exploration 1 — streak whole-work discovery (copied in full)

> Companion of `2026-12-22-bazel-rust-2-daemon-kernel.md`. Exploration 1 is the streak's whole-work discovery, copied in full; the node-specific
> findings follow it.


**Date:** 2026-12-22 · **Planning worktree:** `chore/bazel-rust-2-planning` · **Streak slug:** `#bazel-rust-2`

> Temporary whole-streak dump (`/plan-streak` Step 2). Each node's `{slug}-initial-discovery.md` copies it
> as Exploration 1. Never committed on a streak branch.

## Combined conclusions

- **Where streak 1 left it.** `#bazel-rust` (PRs #1292–#1304, gh stack #1303) is on master: **55** of the
  workspace's **134** Cargo packages have a `BUILD.bazel` (one `tddy_rust_crate` call each, `bazel/rust.bzl`),
  12 acceptance lists in `bazel/acceptance/`, runner `scripts/bazel-acceptance.sh --all`. **79** packages are
  off Bazel, and **127** test files plus **22** in-crate tests of on-Bazel crates are excluded or skipped,
  each named in a `docs/dev/todo/2026-12-22-bazel-*.md` record.
- **The gate is `tddy-service`.** Of the 79, only six have every workspace dependency on Bazel today:
  `tddy-build`, `tddy-service`, `tddy-supervisor` (three protobuf-codegen build scripts),
  `tddy-zed-extensions` (cmake) and the two LiveKit test crates. Everything else reaches `tddy-service`.
- **After the codegen node, 30 more packages are movable in nine dependency layers** (normal + build edges,
  `cargo metadata`): layer 2 `accounts, build-docker, build-rust, build-typescript, github, projects,
  remote-git-repo, session-sync, tui-testkit`; 3 `github-inbox, session-tool-client`; 4 `discovery,
  work-queue`; 5 `acp, coding-subagent, daemon-kernel`; 6 `daemon-auth, spawn, telegram, terminal-rpc
  (codegen), worktree-service`; 7 `app-debug, host-service, tool-engine`; 8 `model-registry, sandbox-runner,
  screen-sharing`; 9 `sandbox-darwin`; 10 `sandbox-testkit`.
- **The "VM cause" is not native.** `tddy-vm`, `tddy-vm-build`, `tddy-vm-testkit`, `tddy-sandbox-qemu`,
  `tddy-build-qemu`, `tddy-build-buildroot` have no native third-party build; their guest-booting tests are
  `#[ignore]`d (`./vm-tests`). They wait only on `tddy-build`, `tddy-host-service` and `tddy-sandbox-runner`.
- **`tddy-workflow-recipes`** waits only on `tddy-github` (layer 2). Its `build.rs` validates `generated/` and
  rewrites `schema-manifest.json` + `generated/*.rs` in the source tree, which a Bazel action cannot do.
- **With workflow-recipes and the VM libraries on Bazel, 15 more move** (`daemon-sandbox, session-files,
  integration-tests, bsp, demo-runner, session-activity, session-agents`, then `cli-sessions, coder,
  demo-vm-service, host-roster, demo, session-split, agent-launch, session-driver`).
- **Native SDK roots.** `tddy-zed-extensions` (tree-sitter `wasm` → `wasmtime-c-api-impl`, whose build script
  runs `cmake`) blocks `index-daemon, lsp-executor, sandbox-app, tools` (and `tools-cli, daemon-rpc, daemon`).
  LiveKit/webrtc (`livekit` crate → `webrtc-sys`, prebuilt libwebrtc download) blocks 20 packages, Tauri blocks
  `tddy-desktop`. **nix provides `cmake` and `git`** (`flake.nix:100,121`) but **not libwebrtc**.
- **LiveKit does not fit this streak's line.** Its behaviour needs are only codegen, service-clients and
  workflow-recipes (wave 4). In one linear stack it would either sit low — blocking the VM and session crate
  moves behind a risky native fix — or high, where the waves step back (illegal). It is taken out of the
  streak with Tauri; `docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md` (written by the zed node) records
  what releases it. Zed stays: its `tddy-tools` half genuinely needs the session crates (wave 7, top of line).
- **Test causes on crates already on Bazel**, from the TODOs:
  - *workspace binary* (`CARGO_BIN_EXE_*` at compile time, `tddy_workspace_bins::workspace_bin` at run time):
    `tddy-lsp` 12, `askpass` 1, `workspace-bins` 1, `stdio` 1, `agent-backend` 3, `code-restructuring` 3
    (fake_lsp only);
  - *git*: `tddy-git` 3, `session-worktree` 10, `subagent-worktree` 6 (+1 also needing `tddy-tool-engine`),
    `sandbox` 1, `agent-backend` 2;
  - *binary + git + toolchain tools*: `code-restructuring` 74 files + 21 in-crate tests (`cargo`, `rustfmt`),
    `git-clone` 1;
  - *child process*: `task` 1, `metrics` 1, `metrics-store` 1, `process-capture` 4, `remote-shell` 4,
    `agent-backend` 2 (one writes and runs a stub in its temp dir), `sandbox-cgroups` 3 (Linux-only files,
    `#![cfg(target_os = "linux")]`: zero tests on macOS);
  - *reads sibling crates*: `tddy-core` 3 shape tests, `daemon-extensions` 2 satellite tests
    (`cargo metadata --no-deps` over the whole checkout);
  - *feature unification*: `coding-agent-specs` 1 in-crate test (`serde_json/preserve_order`).
- **Macro gaps the plan predicts** (each node owns the one it needs): workspace **build**-dependencies for a
  build script (`tddy-codegen` is a workspace crate; `all_crate_deps(build = True)` gives third-party only);
  extra build-script sources (`tddy-service/build.rs` has `#[path = "build/*.rs"] mod`s); workspace binaries
  as test data; a per-crate cargo-files filegroup.
- **CI:** no Bazel job; `scripts/ci-web-only.ts` fails closed, so every node's diff runs the full cargo CI,
  which is the proof cargo stayed green.

## Exploration 1 — what is on Bazel, what is not

`cargo metadata --format-version 1 --no-deps --offline` (134 workspace packages) against
`find packages -name BUILD.bazel` (55). Off Bazel (79):

`tddy-accounts`, `tddy-acp`, `tddy-agent-launch`, `tddy-app-debug`, `tddy-bsp`, `tddy-build`,
`tddy-build-buildroot`, `tddy-build-docker`, `tddy-build-qemu`, `tddy-build-rust`, `tddy-build-typescript`,
`tddy-cli-sessions`, `tddy-coder`, `tddy-coder-cli`, `tddy-coding-subagent`, `tddy-daemon`, `tddy-daemon-auth`,
`tddy-daemon-kernel`, `tddy-daemon-livekit`, `tddy-daemon-rpc`, `tddy-daemon-sandbox`, `tddy-demo`,
`tddy-demo-runner`, `tddy-demo-vm-service`, `tddy-desktop`, `tddy-discovery`, `tddy-e2e`, `tddy-github`,
`tddy-github-inbox`, `tddy-host-roster`, `tddy-host-service`, `tddy-index-daemon`, `tddy-integration-tests`,
`tddy-ios-emulator`, `tddy-livekit`, `tddy-livekit-compat-tests`, `tddy-livekit-screen-capture`,
`tddy-livekit-testkit`, `tddy-lsp-executor`, `tddy-model-registry`, `tddy-projects`, `tddy-rdp`,
`tddy-remote-git-repo`, `tddy-remote-git-repo-cli`, `tddy-room-testkit`, `tddy-sandbox-app`,
`tddy-sandbox-darwin`, `tddy-sandbox-qemu`, `tddy-sandbox-runner`, `tddy-sandbox-testkit`,
`tddy-screen-sharing`, `tddy-screenshare`, `tddy-service`, `tddy-session-activity`, `tddy-session-agents`,
`tddy-session-driver`, `tddy-session-files`, `tddy-session-lifecycle`, `tddy-session-split`,
`tddy-session-sync`, `tddy-session-sync-cli`, `tddy-session-tool-client`, `tddy-spawn`, `tddy-supervisor`,
`tddy-telegram`, `tddy-telegram-control`, `tddy-terminal-rpc`, `tddy-tool-engine`, `tddy-tools`,
`tddy-tools-cli`, `tddy-tui-testkit`, `tddy-vm`, `tddy-vm-build`, `tddy-vm-testkit`, `tddy-vnc`,
`tddy-work-queue`, `tddy-workflow-recipes`, `tddy-worktree-service`, `tddy-zed-extensions`.

Blocked sets per cause (transitive over normal + build edges among off crates):

| Cause | Roots | Blocks |
|---|---|---|
| protobuf codegen | `tddy-build`, `tddy-service`, `tddy-supervisor` (+ `terminal-rpc`, `index-daemon` in their layers) | every off crate but the LiveKit test crates and zed |
| workflow-recipes build.rs | `tddy-workflow-recipes` | 25 (session-files/agents/activity, coder, agent-launch, tools, daemon…) |
| VM (not native) | `tddy-vm`, `vm-build`, `vm-testkit`, `sandbox-qemu`, `build-qemu`, `build-buildroot`, `demo-vm-service` | 29 |
| zed / cmake | `tddy-zed-extensions` | 9: `index-daemon`, `lsp-executor`, `sandbox-app`, `tools`, `tools-cli`, `daemon-rpc`, `daemon`, `desktop` |
| LiveKit / webrtc | `tddy-livekit` and the crates naming the `livekit` crate (`daemon`, `daemon-livekit`, `daemon-rpc`, `coder-cli`, `e2e`, `livekit-screen-capture`, `screenshare`, `session-lifecycle`) + the two test crates | 20 |
| Tauri | `tddy-desktop` | 1 |

## Exploration 2 — the codegen build scripts

- `tddy-supervisor/build.rs` (24 lines): prost + `tddy_codegen::TddyServiceGenerator` (rpc server only),
  `proto/supervisor.proto`. Build-dependency `tddy-codegen` (workspace, on Bazel since #1293).
- `tddy-build/build.rs`: prost with serde `type_attribute`s and string↔enum `field_attribute`s on two
  protos under `proto/tddy/build/v1/`. No workspace build-dependency.
- `tddy-service/build.rs`: `#[path = "build/{core_services,descriptors,platform_services,unbundled_families}.rs"]`
  modules (790 lines), 29 `compile_protos` calls over `proto/**`, tonic-build + prost + `TddyServiceGenerator`
  (`tddy-codegen` feature `tonic`), and `ensure_exec_tools_tonic_adapter()` which reads and rewrites
  `$OUT_DIR/exec_tools.rs` (appending `exec_tool_tonic_adapter_supplement.rs` via `include_str!`). Writing
  inside `OUT_DIR` is allowed in a `cargo_build_script` action; the `#[path]` modules and the `include_str!`
  file must be compile inputs of the build script, which today's macro (`srcs = ["build.rs"]`,
  `data = package_files`) does not give it.
- `tddy-terminal-rpc/build.rs` and `tddy-index-daemon/build.rs`: two passes (prost + generator with tonic
  adapter, then tonic into `$OUT_DIR/tonic_<name>/`) plus a descriptor-only pass into
  `$OUT_DIR/descriptor_set_only/`. Subdirectories of `OUT_DIR` are fine for `cargo_build_script`.
- `tddy-rpc` (`#bazel-rust 6/11`) already proved `protoc = True` (`PROTOC` from `toolchains_protoc` 27.3).

## Exploration 3 — `tddy-workflow-recipes/build.rs`

Reads `goals.json`, validates `generated/tdd/<schema>` and `proto/<proto>` exist, writes
`schema-manifest.json` and `generated/{proto_basenames,goal_registry}.rs` next to the sources
(`CARGO_MANIFEST_DIR`), with `rerun-if-changed` on `goals.json`, `build.rs`, `proto/`, `generated/tdd/`. The
generated files are committed by policy (memory: "commit schema-manifest.json"). Under Bazel the source tree is
read-only to actions. Recommended shape (from the TODO): the library compiles the committed
`generated/*.rs`; the build script writes only into `OUT_DIR` when it runs under Bazel — or, minimal and
cargo-neutral, a `cargo_build_script` is not used at all and a Bazel test regenerates into the output tree and
diffs against the committed copies. The node decides with a cargo test of its own.

## Exploration 4 — tests of on-Bazel crates that are excluded

From `grep '^excluded' bazel/acceptance/*.txt` (127 lines) and the two `unit_test_skips` lists
(`tddy-code-restructuring` 21, `tddy-coding-agent-specs` 1):

| Crate | Excluded | Cause(s) |
|---|---|---|
| `tddy-code-restructuring` | 77 + 21 in-crate | workspace binary `fake_lsp`, git, `cargo`/`rustfmt` |
| `tddy-lsp` | 12 | `CARGO_BIN_EXE_fake_lsp` |
| `tddy-session-worktree` | 10 | git |
| `tddy-agent-backend` | 7 | workspace binary (3), git (2), child process / temp-dir stub (2) |
| `tddy-subagent-worktree` | 7 | git (+ `tddy-tool-engine` for one) |
| `tddy-process-capture`, `tddy-remote-shell` | 4 each | child process (`sleep`, `sh`, `kill`) |
| `tddy-git`, `tddy-core`, `tddy-sandbox-cgroups` | 3 each | git; sibling sources; Linux cgroups |
| `tddy-daemon-extensions` | 2 | whole-workspace `cargo metadata` |
| `askpass`, `workspace-bins`, `stdio`, `git-clone`, `task`, `metrics`, `metrics-store`, `sandbox`, `connectrpc` | 1 each | binary / binary / binary / binary+git / child / child / child / git / `tddy-service` |
| `tddy-coding-agent-specs` | 1 in-crate | `serde_json/preserve_order` unified on by crate_universe |

How tests find binaries: `env!("CARGO_BIN_EXE_<bin>")` (compile time; `tddy-lsp`, `code-restructuring`,
`stdio`, `askpass`, `git-clone`) and `tddy_workspace_bins::workspace_bin(name)` (run time; `<target>/<profile>/`
next to the test executable, overridable by `TDDY_WORKSPACE_BIN_DIR`). 106 test files workspace-wide use
`CARGO_BIN_EXE_*`; under Bazel a binary is a runfile, not a sibling of the test.

## Exploration 5 — deferred-work cross-check (Step 2b)

- `docs/dev/todo/2026-12-22-bazel-*.md` (26 records) — **the backlog this streak burns down**; each node
  claims the records (or the rows of a record) it closes, listed in its `## Prerequisites`.
- `docs/dev/todo/2026-11-28-bazel9-feasibility.md` — **informs, not resolved**; nobody deletes it.
- `docs/dev/todo/2026-12-22-restructure-move-module-to-crate-leaves-the-origin-wired.md` — **unrelated**
  (restructure engine).
- `packages/*/docs/code-issues/` in the streak's crates (supervisor ×9, service, workflow-recipes,
  code-restructuring ×11, git, session-worktree ×2, agent-backend ×6, …): code-shape findings; this streak adds
  Bazel files and changes Rust only where Bazel needs it → **unrelated**. `grep -rl 'Claimed by:\*\* #'` over
  them finds none claimed by an open PR.

## Exploration 6 — work queue

Queue `01a29ab0-23a3-72c0-b565-7f7058cd660c`: n1–n13 are `#bazel-rust` (merged), n14 is this planning task.
This session is only addressed by the queue: `work_queue_status` works, `work_queue_list` / `work_item_add`
answer `PERMISSION_DENIED … only addressed by a work queue`. The orchestrator records the items from the
pass-1 node list.

## Exploration 7 — probe: host git under Bazel's darwin sandbox

To settle hermetic-vs-host git with evidence, `tddy-git`'s three excluded tests were run once with their
`excluded_tests` removed (temporary edit, restored by the probe script), under the runner's conditions
(`env -i`, nix-free `PATH`, `--nohome_rc`, `USE_BAZEL_VERSION` from `.bazelversion`):

```
//packages/tddy-git:test-bounded_remote_git          PASSED in 4.9s
//packages/tddy-git:test-branch_worktree_resolution  PASSED in 3.4s
//packages/tddy-git:test-as_user_worktree            FAILED in 4.0s
  left:  Some("/private/tmp/tddy-as-user-wt-…/repo/.worktrees/session-1")
  right: Some("/tmp/tddy-as-user-wt-…/repo/.worktrees/session-1")
INFO: 565 processes: 279 internal, 289 darwin-sandbox.   (first run in a fresh output base: 200 s)
```

- **Host git (`/usr/bin/git`, Xcode CLT) runs inside the darwin sandbox** from the default test `PATH`, with no
  extra environment: two of three tests pass untouched. The "runs git" exclusions are mostly not a git problem.
- The failure is macOS's `/tmp` → `/private/tmp` symlink: the test builds its expected path from a temp dir under
  `/tmp`, git reports the resolved one. A test-side fix (canonicalize the expected path, or a canonical `TMPDIR`),
  not a git one.
- **Recommendation for n4: host git.** There is no maintained hermetic git module in the BCR; nix's git cannot be
  used because the runner is nix-free by design; host git is the same trust class as the host Xcode clang Bazel
  already compiles with. Asked the orchestrator (operator's call per the brief); planned as host git.

## Exploration 8 — git: the operator's stub decision and the contract inventory

**Decision (operator, 2026-12-22, relayed by the orchestrator as back-channel message `m-53cc8eb8`):**
neither host nor hermetic git. Tests use a **stub**: our own Rust binary implementing the git CLI
contract the code and tests rely on, failing loudly on anything outside it, with no fallback to real
git. The git executable path is overridable by an environment variable at **one resolution point** in
the code that spawns git. Exploration 7's probe stays as evidence only.

**Spawn sites today (grep, `Command::new("git")`):** 176 sites in 61 source files across 25 crates —
`tddy-worktree-service` 9 files, `tddy-work-queue` 6, `tddy-session-lifecycle` 6, `tddy-daemon-rpc` 6,
`tddy-git` 5, `tddy-agent-launch` 4, `tddy-session-worktree` 3, `tddy-workflow-recipes` 2,
`tddy-tool-engine` 2, `tddy-session-sync` 2, `tddy-session-agents` 2, and one file each in
`tddy-zed-extensions`, `tddy-testing-commons`, `tddy-subagent-worktree`, `tddy-spawn`,
`tddy-session-split`, `tddy-session-files`, `tddy-session-activity`, `tddy-sandbox`, `tddy-projects`,
`tddy-presenter`, `tddy-e2e`, `tddy-daemon-sandbox`, `tddy-code-restructuring`, `tddy-agent-backend`.
No resolution point exists; no crate depends on `git2`/`gix`. 190 test files spawn git directly for
fixtures (78 local `fn git(..)` helpers). `tddy-git`'s `remote_process`/`ssh_exec` build `git …`
command strings run on another host — not a local spawn, outside the seam.

**Contract used by the crates on Bazel (`tddy-git`, `-session-worktree`, `-subagent-worktree`,
`-sandbox`, `-agent-backend`, `-testing-commons`) and their tests** (subcommand → flags seen):
`init` (`--bare`, `-b`/`--initial-branch`, `-q`) · `config` (`user.name`, `user.email`,
`commit.gpgsign`, `remote.<n>.uploadpack`) · `add` (`-A`, `--`) · `commit` (`-m`, `-q`,
`--allow-empty`, `--no-verify`) · `rev-parse` (`--short`, `--verify`, `--quiet`, `--abbrev-ref`,
`--git-common-dir`, `--git-path`, `--path-format=absolute`) · `branch` (`--show-current`, `-M`, `-D`,
`-r`, `--format=%(refname:short)`, `--sort=-committerdate`) · `checkout` (`-b`, `--detach`) · `switch`
(`--orphan`, `--ignore-other-worktrees`) · `status --porcelain --untracked-files=all` · `log`
(`--format`, `-1`, `--first-parent`, `--reverse`) · `symbolic-ref` (`-q`, `--short`) · `for-each-ref
--format` · `update-ref -d` · `show` · `ls-files -u` · `write-tree` · `reset --hard` · `clean -fd` ·
`worktree add|list --porcelain|remove --force|prune` · `remote add` · `push` (`-u`, `-q`) · `fetch` ·
`clone` · `ls-remote` · `diff` (`--cached`, `--numstat`, `--name-status`, `--name-only`, `--binary`,
`-z`, `--no-renames`, `--no-ext-diff`, `--no-textconv`) · `apply --3way` · `rev-list` (`--count`,
`--left-right`, `--first-parent`, `--no-walk=unsorted`, `-n`, `--merges`, `--no-merges`, `--reverse`)
· `merge-base` (`--is-ancestor`) · `check-ignore --stdin -z` (`tddy-sandbox`, with
`GIT_CEILING_DIRECTORIES`, and `GIT_DIR`/`GIT_WORK_TREE`/`GIT_INDEX_FILE`/`GIT_COMMON_DIR` removed).
Environment honoured: `GIT_AUTHOR_*`/`GIT_COMMITTER_*`, `GIT_TERMINAL_PROMPT`, `GIT_OPTIONAL_LOCKS`,
`GIT_CEILING_DIRECTORIES`. `GIT_INDEX_FILE` (used by `tddy-daemon-livekit`) is outside the first cut.
`tddy-code-restructuring`/`tddy-git-clone` add `apply`, `clone`, `push`, `status`, `ls-files`.

**The 22 excluded git tests by the capability that completes them** (grep screen; the stub's refusal
re-checks it at green):

| Capability | Tests |
|---|---|
| local repo + worktrees | `tddy-git/branch_worktree_resolution.rs`; `tddy-agent-backend/headless_protocol_unit.rs`, `session_pointer.rs` |
| + local-path remotes | `tddy-git/as_user_worktree.rs`, `bounded_remote_git.rs`; `tddy-session-worktree/chain_base_off_worker.rs`, `remote_branch_ref_acceptance.rs`, `resume_selected_branch_acceptance.rs`, `reused_worktree_ownership.rs`, `unfetched_branch_start.rs`, `worktree_prefers_existing_for_branch.rs`, `worktree_resume_reuse.rs`; `tddy-subagent-worktree/reset_acceptance.rs` |
| + diff / apply / check-ignore / rev-list / merge-base | `tddy-session-worktree/branch_base_sync_acceptance.rs`, `branch_worktree_intent_acceptance.rs`, `unified_chain_base_resolution.rs`; `tddy-subagent-worktree/caller_sync_acceptance.rs`, `conversation_worktree_acceptance.rs`, `diff_acceptance.rs`, `range_pull_acceptance.rs`, `subagent_lineage_acceptance.rs`; `tddy-sandbox/context_manifest_acceptance.rs` |

**Design (sent to the orchestrator for D1–D3):** leaf crate `tddy-git-exec` (std only) reading
`TDDY_GIT_BIN` — unset → `git` on `PATH`; set but not an executable file → hard error, no fallback;
every source spawn site routed through it; a guard test bans `Command::new("git")` elsewhere. Crate
`tddy-git-stub` (bin) over its own store (`.git` layout so path probes work; objects hashed with
`sha1` + `hex`, already locked). Macro option `git_stub = True` → the stub as test data and
`TDDY_GIT_BIN=$(rlocationpath …)`. The host-git node is replaced by four: resolution point, local,
remotes, diff family; `restructuring-tests` moves above them.


## Exploration 9 — this node's crates and targets

Derived from `cargo metadata` (targets, cargo-resolved features, workspace dependencies) and a grep screen of every `tests/*.rs` file plus the `mod x;` support modules it declares: `Command::new|process::Command|tokio::process` (child process), `CARGO_BIN_EXE|workspace_bin` (workspace binary), `"git"`, `testcontainers|docker`, `sandbox-exec|unshare|cgroup`, `PermissionsExt|set_permissions` (writes and runs an executable, lesson 31), `CARGO_MANIFEST_DIR…parent()` / `../tddy-` (reads sibling packages), and use of a dev-dependency that is not on Bazel after this node. In-crate tests that import such a crate turn `unit_tests` off (lesson 29). The screen over-excludes by design; lesson 34 says run first.

| Crate | Targets | In-crate tests | `tests/*.rs` | Features (cargo-resolved) | Workspace deps (normal · build) | Build script |
|---|---|---|---|---|---|---|
| [`tddy-acp`](../../../packages/tddy-acp/) | lib | 8 | 1 | — | `tddy-core`, `tddy-discovery` | — |
| [`tddy-coding-subagent`](../../../packages/tddy-coding-subagent/) | lib | 4 | 21 | — | `tddy-agent-backend`, `tddy-coding-agent-specs`, `tddy-discovery`, `tddy-fs`, `tddy-usage` | — |
| [`tddy-daemon-kernel`](../../../packages/tddy-daemon-kernel/) | lib | 181 | 20 | — | `tddy-accounts`, `tddy-core`, `tddy-daemon-extensions`, `tddy-discovery`, `tddy-fs`, `tddy-github`, `tddy-metrics`, `tddy-rpc`, `tddy-sandbox`, `tddy-service`, `tddy-ssh-key`, `tddy-stdio`, `tddy-task`, `tddy-users-file` | — |
| [`tddy-daemon-auth`](../../../packages/tddy-daemon-auth/) | lib | 72 (`unit_tests = False`: tddy-daemon-livekit, tddy-livekit) | 21 | — | `tddy-core`, `tddy-credentials`, `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-fs`, `tddy-github`, `tddy-rpc`, `tddy-service` | — |
| [`tddy-spawn`](../../../packages/tddy-spawn/) | lib | 58 (`unit_tests = False`: tddy-coder) | 22 | — | `tddy-core`, `tddy-daemon-kernel`, `tddy-fs`, `tddy-remote-shell`, `tddy-supervisor`, `tddy-task`, `tddy-usage` | — |
| [`tddy-telegram`](../../../packages/tddy-telegram/) | lib | 19 | 2 | — | `tddy-core`, `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-fs`, `tddy-github`, `tddy-rpc`, `tddy-service` | — |
| [`tddy-terminal-rpc`](../../../packages/tddy-terminal-rpc/) | lib | 13 | 19 | — | `tddy-daemon-kernel`, `tddy-pty`, `tddy-room-client`, `tddy-rpc`, `tddy-service`, `tddy-task` · build: `tddy-codegen` | yes |
| [`tddy-worktree-service`](../../../packages/tddy-worktree-service/) | lib | 42 (`unit_tests = False`: tddy-livekit) | 26 | — | `tddy-core`, `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-fs`, `tddy-github`, `tddy-github-inbox`, `tddy-projects`, `tddy-remote-shell`, `tddy-rpc`, `tddy-service`, `tddy-ssh-key`, `tddy-task` | — |
| [`tddy-app-debug`](../../../packages/tddy-app-debug/) | lib | 21 | 6 | — | `tddy-core`, `tddy-daemon-auth`, `tddy-daemon-kernel`, `tddy-github`, `tddy-projects`, `tddy-rpc`, `tddy-service` | — |
| [`tddy-host-service`](../../../packages/tddy-host-service/) | lib | 234 | 23 | — | `tddy-accounts`, `tddy-askpass`, `tddy-core`, `tddy-daemon-kernel`, `tddy-fs`, `tddy-remote-shell`, `tddy-rpc`, `tddy-service`, `tddy-spawn`, `tddy-ssh-key`, `tddy-task`, `tddy-worktree-service` | — |
| [`tddy-tool-engine`](../../../packages/tddy-tool-engine/) | lib | 100 | 56 | — | `tddy-automations`, `tddy-coding-agent-specs`, `tddy-core`, `tddy-daemon-kernel`, `tddy-discovery`, `tddy-fs`, `tddy-remote-shell`, `tddy-rpc`, `tddy-service`, `tddy-task`, `tddy-workflow`, `tddy-worktree-service` | — |

| Test | Why it is left out (grep screen) | TODO |
|---|---|---|
| `packages/tddy-coding-subagent/tests/coding_agent_session_acceptance.rs` | spawns a child process; runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md` |
| `packages/tddy-coding-subagent/tests/conversation_updates_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md` |
| `packages/tddy-coding-subagent/tests/headless_session_permission_yield.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md` |
| `packages/tddy-coding-subagent/tests/headless_session_turns.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md` |
| `packages/tddy-coding-subagent/tests/main_agent_answer_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md` |
| `packages/tddy-coding-subagent/tests/permission_defer_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md` |
| `packages/tddy-coding-subagent/tests/permission_frames_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md` |
| `packages/tddy-coding-subagent/tests/permission_yield_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md` |
| `packages/tddy-coding-subagent/tests/session_hooks_lifetime.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md` |
| `packages/tddy-daemon-kernel/tests/kernel_surface_acceptance.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-kernel.md` |
| `packages/tddy-daemon-kernel/tests/pre_exec_stages_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-kernel.md` |
| `packages/tddy-daemon-kernel/tests/privilege_change_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-kernel.md` |
| `packages/tddy-daemon-kernel/tests/telegram_extraction_shape.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-kernel.md` |
| `packages/tddy-daemon-auth/tests/auth_storage_posture_warning_acceptance.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-auth.md` |
| `packages/tddy-daemon-auth/tests/cross_crate_session_token_acceptance.rs` | uses excluded crate tddy-daemon-livekit | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-auth.md` |
| `packages/tddy-daemon-auth/tests/login_time_token_store_is_retired.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-auth.md` |
| `packages/tddy-daemon-auth/tests/token_service_acceptance.rs` | uses excluded crate tddy-daemon-livekit | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-auth.md` |
| `packages/tddy-daemon-auth/src (unit tests)` | uses excluded crate tddy-daemon-livekit; uses excluded crate tddy-livekit | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-auth.md` |
| `packages/tddy-spawn/tests/agent_def_spawn_argv_unit.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/brokered_user_runner.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/child_exit_acceptance.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/clone_privilege_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/clone_progress_acceptance.rs` | spawns a child process; runs git; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/os_user_shell.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/os_user_shell_through_a_supervisor.rs` | needs a sandbox; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/pre_exec_safety.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/provider_route_file.rs` | spawns a child process; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/session_git_environment.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/spawn_session_id_uuid_v7.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/supervised_clone_plan.rs` | runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/usage_context_spawn.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/worker_concurrency_acceptance.rs` | spawns a child process; runs git; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/src (unit tests)` | uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-worktree-service/tests/base_freshness_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/branch_owner_unit.rs` | uses excluded crate tddy-session-lifecycle | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/cut_base_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/remote_git_livekit_acceptance.rs` | spawns a child process; runs git; needs docker; uses excluded crate tddy-daemon-livekit; uses excluded crate tddy-livekit; uses excluded crate tddy-livekit-testkit | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/remote_git_relay_acceptance.rs` | spawns a child process; runs git; uses excluded crate tddy-livekit; uses excluded crate tddy-session-lifecycle | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/remote_git_service_acceptance.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/remote_git_ssh_clone_acceptance.rs` | runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/remote_git_ssh_serve_acceptance.rs` | runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/remote_pack_over_shell_acceptance.rs` | runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/stream_read_worktree_file_acceptance.rs` | spawns a child process; runs git; reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/stream_read_worktree_file_rpc_acceptance.rs` | spawns a child process; runs git; reads sibling packages; uses excluded crate tddy-livekit | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/stream_worktree_stats_rpc.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/target_worktree_actions_acceptance.rs` | spawns a child process; runs git; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/target_worktree_stats_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/worktree_files_rpc.rs` | spawns a child process; runs git; reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/worktree_key_gate_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/worktree_loss.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/worktree_session_actions_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/worktree_sync_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/worktrees_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/worktrees_rpc.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/src (unit tests)` | uses excluded crate tddy-livekit | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-host-service/tests/brokered_agent_probe.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-host-service.md` |
| `packages/tddy-host-service/tests/coder_lifecycle_acceptance.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-host-service.md` |
| `packages/tddy-host-service/tests/coder_schedule_acceptance.rs` | needs a sandbox | `docs/dev/todo/2026-12-22-bazel-tests-tddy-host-service.md` |
| `packages/tddy-host-service/tests/host_lifecycle_rpc_acceptance.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-host-service.md` |
| `packages/tddy-tool-engine/tests/execute_tool_acceptance.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tool-engine.md` |
| `packages/tddy-tool-engine/tests/shell_containment_red.rs` | spawns a child process; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tool-engine.md` |
| `packages/tddy-tool-engine/tests/start_session_args_parity.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tool-engine.md` |
| `packages/tddy-tool-engine/tests/tool_engine_acceptance.rs` | uses excluded crate tddy-session-lifecycle | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tool-engine.md` |
| `packages/tddy-tool-engine/tests/work_queue_vocabulary.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tool-engine.md` |
| `packages/tddy-tool-engine/tests/worktree_tools_parity.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tool-engine.md` |
