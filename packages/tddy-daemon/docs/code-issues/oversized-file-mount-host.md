# oversized-file: mount_host.rs

**Location:** `packages/tddy-daemon/src/runtime/mount_host.rs`
**Category:** oversized-file
**Detected:** 2026-12-09 — `/pr-wrap` step 3.5 file-length gate over PR #1187 (`#key-unlock` 1/7);
measured to the first `#[cfg(test)]`
**Metrics:** **584 production lines** (2026-12-29, #1545) · budget 500 · 1.17× over
**Restructure:** not designed — the runtime mount's per-subsystem `bind_*`/`build_*` helpers are the
obvious seams; the daemon is wiring-only by its AGENTS.md, so the split is a mechanical one
**Status:** Open — regressed 2026-12-28 (553 → 556 → 558 → 569, still over budget); split deferred by the operator, 2026-12-19 (PR #1253 wrap), and again 2026-12-28 (PR #1463 wrap: open `#flat-api`/`#flat-ports` nodes share the file); **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-09 | 513 → 511 | #1187: `bind_askpass` reduced to the synchronous `askpass_prompt_asker` (the loopback listener is gone) |
| 2026-12-10 | 511 → 508 | #1193 (`#key-unlock` 5/7): improved by 3 — the askpass endpoint and the daemon git's key gate are built once by the new `runtime/mount_host/git_key_gate.rs` submodule (the `askpass_prompt_asker` method deleted, the gate beside it); `open_served` carries both on `Served`. Still over budget; the split stays deferred |
| 2026-12-11 | 527 → 533 | #1197 (`#hard-stop` 4/5): +6 — the freeze-watchdog `(host, config)` tuple mounted on `RuntimeTasks`. File already over budget (other merges since #1193); the split stays deferred |
| 2026-12-14 | 533 → 534 | #1238 (`#host-launch` 4/5): +1 — the `.with_remote_hook_followers(...)` wiring line on the served build. Touched, not closed |
| 2026-12-19 | 534 → 536 | #1251 (`#supervised-rpi5` 3/5): +2 — the `ssh_agent::set_user_runner(...)` wiring lines on the `BackendUserRunner` build. Touched, not closed |
| 2026-12-19 | 536 → 539 | #1252 (`#supervised-rpi5` 4/5): +3 — the `service_util::set_spawn_backend(...)` wiring lines. Touched, not closed |
| 2026-12-19 | 539 → 543 | #1253 (`#supervised-rpi5` 5/5): +4 — the `SpawnBackendChoice` wiring into `CliSessionManager` / `HostCodingAgents`. Touched, not closed; the split stays deferred by operator decision (2026-12-19, PR #1253 wrap) |
| 2026-12-21 | 543 → 548 (+5) | #1274 (`#vault-prompt` 3/5): the vaults + shared throttle wiring on the served build, so the start's vault gate reads them. Planned scope; the split stays deferred by the 2026-12-19 operator decision |
| 2026-12-26 | 552 → 553 | **worse** by 1: `#flat-deps` 7/15 (#1377) passes the git program in (`git: &GitProgram` or a resolver; signature growth, no concern moved in). Not split: [2026-12-25-git-program-threading-grew-oversized-files.md](../../../../docs/dev/todo/2026-12-25-git-program-threading-grew-oversized-files.md) |
| 2026-12-26 | 555 | **worse** by 2 (553 → 555): `#flat-deps` 10/15 (#1380), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 558 | **worse** by 3 (555 → 558): `#flat-deps` 12/15 (#1382), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 553 | **better** by 5 (558 → 553): `#flat-deps` 13/15 (#1383) moved the user-scoped host readers to `runtime/mount_host/host_readers.rs`. Still over budget; stays open |
| 2026-12-28 | 553 | **unchanged** (553): touched by #1471 (`#flat-ports` 1/16) — the LSP executor wiring line now hands the registry over as `Arc<dyn tddy_task::Tasks>` — not grown. Still over budget; stays open |
| 2026-12-28 | 553 → 556 (+3) | #1463 (`#flat-api` 8/9): +3 — the `SettlingGitKeyGate` re-export (moved in from `tddy-daemon-rpc`) and the comment naming why it lives here. Not split: open `#flat-api`/`#flat-ports` nodes (`fs-entry-points`, `build-engine-port`, `discovery-ports`, `kernel-users`, `task-jobs`, `task-port`) also touch this file, so a rename here would cascade into every one of their diffs; the split stays deferred |
| 2026-12-28 | 556 → 558 | **worse** by 2: #1481 (`#flat-ports` 10/16) — the wiring builds `OsUserDirs` and the daemon's routing id and hands them to `mount_app_debug`'s sources and the host build. Not split: stacked #1488 (kernel-peers) shares the file; deferred to the stack sweep |
| 2026-12-28 | 558 → 569 | **worse** by 11 in #1484 (`#flat-ports 12/16`): the wiring hands the lsp executor and the BSP service the injected build engine (two `TddyBuildEngine::plain` constructions, each with its task-registry factory). Split deferred, see the PR |

| 2026-12-28 | 559 | **worse** by 6 (553 → 559): `#flat-ports` 14/16 (#1486), the composition root wires the two new discovery ports (`with_harness_profiles`, `with_agent_warmup`). Not split: a no-behaviour-change refactor node does not restructure its callers. Still over budget, stays open |
| 2026-12-29 | 580 → 584 (+4) | #1545 (`#flat-t4` 6): the wiring builds the LSP registry itself and hands it to the executor. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-29-lsp-registry-wiring-grew-oversized-files.md) |
| 2026-12-30 | 594 → 597 | **worse** by 3 in #1588: the host service is handed `DfFilesystemSpaceProbe`. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-30-worktree-removal-injection-grew-oversized-files.md) |
| 2026-12-30 | 598 → 598 | **unchanged** by #1599 (`#flat-t4` 29): the wiring hands over the user runner as two ports. Still over budget |
| 2026-12-30 | 598 → 602 | **worse** by 4 in #1595 (`#flat-t4` 58): the LSP and restructure executors are registered with the tool engine as well as the relay. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-30-engine-executor-registration-grew-oversized-files.md) |
| 2026-12-30 | 602 → 622 | **worse** by 20 in #1592 (`#flat-t4` 27): the composition root builds the workspace sandbox provisioner and hands each build engine its runtime and tool host. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-30-flat-t4-actions-injection-grew-oversized-files.md) |
| 2026-12-30 | 621 | **better** by 1 (622 → 621): `#flat-t4` 28 (#1593), a use-path change. Still over budget; stays open |
| 2026-12-30 | 621 → 625 | **worse** by 4 in #1598 (`#flat-t4` 26): the composition root injects the usage accounting. Split deferred, see the PR |
| 2026-12-30 | 634 → 645 | **worse** by 11 in #1605 (`#flat-t4` 37): the composition root passes the demo-plan reader and the recipe manifests. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-30-recipe-port-injection-grew-oversized-files.md) |
| 2026-12-30 | 645 → 641 | **better** by 4: #1610 (`#flat-t4` 32), the registry is no longer handed to the session host. Both figures count to the first `#[cfg(test)]` on master and here. Still over budget |
| 2026-12-30 | 641 → 645 | **worse** by 4 (#flat-t4 49): the composition root installs the conversation worktrees and session mirrors. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-30-conversation-worktree-injection-grew-oversized-files.md) |
| 2026-12-31 | 649 → 654 | **worse** by 5 in #1635 (`#flat-t4` 23b): installs the worktree operations on the session host. Split not done: the node adds only injection |
| 2026-12-31 | 672 → 676 | **worse** by 4 in #1656 (`#flat-t4` 53): installs the launch scripts on the session host. Split not done: the node adds only injection |
| 2026-12-31 | 679 → 687 (whole file) | **worse** by 8 in #1661 (`#flat-t4` 34c): builds `DaemonVaultGate` and installs it on the session host. Split not done: the node adds only injection |
| 2026-12-31 | 687 → 691 (whole file) | **worse** by 4 in #1655 (`#flat-t4` 37b): installs the workflow recipes on the session host. Split not done: the node adds only injection |
| 2027-01-01 | 691 → 692 | **worse** by 1 in #1666 (`#flat-t4` 61): installs the model loops on the session host. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-31-flat-t4-discovery-callers-grew-oversized-files.md) |
| 2027-01-02 | 723 → 725 | **worse** by 2 in #1706 (`#queue-truth` 10/12): installs the queue's `WorktreeChanges` listener on the worktree service (one builder call and its comment). The listener itself is in `runtime/queue_sync/worktrees.rs`. Split not done: the node adds only injection |

## What would close it

A measured production-line count at or below 500, by a split of the mount's builder methods into
per-concern modules inside `tddy-daemon` (wiring stays in the crate; see its AGENTS.md).
