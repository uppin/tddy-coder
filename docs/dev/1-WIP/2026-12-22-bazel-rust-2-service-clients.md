# Changeset: Bazel for the Rust crates, streak 2 — build github, discovery, work-queue and the other service-client crates with Bazel

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — thirteen crates in three dependency layers, the first wave on top of tddy-service
**Snapshot mode:** full
**PR**: [#1310](https://github.com/uppin/tddy-coder/pull/1310) · **Branch**: `feature/bazel-rust-2/service-clients` · **Title**: `build(bazel): build github, discovery, work-queue and the other service-client crates with Bazel (#bazel-rust-2 7/19)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-2-service-clients-initial-discovery.md`](./2026-12-22-bazel-rust-2-service-clients-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-protobuf-codegen-build-scripts.md`](../todo/2026-12-22-bazel-protobuf-codegen-build-scripts.md) — 🔶 partly: this node closes (13 rows); the record stays for the rest
- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — informs, not resolved; nobody deletes it
- Code issues in this node's crates — **unrelated**: code-shape findings; this node adds Bazel files and changes Rust only where Bazel needs it. None is claimed by an open PR.

## Affected packages

- [`tddy-accounts`](../../../packages/tddy-accounts/)
- [`tddy-build-docker`](../../../packages/tddy-build-docker/)
- [`tddy-build-rust`](../../../packages/tddy-build-rust/)
- [`tddy-build-typescript`](../../../packages/tddy-build-typescript/)
- [`tddy-github`](../../../packages/tddy-github/)
- [`tddy-projects`](../../../packages/tddy-projects/)
- [`tddy-remote-git-repo`](../../../packages/tddy-remote-git-repo/)
- [`tddy-session-sync`](../../../packages/tddy-session-sync/)
- [`tddy-tui-testkit`](../../../packages/tddy-tui-testkit/)
- [`tddy-github-inbox`](../../../packages/tddy-github-inbox/)
- [`tddy-session-tool-client`](../../../packages/tddy-session-tool-client/)
- [`tddy-discovery`](../../../packages/tddy-discovery/)
- [`tddy-work-queue`](../../../packages/tddy-work-queue/)
- Bazel layer: `bazel/acceptance/service-clients.txt`, root `BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-service-clients.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-service-clients.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

The thirteen crates whose only off-Bazel dependency was `tddy-service` or each other: layer 2 (`accounts`, `build-docker`, `build-rust`, `build-typescript`, `github`, `projects`, `remote-git-repo`, `session-sync`, `tui-testkit`), layer 3 (`github-inbox`, `session-tool-client`), layer 4 (`discovery`, `work-queue`).

Streak `#bazel-rust-2` continues `#bazel-rust` (PRs #1292–#1304): it moves the crates that wait on `tddy-service` onto Bazel, wave by wave up the `cargo metadata` graph, and burns down the tests streak 1 excluded, one cause per PR. LiveKit/webrtc and Tauri are left to a later streak (`docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`, written by n19).

## Responsibility

- `packages/tddy-accounts/BUILD.bazel`
- `packages/tddy-build-docker/BUILD.bazel`
- `packages/tddy-build-rust/BUILD.bazel`
- `packages/tddy-build-typescript/BUILD.bazel`
- `packages/tddy-github/BUILD.bazel`
- `packages/tddy-projects/BUILD.bazel`
- `packages/tddy-remote-git-repo/BUILD.bazel`
- `packages/tddy-session-sync/BUILD.bazel`
- `packages/tddy-tui-testkit/BUILD.bazel`
- `packages/tddy-github-inbox/BUILD.bazel`
- `packages/tddy-session-tool-client/BUILD.bazel`
- `packages/tddy-discovery/BUILD.bazel`
- `packages/tddy-work-queue/BUILD.bazel`
- `bazel/acceptance/service-clients.txt` — this node's acceptance list
- one TODO per crate with excluded tests (`docs/dev/todo/2026-12-22-bazel-tests-<crate>.md`)
- its crates' entries in `//:cargo-files-off-bazel` (removed) and in the satellite tests' `test_data` (added) — n1's rule
- the rows of its crates in the cause TODOs (`2026-12-22-bazel-*.md`)

## Boundaries

- No `BUILD.bazel` for a crate outside this node, and no change to another node's `BUILD.bazel` beyond re-enabling a test that this node's crates unblock (lesson 38)
- Macro changes only for the options listed under Responsibility, each its own commit with defaults that keep existing callers unchanged
- No Rust change except a path lookup Bazel really needs (`CARGO_MANIFEST_DIR`, `include_str!`) or what Responsibility names, each kept cargo-green with a cargo test
- No CI job; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test` or `./dev`
- No test that runs git, a workspace binary, a sandbox or docker unless it passes as is — the mechanisms are `#bazel-rust-2` n4 (binaries), n3–n16 (stub git) and n5 (processes), in other units; such tests are `excluded` with a TODO naming the node that closes them

## Placement

**Streak:** `#bazel-rust-2` — n7 of 19
**Unit:** stack `sibling-sources` — position 3 of 10 (n1 · n2 · **n7** · n9 · n10 · n12 · n14 · n17 · n18 · n19)
**Base:** `feature/bazel-rust-2/codegen` (n2)
**Snapshot mode:** full — Bazel and Rust paths; `scripts/ci-web-only.ts` classifies them `full`, the worktree builds Rust normally
**Why stacked:** n2 — its crates depend on these targets (a behaviour need: they must build first); n1 — its crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data`

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n2 (#1307)` codegen (`feature/bazel-rust-2/codegen`) | Bazel targets for `tddy-supervisor`, `tddy-build`, `tddy-service`; macro: `build_deps`; `build_script_srcs` | its crates depend on these targets (a behaviour need: they must build first) | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |
| `n1 (#1306)` sibling-sources (`feature/bazel-rust-2/sibling-sources`) | `<name>-cargo-files` per crate, `//:cargo-files-off-bazel`, the satellite tests' `test_data` | its crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data` | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/service-clients.txt`, the acceptance list below
- the TODO of every crate whose tests the list marks `excluded`, so the runner's `excluded` check passes and the only failure is the missing targets
- Red reason: the listed packages have no `BUILD.bazel`, so every label is unknown (`no such package`). `/green` adds the Bazel files in this same PR until the list passes.

## Green wave

**Wave:** 2 of 7
**Greenable independently:** once n2 (#1307) is green: `bazel build` of this node's targets needs theirs (a behaviour need, not only a surface)
**Concurrent with:** n8
**Blocks:** n9, n10

The streak's dependency edges (`⇐` behaviour need, `←` surface only):

    n1 sibling-sources: —
    n2 codegen: ← n1 (surface)
    n3 git-seam: —
    n4 test-bins: —
    n5 process-tests: —
    n6 serde-order: —
    n7 service-clients: ⇐ n2  ← n1 (surface)
    n8 git-stub-local: ⇐ n3
    n9 daemon-kernel: ⇐ n7  ← n1 (surface)
    n10 workflow-recipes: ⇐ n7  ← n1, n2 (surface)
    n11 git-stub-remotes: ⇐ n8
    n12 sandbox-runner: ⇐ n9  ← n1 (surface)
    n13 git-stub-diff: ⇐ n11
    n14 vm-libs: ⇐ n12, n9, n2  ← n1 (surface)
    n15 restructuring-tests: ⇐ n4, n13
    n16 git-stub-merge: ⇐ n13  ← n8 (surface)
    n17 session-crates: ⇐ n14, n10, n12  ← n1 (surface)
    n18 agent-launch: ⇐ n17  ← n1 (surface)
    n19 zed-cmake: ⇐ n17, n12, n9, n2  ← n1 (surface)

Stacks: `sibling-sources` n1 · n2 · n7 · n9 · n10 · n12 · n14 · n17 · n18 · n19 — waves 1 1 2 3 3 4 5 6 7 7; `git-seam` n3 · n4 · n8 · n11 · n13 · n15 · n16 — waves 1 1 2 3 4 5 5; standalone n5, n6. Streak order = the waves concatenated, blockers first (transitive dependents in brackets) — wave 1: n1 (9), n2 (8), n3 (5), n4 (1), n5 (0), n6 (0); wave 2: n7 (7), n8 (4); wave 3: n9 (5), n10 (3), n11 (3, after n10: its earliest dependency is later); wave 4: n12 (4), n13 (2); wave 5: n14 (3), n15 (0), n16 (0, after n15 for the same reason); wave 6: n17 (2); wave 7: n18 (0), n19 (0). The zed node is last, as the brief asked; the git stack ends on its last stub node, after which no test runs real git.
Flattening: n4 above n3, n8 above n4, n10 above n9, n12 above n10, n16 above n15, n19 above n18 only because a stack is a line — each pair could be greened in parallel.

## Scope

- [ ] Bazel targets for `tddy-accounts`, `tddy-build-docker`, `tddy-build-rust`, `tddy-build-typescript`, `tddy-github`, `tddy-projects`, `tddy-remote-git-repo`, `tddy-session-sync`, `tddy-tui-testkit`, `tddy-github-inbox`, `tddy-session-tool-client`, `tddy-discovery`, `tddy-work-queue` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/service-clients.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier list regressed)
- [ ] Every excluded test recorded in its crate's TODO with the reason it failed when run
- [ ] Lessons recorded in the `migration-to-bazel` skill
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

After n2: Bazel builds and tests every crate of the earlier nodes. This node's crates have no `BUILD.bazel`; they are in `//:cargo-files-off-bazel`.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/service-clients.txt` passes (and `--all`): every crate below builds under Bazel, every planned test target is green, every excluded test is recorded in a TODO with the cause it failed for.

### Delta

| Crate | Targets | In-crate tests | `tests/*.rs` | Features (cargo-resolved) | Workspace deps (normal · build) | Build script |
|---|---|---|---|---|---|---|
| [`tddy-accounts`](../../../packages/tddy-accounts/) | lib | 43 | 14 | — | `tddy-credential-sync`, `tddy-credentials`, `tddy-rpc`, `tddy-service`, `tddy-ssh-key` | — |
| [`tddy-build-docker`](../../../packages/tddy-build-docker/) | lib | 3 | 1 | — | `tddy-build` | — |
| [`tddy-build-rust`](../../../packages/tddy-build-rust/) | lib | 7 | 1 | — | `tddy-build` | — |
| [`tddy-build-typescript`](../../../packages/tddy-build-typescript/) | lib | 3 | 1 | — | `tddy-build` | — |
| [`tddy-github`](../../../packages/tddy-github/) | lib | 75 | 13 | — | `tddy-core`, `tddy-credentials`, `tddy-fs`, `tddy-rpc`, `tddy-service` | — |
| [`tddy-projects`](../../../packages/tddy-projects/) | lib | 19 | 11 | — | `tddy-core`, `tddy-fs`, `tddy-rpc`, `tddy-service` | — |
| [`tddy-remote-git-repo`](../../../packages/tddy-remote-git-repo/) | lib | 0 | 3 | — | `tddy-room-client`, `tddy-service` | — |
| [`tddy-session-sync`](../../../packages/tddy-session-sync/) | lib | 0 | 6 | — | `tddy-fs`, `tddy-room-client`, `tddy-rpc`, `tddy-service`, `tddy-workflow` | — |
| [`tddy-tui-testkit`](../../../packages/tddy-tui-testkit/) | lib | 0 | 1 | — | `tddy-service` | — |
| [`tddy-github-inbox`](../../../packages/tddy-github-inbox/) | lib | 0 | 2 | — | `tddy-github` | — |
| [`tddy-session-tool-client`](../../../packages/tddy-session-tool-client/) | lib | 16 | 10 | — | `tddy-core`, `tddy-github`, `tddy-room-client`, `tddy-rpc`, `tddy-sandbox`, `tddy-service`, `tddy-stdio` | — |
| [`tddy-discovery`](../../../packages/tddy-discovery/) | lib | 97 | 39 | — | `tddy-agent-backend`, `tddy-core`, `tddy-fs`, `tddy-rpc`, `tddy-service`, `tddy-session-tool-client`, `tddy-subagent-worktree` | — |
| [`tddy-work-queue`](../../../packages/tddy-work-queue/) | lib | 45 | 23 | — | `tddy-core`, `tddy-fs`, `tddy-git`, `tddy-github`, `tddy-github-inbox`, `tddy-rpc`, `tddy-service`, `tddy-session-worktree`, `tddy-workflow` | — |

## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `feature/bazel-rust-2/codegen` (`/pr-stack-rebase`) and check the predecessor is green there: `scripts/bazel-acceptance.sh bazel/acceptance/codegen.txt`. Then run this node's list: every label is unknown (`no such package`) — the red the contract promised.
2. [ ] Write one `packages/<crate>/BUILD.bazel` per crate (`tddy_rust_crate`): workspace deps by label from the Delta table, `crate_features` from `cargo metadata`'s resolve graph (lesson 15; a self dev-dependency with features counts, lesson 20), `bins` / `alias` for binaries (lessons 25, 28), `unit_tests = False` where the Delta table says so (lesson 29). Order: dependencies first, `tddy-accounts` → `tddy-build-docker` → `tddy-build-rust` → `tddy-build-typescript` → `tddy-github` → `tddy-projects` → `tddy-remote-git-repo` → `tddy-session-sync` → `tddy-tui-testkit` → `tddy-github-inbox` → `tddy-session-tool-client` → `tddy-discovery` → `tddy-work-queue`.
3. [ ] Take every planned `excluded_tests` entry out, run the list once, and put back only the files that fail (lesson 34); tell a sandbox cause from a build cause with `--spawn_strategy=local` (lesson 31). An in-crate test that needs a host tool is skipped by full name (`unit_test_skips`, lesson 24). Rewrite each crate's TODO to the final set and its real causes.
4. [ ] A third-party build script that fails: a `crate.annotation` in `MODULE.bazel` only after it actually failed (lesson 19); more than an annotation → exclude the crate, write its TODO and tell the orchestrator at once (skill rule).
5. [ ] Diff `bazel query 'kind(rust_test, //packages/<crate>:all)'` against the list's `test` lines for every crate, and add the zero-test `-unit` targets the screen missed (lessons 27, 28).
6. [ ] Negative control on one crate with an `fs_port.rs` guard: plant `std::fs::read("x")` in its `src/lib.rs`, run `test-fs_port`, expect a failure naming the line, restore (lesson 13).
7. [ ] n1's rule: these crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data` (`packages/tddy-daemon-extensions/BUILD.bazel`); `test //packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green.
8. [ ] Re-enable what these crates unblock (lesson 38): `grep -rn 'excluded crate tddy-accounts\|excluded crate tddy-build-docker\|excluded crate tddy-build-rust …' docs/dev/todo` (every crate of this node), and `unit_tests = False` crates whose blocker is now on Bazel; move each back and add it to this node's list.
9. [ ] `scripts/bazel-acceptance.sh bazel/acceptance/service-clients.txt`, then `scripts/bazel-acceptance.sh --all`.
10. [ ] Update the cause TODOs (`2026-12-22-bazel-protobuf-codegen-build-scripts.md` and the others naming these crates): drop the rows of the crates now on Bazel; a record with no row left is ✅ RESOLVED HERE.
11. [ ] Record every lesson in the skill (§ Lessons learned, newest last, with this PR's number); the guide's *What is not on Bazel* and `docs/ft/build/bazel.md`'s status line are updated at wrap.
12. [ ] Commit, push (`git push origin HEAD`); CI's cargo run is the proof nothing in cargo broke.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. The acceptance is that the crates' **existing** tests run, unchanged, under Bazel; a Rust change (where Responsibility allows one) carries its own cargo test.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build and the tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier list; CI's cargo run proves the Bazel files broke nothing in the cargo build.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/service-clients.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-22):** `scripts/bazel-acceptance.sh bazel/acceptance/service-clients.txt` exits 1: every label of the 13 packages without a `BUILD.bazel` is `no such package`; the runner's `excluded` check passes against the crates' TODO files (9 written or extended), so the missing targets are the only failure.

`bazel/acceptance/service-clients.txt`:

```
# build(bazel): build github, discovery, work-queue and the other service-client crates with Bazel (#bazel-rust-2 7/19)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/service-clients.txt
build //packages/tddy-accounts:tddy-accounts
test  //packages/tddy-accounts:tddy-accounts-unit
test  //packages/tddy-accounts:test-account_link_attempt_lifetime
test  //packages/tddy-accounts:test-account_link_poll_pacing
test  //packages/tddy-accounts:test-account_linking_acceptance
test  //packages/tddy-accounts:test-account_linking_unit
test  //packages/tddy-accounts:test-account_resolution_acceptance
test  //packages/tddy-accounts:test-accounts_service_acceptance
test  //packages/tddy-accounts:test-acting_identity_unit
test  //packages/tddy-accounts:test-acting_token_unit
test  //packages/tddy-accounts:test-coder_account_acceptance
test  //packages/tddy-accounts:test-local_gh_unit
test  //packages/tddy-accounts:test-project_resolved_identity_acceptance
test  //packages/tddy-accounts:test-provider_account_defaults_acceptance
test  //packages/tddy-accounts:test-provider_accounts_acceptance
test  //packages/tddy-accounts:test-provider_routes_acceptance
build //packages/tddy-build-docker:tddy-build-docker
test  //packages/tddy-build-docker:tddy-build-docker-unit
excluded packages/tddy-build-docker/tests/example_images.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-build-docker.md
build //packages/tddy-build-rust:tddy-build-rust
test  //packages/tddy-build-rust:tddy-build-rust-unit
excluded packages/tddy-build-rust/tests/example_workspace.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-build-rust.md
build //packages/tddy-build-typescript:tddy-build-typescript
test  //packages/tddy-build-typescript:tddy-build-typescript-unit
excluded packages/tddy-build-typescript/tests/example_monorepo.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-build-typescript.md
build //packages/tddy-github:tddy-github
test  //packages/tddy-github:tddy-github-unit
test  //packages/tddy-github:test-conditional_read_over_http
test  //packages/tddy-github:test-fs_port
test  //packages/tddy-github:test-github_credential_rejection_status_acceptance
test  //packages/tddy-github:test-github_pr_acceptance
test  //packages/tddy-github:test-github_qualified_head_acceptance
test  //packages/tddy-github:test-github_stack_read
test  //packages/tddy-github:test-github_token_retention_acceptance
test  //packages/tddy-github:test-pr_status_view_acceptance
test  //packages/tddy-github:test-real_provider_over_http
test  //packages/tddy-github:test-trunk_feed
test  //packages/tddy-github:test-user_api_over_http
excluded packages/tddy-github/tests/gh_stack_membership.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-github.md
excluded packages/tddy-github/tests/git_plumbing_shape.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-github.md
build //packages/tddy-projects:tddy-projects
test  //packages/tddy-projects:tddy-projects-unit
test  //packages/tddy-projects:test-fs_port
test  //packages/tddy-projects:test-project_accounts_storage
test  //packages/tddy-projects:test-project_home_session_storage
test  //packages/tddy-projects:test-project_local_gh_storage
test  //packages/tddy-projects:test-project_orchestrator_defaults_setter
test  //packages/tddy-projects:test-project_orchestrator_defaults_storage
test  //packages/tddy-projects:test-project_provision_from_facilitator
test  //packages/tddy-projects:test-project_soft_delete_storage
test  //packages/tddy-projects:test-project_storage_add_or_get
excluded packages/tddy-projects/tests/project_default_branch_resolution_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-projects.md
excluded packages/tddy-projects/tests/remote_git_repo_resolution.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-projects.md
build //packages/tddy-remote-git-repo:tddy-remote-git-repo
test  //packages/tddy-remote-git-repo:tddy-remote-git-repo-unit
test  //packages/tddy-remote-git-repo:test-credentials_acceptance
test  //packages/tddy-remote-git-repo:test-relay_over_room
test  //packages/tddy-remote-git-repo:test-ssh_argv_acceptance
build //packages/tddy-session-sync:tddy-session-sync
test  //packages/tddy-session-sync:tddy-session-sync-unit
test  //packages/tddy-session-sync:test-attach_acceptance
test  //packages/tddy-session-sync:test-attach_room_join
test  //packages/tddy-session-sync:test-credentials_acceptance
test  //packages/tddy-session-sync:test-fs_port
excluded packages/tddy-session-sync/tests/mirror_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-sync.md
excluded packages/tddy-session-sync/tests/sync_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-sync.md
build //packages/tddy-tui-testkit:tddy-tui-testkit
test  //packages/tddy-tui-testkit:tddy-tui-testkit-unit
excluded packages/tddy-tui-testkit/tests/virtual_tui.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-tui-testkit.md
build //packages/tddy-github-inbox:tddy-github-inbox
test  //packages/tddy-github-inbox:tddy-github-inbox-unit
test  //packages/tddy-github-inbox:test-inbox_feed_acceptance
test  //packages/tddy-github-inbox:test-stack_rows_acceptance
build //packages/tddy-session-tool-client:tddy-session-tool-client
test  //packages/tddy-session-tool-client:tddy-session-tool-client-unit
test  //packages/tddy-session-tool-client:test-approval_request_is_not_cut_at_the_remote_block_cap
test  //packages/tddy-session-tool-client:test-conversation_reply_protobuf_acceptance
test  //packages/tddy-session-tool-client:test-daemon_http_rpc_acceptance
test  //packages/tddy-session-tool-client:test-execute_tool_protobuf_acceptance
test  //packages/tddy-session-tool-client:test-list_exec_tools_protobuf_acceptance
test  //packages/tddy-session-tool-client:test-room_transport_cache
test  //packages/tddy-session-tool-client:test-session_token_file
test  //packages/tddy-session-tool-client:test-session_token_renewal_acceptance
test  //packages/tddy-session-tool-client:test-wait_project_notifications_clamp
test  //packages/tddy-session-tool-client:test-wait_session_watch_events_clamp
build //packages/tddy-discovery:tddy-discovery
test  //packages/tddy-discovery:tddy-discovery-unit
test  //packages/tddy-discovery:test-agent_def_red
test  //packages/tddy-discovery:test-caller_sync_acceptance
test  //packages/tddy-discovery:test-fs_port
test  //packages/tddy-discovery:test-grep_context_local_acceptance
test  //packages/tddy-discovery:test-harness_profile_def
test  //packages/tddy-discovery:test-model_loop_permission_answer_acceptance
test  //packages/tddy-discovery:test-permission_outcome_json_acceptance
test  //packages/tddy-discovery:test-provider_queue
test  //packages/tddy-discovery:test-read_output_cap_red
test  //packages/tddy-discovery:test-read_window_red
test  //packages/tddy-discovery:test-repeated_tool_calls
test  //packages/tddy-discovery:test-resume_replacement_acceptance
test  //packages/tddy-discovery:test-rewind_resets_worktree_acceptance
test  //packages/tddy-discovery:test-specialized_agent_warmup_acceptance
test  //packages/tddy-discovery:test-specialized_subagent_red
test  //packages/tddy-discovery:test-subagent_context_exhaustion_red
test  //packages/tddy-discovery:test-subagent_generation_cap
test  //packages/tddy-discovery:test-subagent_loop_red
test  //packages/tddy-discovery:test-subagent_message_ids_red
test  //packages/tddy-discovery:test-subagent_provider_admission
test  //packages/tddy-discovery:test-subagent_provider_queue_visibility
test  //packages/tddy-discovery:test-subagent_replaced_tools_acceptance
test  //packages/tddy-discovery:test-subagent_resume_red
test  //packages/tddy-discovery:test-subagent_runtime_answer_bypass_acceptance
test  //packages/tddy-discovery:test-subagent_search_result_cap
test  //packages/tddy-discovery:test-subagent_session_red
test  //packages/tddy-discovery:test-subagent_system_prompt_override
test  //packages/tddy-discovery:test-subagent_tool_argument_validation
test  //packages/tddy-discovery:test-subagent_tool_call_arguments
test  //packages/tddy-discovery:test-subagent_tool_exec_catalog_red
test  //packages/tddy-discovery:test-subagent_tool_outage_red
test  //packages/tddy-discovery:test-subagent_turn_budget_red
test  //packages/tddy-discovery:test-subagent_usage_red
test  //packages/tddy-discovery:test-subagent_write_tools_red
test  //packages/tddy-discovery:test-tool_result_summary_acceptance
test  //packages/tddy-discovery:test-worktree_change_summary_acceptance
test  //packages/tddy-discovery:test-yield_conditions_acceptance
excluded packages/tddy-discovery/tests/codebase_access_red.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-discovery.md
excluded packages/tddy-discovery/tests/no_builtin_agents_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-discovery.md
build //packages/tddy-work-queue:tddy-work-queue
test  //packages/tddy-work-queue:tddy-work-queue-unit
test  //packages/tddy-work-queue:test-chain_health_unit
test  //packages/tddy-work-queue:test-fs_port
test  //packages/tddy-work-queue:test-group_rollup_through_inbox_acceptance
test  //packages/tddy-work-queue:test-group_rollup_unit
test  //packages/tddy-work-queue:test-group_rules_unit
test  //packages/tddy-work-queue:test-group_session_unit
test  //packages/tddy-work-queue:test-group_stack_change_unit
test  //packages/tddy-work-queue:test-inbox_reads_acceptance
test  //packages/tddy-work-queue:test-item_links_unit
test  //packages/tddy-work-queue:test-land_propagate_engine_acceptance
test  //packages/tddy-work-queue:test-lifecycle_status_unit
test  //packages/tddy-work-queue:test-lineage_through_inbox_acceptance
test  //packages/tddy-work-queue:test-lineage_unit
test  //packages/tddy-work-queue:test-schedule_ops_unit
test  //packages/tddy-work-queue:test-schedule_runner_acceptance
test  //packages/tddy-work-queue:test-schedule_unit
test  //packages/tddy-work-queue:test-waves_unit
test  //packages/tddy-work-queue:test-work_item_annotations_unit
test  //packages/tddy-work-queue:test-work_item_files_unit
test  //packages/tddy-work-queue:test-work_item_groups_unit
excluded packages/tddy-work-queue/tests/bounded_queue_fetch.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-work-queue.md
excluded packages/tddy-work-queue/tests/chain_health_reads_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-work-queue.md
excluded packages/tddy-work-queue/tests/commit_flow_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-work-queue.md
```

### Excluded tests

| Test | Why it is left out (grep screen) | TODO |
|---|---|---|
| `packages/tddy-build-docker/tests/example_images.rs` | spawns a child process; needs docker | `docs/dev/todo/2026-12-22-bazel-tests-tddy-build-docker.md` |
| `packages/tddy-build-rust/tests/example_workspace.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-build-rust.md` |
| `packages/tddy-build-typescript/tests/example_monorepo.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-build-typescript.md` |
| `packages/tddy-github/tests/gh_stack_membership.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-github.md` |
| `packages/tddy-github/tests/git_plumbing_shape.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-github.md` |
| `packages/tddy-projects/tests/project_default_branch_resolution_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-projects.md` |
| `packages/tddy-projects/tests/remote_git_repo_resolution.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-projects.md` |
| `packages/tddy-session-sync/tests/mirror_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-sync.md` |
| `packages/tddy-session-sync/tests/sync_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-sync.md` |
| `packages/tddy-tui-testkit/tests/virtual_tui.rs` | uses excluded crate tddy-workflow-recipes | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tui-testkit.md` |
| `packages/tddy-discovery/tests/codebase_access_red.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-discovery.md` |
| `packages/tddy-discovery/tests/no_builtin_agents_acceptance.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-discovery.md` |
| `packages/tddy-work-queue/tests/bounded_queue_fetch.rs` | spawns a child process; runs git; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-work-queue.md` |
| `packages/tddy-work-queue/tests/chain_health_reads_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-work-queue.md` |
| `packages/tddy-work-queue/tests/commit_flow_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-work-queue.md` |

## Decisions & trade-offs

- **Operator goal (2026-12-22):** all Rust code under Bazel eventually; every exclusion is backlog. Keep each change minimal: a Bazel layer plus deps nix would normally provide; restructure code only where Bazel needs it.
- **Rules carried from `#bazel-rust`:** no Bazel PR check, CI stays nix + cargo; Bazel runs on this host only; shared `--disk_cache`; never `CARGO_INCREMENTAL=0`, never `--no-verify`.
- **AFK mandate (orchestrator, 2026-12-22):** design forks take the recommended option and record it here; 6e (acceptance-list review) self-approved against these rules.
- **Acceptance = a label list.** `bazel/acceptance/<node>.txt` is the node's failing test; `scripts/bazel-acceptance.sh` checks it and `--all` re-checks every earlier list.
- **Exclusions are a grep screen until run** (lesson 34): the implementer runs every planned exclusion once and keeps only what fails.
- **Git across the two stacks (D1, 2026-12-22):** the stub nodes (n3 · n8 · n11 · n13 · n16) are in the `git-seam` stack, not this one, so a test of a crate moved here that runs git is `excluded` with a TODO naming the stub node it needs, as planned. Whichever of this node and the git-stack node lands second reconciles: it adds `//packages/tddy-git-exec` to the moved crate's `deps` (n3), lets the macro's `git_stub` default (n8) apply, and drops each `excluded` line whose test now passes on the stub or behind its `host_git_until` marker.

## Technical debt & production readiness

_Populated during development._

## Refactoring needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation results

### /validate-changes
### /validate-tests
### /validate-prod-ready
### /analyze-clean-code

## TODO

- [x] Record initial discovery (`2026-12-22-bazel-rust-2-service-clients-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (self-approved under the AFK mandate, orchestrator 2026-12-22)
- [x] TDD Red — write failing unit/integration tests (n/a: a Bazel-layer node; its acceptance list is its red)
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' Bazel lists and cargo tests (`./test -p {package}` where Rust changed) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt` where Rust changed)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
