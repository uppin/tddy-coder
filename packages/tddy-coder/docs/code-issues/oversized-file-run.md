# oversized-file: run.rs

**Location:** `packages/tddy-coder/src/run.rs`
**Category:** oversized-file
**Detected:** 2026-09-19 — `/pr-wrap` step 3.5 file-length gate
**Metrics:** **2,253 production lines** (2026-12-31, #1631; 2,682 at detection, 5,083 total then) · budget 500 · **4.6× over** · residue `run_daemon` is **620 lines** (not re-measured 2026-09-24)
**Thresholds breached:** length 2253 > 500; `run_daemon` 620 > 60; `run_with_args` ~196 > 60; `run_main` ~153 > 60
**Restructure:** five `extract_module --to_file` seams **plus** function splitting — designed, not applied
**Status:** Open — improved 2026-12-28 (2,302 → 2,301 in #1484, `#flat-ports` 12/16), still over budget — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-09-19 | 2682 | 2679 → 2682 in this PR — a **three-line** change (`ClientConfig` gains one field) |
| 2026-09-22 | 2682 | 2682 → 2682 in #493 — catalog paths repointed to `tddy_session_catalog`; not grown |
| 2026-09-24 | 2707 | 2682 on the merge-base with `origin/master` (`4e7157d2`) → 2707 after #509 (`#keyring` 2/9): the `standalone_auth_provider` / `StandaloneAuthProvider` auth-flow declaration (step 1 V9) and transport stamping. Grown; the split is deferred with the developer's consent to a follow-up after `#keyring` lands, because #510 and #511 touch this file (`docs/dev/todo/2026-09-24-keyring-desktop-login-grew-thirteen-over-budget-files.md`). The step 3.5 gate read 2715; step 4's `build_auth_service_entry` cleanup took 8 back. First `#[cfg(test)]` now at L2708 |
| 2026-10-21 | 2655 | 2655 → 2655 in #690 (`#satellite` 15/15): one string in `verify_tddy_tools_available` repointed to `cargo build -p tddy-tools-cli`. Touched, not grown |
| 2026-11-05 | 2646 → 2647 | **regressed** by one line in #821 (`#agent-tools` 15/19): `create_backend`'s claude/cursor/codex arms build `SpecHeadlessBackend` through `headless_backend_from_spec`; measured against `origin/feature/agent-tools/cli-spec-features` (`4552a851c`). Not split: restructuring deferred to the `#agent-tools` sweep node (n20); n16 replaces `create_backend` |
| 2026-11-11 | +20 | declared-session-types: +20 production lines against HEAD~1 (`declared_tool_session_type` and the three `.session.yaml` writes recording it); absolute count not re-derived on this record's baseline. **Regressed, kept open** |
| 2026-11-11 | 2531 → 2478 | **better, not clean** in #891 (`#usage-binding 2/5`): the session usage watcher's spawn, `SESSION_USAGE_POLL_INTERVAL` and `resolve_agent_home_dir` deleted — the daemon now streams every session's usage. Measured to the first `#[cfg(test)]` on the PR's merge-base `21998a355` and HEAD |
| 2026-11-22 | 2482 → 2359 | **better, not clean** in #1002 (`#workqueue` 1/14): `--stack-seed-base-session`, `seed_stack_and_enter_orchestrate` and `seed_pr_stack_from_base_session_if_requested` deleted with the pr-stack recipe. Measured to the first `#[cfg(test)]` on the PR's merge-base `d3c23a7` and HEAD |
| 2026-12-25 | 2360 → 2360 | unchanged in #1344 (`#bazel-rust-3` 6/12): the `--stdio --grpc` listener logs its bound address instead of the requested port (`--grpc 0`); the edited lines sit after the first `#[cfg(test)]`, so this record's measure is unchanged. Touched, not grown |
| 2026-12-26 | 2375 | **worse** by 3 (2372 → 2375): `#flat-deps` 1/15 (#1371) passes the filesystem port at logger init and three other calls; a later `#flat-deps` node edits this file. Split deferred, see the PR |
| 2026-12-26 | 2378 | **worse** by 3 (2375 → 2378): `#flat-deps` 6/15 (#1376) passes the filesystem port. Split deferred, see the PR |
| 2026-12-26 | 2378 → 2378 | #1374 (`#flat-deps` 4/15): the count to the first `#[cfg(test)]` is unchanged; `run_full_workflow_tui`, below that line, gained 6 lines (4,955 → 4,961 total) opening `--stdio` with the installed framing. Not split |
| 2026-12-26 | 2,378 → 2,381 | **worse** by 3: `#flat-deps` 7/15 (#1377) passes the git program in (`git: &GitProgram` or a resolver; signature growth, no concern moved in). Not split: [2026-12-25-git-program-threading-grew-oversized-files.md](../../../../docs/dev/todo/2026-12-25-git-program-threading-grew-oversized-files.md) |
| 2026-12-26 | 2385 | **worse** by 4 (2381 → 2385): `#flat-deps` 9/15 (#1379), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-27 | 2291 → 2291 | #1467: the ACP transcript writer moves into the LiveKit runtime. The count to the first `#[cfg(test)]` is unchanged; `run_full_workflow_tui`, below that line, gained 6 lines (5,006 → 5,012 total). Not split |
| 2026-12-26 | 2291 | **better** by 37 (2328 → 2291): `#flat-deps` 15/15 (#1385) passes the `Fs` port here and moves a block into a child module. Still over budget |
| 2026-12-27 | 2291 → 2291 | unchanged in #1450 (`#e2e-rigs` 1/6): `run_full_workflow_tui`, below the first `#[cfg(test)]`, serves gRPC from the view factory and is 3 lines shorter (file 5,006 → 5,003 total). Touched, not grown |
| 2026-12-28 | 2302 | **worse** by 12 (2290 → 2302) in #1479 (`#flat-ports` 9/16): the session-actions task source is injected in `run_main` and the `TasksFactory` port is handed to the build executor and the BSP service in `run_daemon`. Split deferred: #1487 (`#flat-ports` 15/16) also modifies this file |
| 2026-12-28 | 2302 → 2301 | **better, not clean** by 1 in #1484 (`#flat-ports 12/16`): `run_main`, `run_with_args`, `run_daemon` and `run_full_workflow_tui` take the injected build engine (parameter lines), and the two build-executor registrations left for the binary's wiring. Still over budget, stays open |
| 2026-12-28 | 2338 → 2341 | #1546 (`#flat-t4` 7): **+3**, the two build-catalog registrations now call `register_build_catalog_provider` and the BSP service is handed `SqliteSessionCatalogs`. Still over budget, stays open |
| 2026-12-30 | 2356 → 2358 | #1609 (`#flat-t4` 56): **+2**, the `use` of the `workflow_host` helper; its three call sites replace a parameter. Still over budget, stays open |
| 2026-12-30 | 2,358 -> 2,360 | **worse** by 2 in #1619 (`#flat-t4` 51): `run_daemon` wraps the view factory in `PresenterVirtualTuis` (the second site, below the first `#[cfg(test)]`, is 2 lines shorter). Split deferred, under the 5-line bound |

## What would close it — designed seams

| Seam | Items | Out |
|---|---|---|
| A | `Args`, `CoderArgs`, `DemoArgs`, `is_debug_mode`, `effective_log_config`, `parse_log_level`, the two `impl From<…> for Args` (L438–974) | ~537 |
| B | `validate_livekit_args` … `run_codex_oauth_login` (L1090–1247) | ~158 |
| C | `print_session_info_on_exit` … `write_post_tui_workflow_exit` (L2314–2425) | ~112 |
| D | `resolve_cursor_agent_binary` … `BUILTIN_BACKEND_AGENT_IDS` (L2509–2682) | ~174 |
| E | `recipe_arc_for_args` … `resolve_agent_repo_root` (L30–284) | ~255 |

Five seams → parent **~1446**. Residue: `run_daemon` L1694–2313 (620), plus `run_with_args` (~196)
and `run_main` (~153).

## The residue

`run_daemon` is a **free function**, so the same clean route as `runtime.rs::build`:
`extract_method --variant module` → `extract_module_to_file`.

## Constraints a later session must know

This file has **three** `#[cfg(test)]` modules (L2683, L2880, L4359). Seam A in particular needs
`reexport: "glob"`, or a `named` facade covering everything all three reach.

## Measurement update 2026-10-15 — #622 (local gh)

**Regressed, split deferred with consent:** 2,673 → 2,678 production lines. `ToolHostHandlers::from_flags` chains `.with_github_source(TDDY_GITHUB_SOURCE)`. See [2026-10-15-local-gh-oversized-files-deferred.md](../../../../docs/dev/todo/2026-10-15-local-gh-oversized-files-deferred.md).

## Measurement update 2026-10-19 — #satellite 8/13 (#630)

**Shrank, split still deferred:** 2,678 → 2,655 production lines (-23). The coder's room participant now goes through the `SessionParticipantHost` port (`participant_host.rs`): the four per-credential `livekit` join branches and their token-provider plumbing collapse into `participant_join_from_cli`. Dependent PRs (#631+, `feature/satellite/status-ui` and siblings) also touch this file, so no decomposition here. Still unclaimed.

## Measurement update 2026-10-22 — #provider-route 4/9 (#665)

**Narrowed, still over:** 2,655 → 2,595 production lines. `--provider-route-path` added 34 (to 2,689); the wrap moved route loading and application to `provider_route_arg.rs` and the Codex binary resolution (`resolve_codex_binary`, `resolve_codex_acp_binary`, `codex_acp_beside_resolved_codex`, `resolve_executable_on_path` — part of seam D) to `codex_binaries.rs`. Still unclaimed.

## Measurement update 2026-10-22 — #provider-route 7/9 (#668)

**Regressed, split deferred:** 2,598 → 2,620 production lines (2,598 is this count on the rebased base). `--opencode-cli-path` / `TDDY_OPENCODE_CLI` (`CoderArgs`, `Args`, the `From` impls), the `opencode` arm of `create_backend` and its path parameter, the factory's path clone, and `"opencode"` in `BUILTIN_BACKEND_AGENT_IDS`. The file is stack-shared — `#provider-route` 8/9 (#669) and 9/9 (#670) sit on this branch — so no decomposition here. Still unclaimed.

## Measurement update 2026-10-25 — #start-parity 6/9 (#755)

**Regressed, split deferred:** 2,620 → 2,626 production lines. `run_daemon` starts
`session_participant::pending_question::spawn_pending_question_recorder` beside the ACP transcript
writer (the recorder itself is the new `session_participant/pending_question.rs`, 76). Already over
budget before this PR, which did not push it past; recorded, not split, by developer instruction.

**Regressed, split deferred (2026-11-02, #795, #agent-tools 6/12):** 2,626 → 2,638 production lines. `create_backend` takes `tools_dir` and `claude` is built by `claude_from_spec::claude_backend_from_spec` (a new 41-line module, not in `run.rs`). deferred to the #agent-tools sweep node (developer, 2026-11-02).

**Regressed, split deferred (2026-11-04, #800, #agent-tools 11/12):** 2,637 → 2,646 production lines. The `claude-acp`, `codex-acp` and `opencode` arms of `create_backend` are built by `acp_from_spec` (a new 120-line module, not in `run.rs`). Deferred to the #agent-tools sweep node (developer, 2026-11-04).

**Shrank, split still deferred (2026-11-05, #822, #agent-tools 16/19):** 2,646 → **2,502 production lines** (-144). `create_backend` (~120 lines) and `BUILTIN_BACKEND_AGENT_IDS` left for `spec_backend_build.rs` (`create_workflow_backend`, `build_spec_backend`); `on_progress` went. Deferred to the #agent-tools sweep node (n20).

**Regressed, split deferred (2026-11-11, #890, #usage-binding 1/5):** 2,501 → **2,511 production lines** (+10): the usage watcher is handed the session agent's `coding_agent.usage` binding and a `tddy_usage::UsageContext`. Not split: stack-shared — `#usage-binding 2/5` (`feature/usage-binding/daemon-stream`) also modifies `run.rs`; the split is a follow-up after the stack lands.

**Regressed, split deferred (2026-12-25, #1372, #flat-deps 2/15):** 2,360 → 2,372 production lines: `run_main` and `run_with_args` take the resolved `GitProgram` and pass it to the backend factory.

**Shrank, split still deferred (2026-12-26, #1380, #flat-deps 10/15):** 2,382 → **2,326 production lines** (-56): the `Fs` port is passed to the engine, presenter and terminal service (+9), and the virtual terminal a LiveKit participant serves (`terminal_and_codex_oauth_for_livekit`) left for `livekit_terminal.rs`.


**Touched, not grown (2026-12-26, #1381, #flat-deps 11/15):** 2,326 → **2,325 production lines**: the recipe resolvers take the `Fs` port, and every call site that passes `DiskFs` goes through `recipe::disk_recipe`.
**Regressed, split deferred (2026-12-28, #1486, `#flat-ports` 14/16):** 2,290 → **2,306 production lines** (+16): `run_main`/`run_with_args` take `SpecializedAgentPorts` — the def source and backend factory a run reaches its specialized agents through — and thread them to the backend construction (P78). Not split: a no-behaviour-change refactor node does not restructure its callers. Still over budget, stays open
| 2026-12-28 | 2,338 → 2,341 | **worse** by 3 in #1547 (`#flat-t4` 9): `run_daemon` and `run_full_workflow_tui` construct the `HeadReader` they pass to the presenter, and the catalog populate task its `ActionSummaryLister`. Split deferred: [2026-12-28-flat-t4-interim-wiring-grew-run-rs.md](../../../../docs/dev/todo/2026-12-28-flat-t4-interim-wiring-grew-run-rs.md) |
| 2026-12-30 | 2,346 -> 2,349 | **worse** by 3 in #1590 (`#flat-t4` 25): `run_daemon` builds the `ActionSummaryLister` that `BspServiceDeps` takes. Split deferred |
| 2026-12-30 | 2,349 -> 2,352 | **worse** by 3 in #1592 (`#flat-t4` 27): `run_main` injects the action runtime. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-30-flat-t4-actions-injection-grew-oversized-files.md) |
| 2026-12-30 | 2,352 -> 2,356 | **worse** by 4 in #1606 (`#flat-t4` 57): `run_main` registers the session-action engine its relays answer through. Split deferred, under the 5-line bound |
| 2026-12-31 | 2,360 -> 2,350 | **better, not clean** by 10 in #1627 (`#flat-t4` 54): the engines a run works with are built by the binary and handed in `RunEngines`; the catalog populate body moved behind `SessionCatalogs::populate`. Still over budget, stays open |
| 2026-12-31 | 2,350 -> 2,253 | **better, not clean** by 97 in #1631 (`#flat-t4` 54b): the services each transport serves are built by the binary behind `RpcSurfaces`; the two `--web-port` blocks became `web_rpc_router` in `web_serving.rs`. Still over budget, stays open |
| 2027-01-01 | 2,253 -> 2,257 | **worse** by 4 in #1676 (`#flat-t4` 54c): `run_main` hands the `LocalTui` port to the panic hook and the Ctrl+C handler, and `run_daemon` names it in its destructuring. Split deferred, under the 5-line bound |
| 2027-01-02 | 2,257 -> 2,258 | **worse** by 1 in #1726 (`#flat-t4` 54d): the session entries take the surfaces. Seven tests left for the recipes' wiring tests. Split deferred, under the 5-line bound |
| 2027-01-02 | **worse** in #1730 (`#flat-t4` 54e): 2,824 -> 2,898 by a count of non-blank, non-comment lines outside test modules (this table's earlier figures count differently). The run hands `AgentFiles` to every function that reads an agent, and `rustfmt` wraps the longer calls. Not split: a refactor node with no behaviour change does not restructure its callers. Still over budget, stays open |
