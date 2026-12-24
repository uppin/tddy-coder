# Initial discovery — `#bazel-rust-2 11/19` git-stub-remotes

## Exploration 1 — streak whole-work discovery (copied in full)

> Companion of `2026-12-22-bazel-rust-2-git-stub-remotes.md`. Exploration 1 is the streak's whole-work discovery, copied in full; the node-specific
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

Taken from the `excluded` lines of `bazel/acceptance/*.txt` and the TODO records that name them.

| Crate | Tests re-enabled | Today excluded in | TODO |
|---|---|---|---|
| [`tddy-git`](../../../packages/tddy-git/) | 2: `as_user_worktree.rs`, `bounded_remote_git.rs` | `bazel/acceptance/restructure-git.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-git.md` |
| [`tddy-session-worktree`](../../../packages/tddy-session-worktree/) | 7: `chain_base_off_worker.rs`, `remote_branch_ref_acceptance.rs`, `resume_selected_branch_acceptance.rs`, `reused_worktree_ownership.rs`, `unfetched_branch_start.rs`, `worktree_prefers_existing_for_branch.rs`, `worktree_resume_reuse.rs` | `bazel/acceptance/session-libs.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-worktree.md` |
| [`tddy-subagent-worktree`](../../../packages/tddy-subagent-worktree/) | 1: `reset_acceptance.rs` | `bazel/acceptance/process-libs.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md` |

## Exploration 10 — D1: cargo tests on the stub (operator answer, 2026-12-22)

**Answer (relayed by the orchestrator, resent after a daemon hang):** D1 = cargo too. Cargo tests must also run against the
stub, so no test anywhere uses host git; production code still defaults to `git` when `TDDY_GIT_BIN` is unset. D2
(`TDDY_GIT_BIN`) and D3 (`tddy-git-exec` + `tddy-git-stub`, no new external dependency) accepted. Rework asked for: a
shared test-support way for cargo tests to locate the built stub, built first the way `tddy-tools` is for scoped runs
(`./test` / CI adjusted in the first stub node); each stub node switches its tests in cargo and Bazel at once; tests the
stub does not cover yet stay on real git with a TODO naming the node that moves them, until the last stub node; the
conformance safeguard is the stub's golden outputs recorded from real git.

**What the flows look like today** (read 2026-12-22):

- `./test` builds the binaries other packages' tests exec by path (`tddy-tools-cli`, `tddy-sandbox-runner`,
  `tddy-askpass`, …) before `cargo test --no-fail-fast … -- --test-threads=1`, and sources
  `scripts/ssh-exec-test-fixture.sh`.
- CI (`.github/workflows/ci.yml`) runs nextest (one process per test). Binaries of other packages come from the
  `Rust build` job's `rust-fixture-bins` artifact, installed into `target/${PROFILE}` and found by the profile-aware
  lookup in `tddy-workspace-bins` (`TDDY_WORKSPACE_BIN_DIR`).
- `tddy-testing-commons` already spawns git for its repository fixtures (`init`, `add`, `commit`, `config`, `branch`,
  `remote`, `push`); 44 crates depend on it.
- The SSH exec fixture is a fake `ssh` (`packages/tddy-tool-engine/tests/fixtures/bin/ssh`) that runs the "remote"
  command strings (`git -C … worktree add …` from `tddy-git`'s `remote_checkout`) **on this host**, and the fixture
  script runs `git init`/`commit` itself — so under D1 it is in scope (n11).

**Screen: test files that spawn git themselves** — 193 under `packages/*/tests` plus 28 `src` files with `#[cfg(test)]`
code, 221 in all, across 27 crates. Classified by the highest capability their git calls need (local < remotes < diff <
merge). Two columns, because a test also reaches its crate's production git: the truth is between them, and the stub's
refusal settles each file at green.

| Capability (node) | Files, by their own git calls | Files, adding their crate's `src` git calls | Crates (crate-level count) |
|---|---|---|---|
| local (n8 git-stub-local) | 75 | 39 | `tddy-code-restructuring` 8, `tddy-daemon` 6, `tddy-index-daemon` 6, `tddy-agent-launch` 4, `tddy-daemon-livekit` 4, `tddy-agent-backend` 2, `tddy-coder` 2, `tddy-daemon-sandbox` 1, `tddy-livekit-compat-tests` 1, `tddy-presenter` 1, `tddy-session-activity` 1, `tddy-session-files` 1, `tddy-subagent-worktree` 1, `tddy-zed-extensions` 1 |
| remotes (n11 git-stub-remotes) | 124 | 32 | `tddy-daemon` 6, `tddy-git` 6, `tddy-telegram-control` 6, `tddy-integration-tests` 4, `tddy-coder` 2, `tddy-projects` 2, `tddy-spawn` 2, `tddy-agent-launch` 1, `tddy-coder-cli` 1, `tddy-e2e` 1, `tddy-git-clone` 1 |
| diff (n13 git-stub-diff) | 19 | 121 | `tddy-session-lifecycle` 58, `tddy-daemon-rpc` 39, `tddy-session-worktree` 12, `tddy-daemon-livekit` 2, `tddy-session-agents` 2, `tddy-session-sync` 2, `tddy-tool-engine` 2, `tddy-index-daemon` 1, `tddy-integration-tests` 1, `tddy-livekit-compat-tests` 1, `tddy-sandbox` 1 |
| merge (n16 git-stub-merge) | 3 | 29 | `tddy-worktree-service` 19, `tddy-workflow-recipes` 6, `tddy-work-queue` 4 |

Subcommands the tests use that the contract had not listed: `merge`, `rebase`, `stash` (`tddy-worktree-service`,
`tddy-work-queue`, `tddy-workflow-recipes`), `read-tree`, `commit-tree`, `cat-file`, `ls-tree`, `mv`, `rm`, `prune`,
`count-objects`, `fsck`. Merge, rebase and stash need a 3-way content merge, a capability of its own: **n16
git-stub-merge** is added after n13 (wave 5, above n15 in the `git-seam` stack, which it does not depend on —
flattening), and it is the last stub node.

### Files of this node's capability

- `packages/tddy-agent-launch/tests/support/sshd.rs`
- `packages/tddy-coder-cli/tests/common/mod.rs`
- `packages/tddy-coder/tests/common/mod.rs`
- `packages/tddy-coder/tests/spec_headless_backend.rs`
- `packages/tddy-daemon-rpc/tests/cross_host_stack_parent_acceptance.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/list_project_branches_acceptance.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/orchestrator_base_freshness_acceptance.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/orchestrator_reach_acceptance.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/orchestrator_repo_root_resolution_acceptance.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/orchestrator_session_files_acceptance.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/planned_pr_mutation_rpc_acceptance.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/project_home_read_only_exec_tools_acceptance.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/project_home_session_tools_acceptance.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/query_branch_resolution_acceptance.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/repoint_local_gh_token.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/sandboxed_codebase_lifecycle_exec_tool_acceptance.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/sandboxed_codebase_placement_exec_tool_acceptance.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/sandboxed_codebase_seatbelt_acceptance.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/session_room_exec_tool_acceptance.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/stream_execute_tool_acceptance.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/support/mod.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/work_queue_commit_flow_rpc_acceptance.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/workspace_sandbox_resume_acceptance.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/workspace_session_exec_tool_acceptance.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/workspace_tool_sandbox_acceptance.rs` (own calls only)
- `packages/tddy-daemon-rpc/tests/workspace_tool_sandbox_seatbelt_acceptance.rs` (own calls only)
- `packages/tddy-daemon/tests/optional_github_acceptance.rs`
- `packages/tddy-daemon/tests/orchestrator_target_start_acceptance.rs`
- `packages/tddy-daemon/tests/remote_managed_worktree_cross_host_acceptance.rs`
- `packages/tddy-daemon/tests/session_attach_cross_host_acceptance.rs`
- `packages/tddy-daemon/tests/session_room_cross_host_acceptance.rs`
- `packages/tddy-daemon/tests/staging_forwarding_acceptance.rs`
- `packages/tddy-e2e/tests/install_supervisor.rs` (crate-level only)
- `packages/tddy-git-clone/tests/clone_helper.rs`
- `packages/tddy-git/src/lib.rs`
- `packages/tddy-git/src/refs.rs` (crate-level only)
- `packages/tddy-git/src/remote.rs`
- `packages/tddy-git/tests/as_user_worktree.rs`
- `packages/tddy-git/tests/bounded_remote_git.rs`
- `packages/tddy-git/tests/branch_worktree_resolution.rs` (crate-level only)
- `packages/tddy-integration-tests/tests/common/mod.rs`
- `packages/tddy-integration-tests/tests/session_chain_acceptance.rs`
- `packages/tddy-integration-tests/tests/stack_child_linking_acceptance.rs`
- `packages/tddy-integration-tests/tests/worktree_acceptance.rs`
- `packages/tddy-projects/src/project_storage.rs`
- `packages/tddy-projects/tests/project_default_branch_resolution_acceptance.rs`
- `packages/tddy-session-lifecycle/src/connection_service/jail_relaunch_unit_tests.rs` (own calls only)
- `packages/tddy-session-lifecycle/src/connection_service/stack_child_spawn_agent_tests.rs` (own calls only)
- `packages/tddy-session-lifecycle/src/connection_service/stack_child_spawn_tests.rs` (own calls only)
- `packages/tddy-session-lifecycle/src/connection_service/workspace_sandbox_roster_dispatch_unit_tests.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/agent_registry_support/mod.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/agent_terminal_recording_launch_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/antigravity_managed_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/antigravity_orchestrator_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/claude_cli_from_spec_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/claude_cli_fullscreen_renderer.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/claude_cli_permission_mode_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/claude_cli_session_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/claude_cli_tmux_reattach_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/claude_jail_support/mod.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/cli_harness_support/mod.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/cli_harness_tmux_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/context_rpc_session_scope_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/cursor_cli_resume_chat_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/cursor_cli_session_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/cursor_cli_support/mod.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/harness_clis_support/mod.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/host_without_integrations.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/list_sessions_managed_codebase_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/managed_codebase_workflow_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/project_home_support/mod.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/sandbox_behavior_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/sandbox_shell_tab_jail_linux.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/sandboxed_claude_cli_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/sandboxed_cli_harness_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/sandboxed_codebase_lifecycle_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/sandboxed_codebase_placement_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/sandboxed_cursor_cli_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/sandboxed_session_lifecycle_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/session_attach_staging_scope_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/session_branch_conflict_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/session_list_starts_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/session_room_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/session_start_deadline_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/session_sync_livekit_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/ssh_exec_start_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/staging_rpc_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/start_cancel_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/start_phase_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/start_task_log_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/target_git_key_session_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/tmux_agent_support/mod.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/unified_worktree_base_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/workspace_seed_admission_integration.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/workspace_session_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/workspace_session_deletion_acceptance.rs` (own calls only)
- `packages/tddy-session-lifecycle/tests/workspace_session_start_acceptance.rs` (own calls only)
- `packages/tddy-session-worktree/src/session_chain.rs` (own calls only)
- `packages/tddy-session-worktree/src/worktree.rs` (own calls only)
- `packages/tddy-session-worktree/tests/chain_base_off_worker.rs` (own calls only)
- `packages/tddy-session-worktree/tests/remote_branch_ref_acceptance.rs` (own calls only)
- `packages/tddy-session-worktree/tests/resume_selected_branch_acceptance.rs` (own calls only)
- `packages/tddy-session-worktree/tests/reused_worktree_ownership.rs` (own calls only)
- `packages/tddy-session-worktree/tests/unfetched_branch_start.rs` (own calls only)
- `packages/tddy-session-worktree/tests/unified_chain_base_resolution.rs` (own calls only)
- `packages/tddy-session-worktree/tests/worktree_prefers_existing_for_branch.rs` (own calls only)
- `packages/tddy-session-worktree/tests/worktree_resume_reuse.rs` (own calls only)
- `packages/tddy-spawn/tests/clone_progress_acceptance.rs` (crate-level only)
- `packages/tddy-spawn/tests/worker_concurrency_acceptance.rs` (crate-level only)
- `packages/tddy-telegram-control/tests/session_chaining_phase2_unit.rs`
- `packages/tddy-telegram-control/tests/telegram_branch_conflict_acceptance.rs`
- `packages/tddy-telegram-control/tests/telegram_session_control_integration.rs`
- `packages/tddy-telegram-control/tests/telegram_start_agent_from_spec.rs`
- `packages/tddy-telegram-control/tests/telegram_start_claude_acceptance.rs`
- `packages/tddy-telegram-control/tests/telegram_start_cursor_acceptance.rs`
- `packages/tddy-work-queue/tests/bounded_queue_fetch.rs` (own calls only)
- `packages/tddy-work-queue/tests/chain_health_reads_acceptance.rs` (own calls only)
- `packages/tddy-work-queue/tests/commit_flow_acceptance.rs` (own calls only)
- `packages/tddy-workflow-recipes/tests/bugfix_reproduce_worktree.rs` (own calls only)
- `packages/tddy-workflow-recipes/tests/merge_pr_skeleton_unit.rs` (own calls only)
- `packages/tddy-worktree-service/src/session_git_ops.rs` (own calls only)
- `packages/tddy-worktree-service/tests/base_freshness_acceptance.rs` (own calls only)
- `packages/tddy-worktree-service/tests/cut_base_acceptance.rs` (own calls only)
- `packages/tddy-worktree-service/tests/remote_git_livekit_acceptance.rs` (own calls only)
- `packages/tddy-worktree-service/tests/target_session_support/mod.rs` (own calls only)
- `packages/tddy-worktree-service/tests/worktree_key_gate_acceptance.rs` (own calls only)
- `packages/tddy-worktree-service/tests/worktree_loss.rs` (own calls only)
- `packages/tddy-worktree-service/tests/worktree_sync_acceptance.rs` (own calls only)
- `packages/tddy-worktree-service/tests/worktrees_rpc.rs` (own calls only)
