# Initial discovery — 2026-12-05-lazy-code-index

Planning evidence for [`2026-12-05-lazy-code-index.md`](2026-12-05-lazy-code-index.md). Paths are
relative to the repository root. Nothing was built or run during these passes.

## Combined Conclusions

1. **The session start is the one eager trigger.**
   - `IndexWarmupObserver::worktree_ready` (`packages/tddy-daemon-rpc/src/code_index_warmup.rs:140-150`)
     calls `code_index.Warm` for every started session whose worktree `has_an_index`.
   - It is installed by `install_session_host` (`packages/tddy-daemon/src/runtime/mount_host.rs:378-394`)
     whenever an `index_daemon:` section exists.
   - It is the only implementor of the `SessionWorktreeObserver` port
     (`packages/tddy-agent-launch/src/session_worktree_observer.rs:17-42`), whose
     `announce_worktree_ready` is called from `svc_start_session_core.rs:418` (workspace start) and
     `cli_branch_starts.rs:180` (claude-cli / cursor-cli).
   - Removing the observer leaves the port, its builder (`with_worktree_observer`), its field and its
     two call sites without a purpose.
2. **Every other trigger is already first use.**
   - Opening the Code pane: `code_session.rs:122` → `start_warm` → `Warm`, and it warms again when the
     root is let go while the pane is open.
   - A navigation request: `code_navigation.rs:139-157` → index `route_of` → `client_for_route`, which
     spawns lazily in `LspRegistry::get_or_spawn`.
   - An agent's code tools: `tddy-lsp-executor/src/index_backed.rs`.
   - `tddy-tools restructure`: through `TDDY_INDEX_SOCKET`, it loads on its first request.
   - The session header's `WatchCodeIndex` / `WatchRoot` are passive by design and start nothing.
3. **`Warm` always starts rust-analyzer, whatever the root holds.**
   - `WorkspaceIndex::client_for` hard-codes `LanguageId::RUST` (`packages/tddy-index-daemon/src/index.rs:338-343`).
   - `warm.rs:58` and `apply.rs:96` (`servers_for_a_run`) call it unconditionally.
   - A root that qualifies only through an extension language's files (`serves_workspace`, `lib.rs:92-105`)
     therefore still gets rust-analyzer.
   - Navigation already routes per file (`index/routing.rs:41-111`).
   - No function answers "which languages does this root hold": `holds_a_file_a_server_serves_on`
     (`lib.rs:120-154`) returns at the first match and skips Rust, and `SupportRegistry` cannot be
     iterated (`tddy-code-restructuring/src/language.rs:89-160`).
4. **Nothing in the index-daemon process reaps idle servers.**
   - The registry is built with `A_SERVER_MAY_SIT_UNUSED_FOR = 600 s` (`main.rs:180-184`), but
     `reap_idle` is never called. The TODO is at `main.rs:48-61` and cites a stale path.
   - Only the whole process is reaped, after 30 min of no traffic on any root
     (`tddy-daemon/src/runtime/tasks.rs:315-328`).
   - `LspRegistry::reap_idle` (`tddy-lsp/src/registry.rs:254-272`) removes a server's map entry before
     cancelling its task.
   - A `WatchRoot` follower therefore sees the progress sender drop and then reads `IDLE`
     (`watch_root.rs:103-117`, `graph.rs:150-152`).
   - No test covers that path.
5. **The header cannot show "not loaded" today.**
   - `useCodeIndexProgress.ts` maps both an `IDLE` message (`:50-51`) and a watch that ended with no
     message (`:114`) to `{kind:"idle"}`.
   - `SessionIndexingIndicator.tsx:30` renders nothing for `idle`.
   - "Index not loaded" therefore needs its own status kind. Otherwise a stopped index daemon would also
     read as "not loaded".
   - The Code pane strip maps `idle` to *Code index starting…*. That stays, because the pane warms on open.
6. **`./run-index-daemon` warms by default.**
   - `WARM=1`, `--no-warm` (first argument) opts out (lines 249-296), and `warm_checkout` runs
     `tddy-tools restructure warm`.
   - Its tests live in `packages/tddy-index-daemon/tests/detached_daemon_production.rs` (`#[ignore]`).
     `warms_the_checkout_on_the_daemon_it_started_and_still_exports_when_the_warm_fails` (line 378) pins
     the default warm.
7. **Observed effect (2026-12-04/05).**
   - The Tddy Desktop daemon warmed 23 roots in run E (21 with no index yet).
   - Agents' `./run-index-daemon` instances held six rust-analyzers (~6 GB each) on a 32 GB Mac.
   - See [`../todo/2026-12-05-daemon-instability-investigation.md`](../todo/2026-12-05-daemon-instability-investigation.md)
     on branch `investigate/daemon-instability-2026-12-05` (PR #1153).
8. **Constraints.**
   - `packages/tddy-daemon/CLAUDE.md` allows only wiring in `tddy-daemon`, so the reaper and the
     language choice belong in `tddy-index-daemon`.
   - No code issue on these files is claimed.
   - No `docs/dev/1-WIP/` changeset touches them.

## Exploration 1 — log and code reading during the instability investigation (parent)

**Sequence:**
1. `grep 'watch root arrived'` / `'warm arrived'` over `~/.tddy/logs/daemon*`. Found 156 watch arrivals
   (passive) and 23 warm arrivals in run E, 21 of them "which has no index yet".
2. `sed packages/tddy-daemon-rpc/src/code_index_warmup.rs:1-60`. Found the module doc "Warming a session's
   code index in the background once its worktree exists".
3. `rg warm_for_session|IndexWarmupObserver`. Found the wiring at `mount_host.rs:389`.
4. `sed packages/tddy-index-daemon/src/watch_root.rs:1-40,100-160`. Found the doc "following a workspace
   root's index without ever starting one".
5. `rg 'pub fn serves_workspace'` → `lib.rs:92-105`. `sed index.rs:320-360`: `client_for` keys
   `LanguageId::RUST`.
6. `rg 'language: |LanguageId::|fn client_for'` over `tddy-index-daemon/src`. The only hard-coded
   language is at `index.rs:342`.
7. `sed tddy-index-daemon/src/main.rs:44-62`. The reap TODO; `rg reap_idle tddy-index-daemon/src` finds
   only the comment.
8. `grep -nE 'warm|--no-warm' run-index-daemon`. The script warms by default.
9. `ls $TMPDIR/tddy-index-*.pid` plus the first log line. Six agent-started instances, one per #bounds
   worktree, each starting with a `warm` and then `anchors`.
10. `grep -n` over `docs/ft/coder/warm-code-intelligence-daemon.md` (284-294) and
    `docs/ft/web/session-code-pane.md` § Indexing indicator (136-172). Both document the session-start
    warm.

**Key excerpts:**
- `code_index_warmup.rs:140-149`:
  ```rust
  impl SessionWorktreeObserver for IndexWarmupObserver {
      fn worktree_ready(&self, session_id: &str, worktree: &Path) {
          // Detached on purpose: a session's start never waits on its index.
          drop(start_warm(Some(&self.index_daemon), self.supports.as_deref(), session_id, worktree));
  ```
- `index.rs:338-343`:
  ```rust
  pub async fn client_for(&self, root: &Path) -> Result<Arc<LspClient>, Status> {
      let tree = read_tree(root).await?;
      let key = LspKey { root: root.to_path_buf(), language: LanguageId::RUST };
  ```
- `main.rs:55-61`: "Nothing in *this* process calls it yet, so the timeout currently only bounds what a
  caller of that method would find stale."

## Exploration 2 — Explore agent, "very thorough" (2026-12-05)

**Grep patterns used:**
- `warm_for_session|IndexWarmupObserver|worktree_ready|SessionWorktreeObserver|code_index_warmup`
- `with_worktree_observer|worktree_observer|announce_worktree`
- `impl.*SessionWorktreeObserver for`
- `client_for|route_of|client_for_route|LanguageId`
- `pub (struct SupportRegistry|trait LanguageSupport|fn (support_of|allow_list|…))`
- `fn [a-z_]*(languages?_(of|in|under|held|present|at)|…)`
- `reap_idle`
- `reaped|shutdown_all|let go`
- `interval|tick|reap` (index-daemon `serve.rs` / `service.rs`)
- `idle_timeout_secs`
- `run-index-daemon` and `--no-warm` (whole repo)
- `watchCodeIndex|WatchCodeIndex|CodeIndexProgress|IndexState` (in `packages/*-web`)
- `CodeIndex|IndexingIndicator|WorktreeCodePane|CodeIndexStatusStrip` (stories and Cypress specs)
- `IDLE` (protos)
- `Claimed by` (code-issues)
- `warm|index daemon|rust-analyzer|reap_idle|run-index-daemon` (`docs/dev/todo`)

**Files read, in order:**
- **Session-start warm and its port:**
  - `tddy-daemon-rpc/src/code_index_warmup.rs`
  - `tddy-session-lifecycle/src/connection_service.rs:260-335`
  - `…/connection_service/svc_worktree_observer_wiring.rs`
  - `tddy-agent-launch/src/session_worktree_observer.rs`
  - `tddy-agent-launch/src/svc_start_session_core.rs:405-425`
  - `tddy-agent-launch/src/cli_branch_starts.rs:170-185`
  - `tddy-daemon/src/runtime/mount_host.rs:355-475`
  - `tddy-daemon/tests/code_index_warmup_acceptance.rs`
  - `tddy-daemon/tests/test_placement.rs:85-100`
- **Code pane and navigation:**
  - `tddy-daemon-rpc/src/code_session.rs`
  - `tddy-daemon-rpc/src/code_session/keep_alive.rs`
  - `tddy-daemon-rpc/src/code_navigation.rs`
- **Index daemon, language support and reaping:**
  - `tddy-index-daemon/src/{index.rs, lib.rs, index/routing.rs, warm.rs, watch_root.rs, graph.rs:105-228, apply.rs:80-140, navigation.rs, operations.rs, queries.rs}`
  - `tddy-code-restructuring/src/language.rs:1-160`
  - `tddy-code-restructuring/src/runner/installed_servers.rs:60-110`
  - `tddy-code-restructuring/src/backends/rust/support.rs`
  - `tddy-index-daemon/src/main.rs`
  - `tddy-lsp/src/registry.rs`
  - `tddy-daemon/src/runtime/tasks.rs:260-340`
  - `tddy-sandbox-app/src/main.rs:595-645`
  - `tddy-lsp/tests/registry_reuse_test.rs`
  - `tddy-daemon/src/index_daemon/{registry.rs:120-175, spawn.rs:1-40}`
- **Daemon and index-daemon tests:**
  - `tddy-daemon/tests/{code_session_acceptance.rs, index_daemon_lifecycle_acceptance.rs:300-345}`
  - `tddy-index-daemon/tests/{root_progress_acceptance.rs, detached_daemon_production.rs}`
  - `tddy-daemon-kernel/src/config/sections.rs`
- **The script and agent docs:**
  - `run-index-daemon`
  - `AGENTS.md`, `CLAUDE.md:91`
  - `.agents/skills/code-restructuring/SKILL.md`
- **Web:**
  - `tddy-session-web/src/code/{SessionIndexingIndicator.tsx, useCodeIndexProgress.ts, CodeIndexStatusStrip.tsx}`
  - `tddy-session-web/src/SessionMainPane.tsx`
  - the Cypress specs listed below
- **Protos:**
  - `tddy-service/proto/code_navigation.proto`
  - `tddy-index-daemon/proto/code_index.proto`
- **Docs:**
  - `docs/ft/coder/warm-code-intelligence-daemon.md`
  - `docs/ft/web/session-code-pane.md`
  - `docs/ft/web/session-drawer.md`
  - `tddy-session-web/docs/indexing-indicator.md`
  - `tddy-daemon/docs/{code-navigation-service.md, daemon-endpoint.md}`
  - `tddy-daemon-rpc/docs/architecture.md`
  - `tddy-session-lifecycle/docs/session-service.md`
- **Deferred work:** the code-issues and todo files listed in the last section.

### Session-start warm

`code_index_warmup.rs` is 265 lines:
- **Public:**
  - `warm_for_session(index_daemon, session_id, worktree) -> Option<JoinHandle<()>>` (29-35)
  - `warm_for_session_with_supports(.., supports, ..)` (45-52)
- **Private:**
  - `start_warm` (56-73): `if !has_an_index(worktree, supports) { return None; }`, then
    `tokio::spawn(warm(..))`, which logs `code index warm-up of session {id} failed: {reason}`.
  - `warm` (77-92): `source.connect()` (starts the index daemon), then `Warm`, then `drain_warm`.
- `pub(crate) drain_warm` (97-105) is also used by `code_session.rs`.
- `IndexWarmupObserver` (112-150) has `new` and `with_supports`.
- **Tests:**
  - `an_extension_only_worktree_whose_language_has_a_server_is_warmed` (231) asserts a session-start warm.
  - `…_is_not_reported_none` (252) checks only `has_an_index`.

**The port:**
- Defined at `tddy-agent-launch/src/session_worktree_observer.rs:17-19` and re-exported from
  `tddy-session-lifecycle/src/connection_service.rs:296`.
- The field is `DaemonSessionHost.worktree_observer` (`connection_service.rs:267-269`).
- The builder is `with_worktree_observer` (`svc_worktree_observer_wiring.rs:7-14`); the default is
  `None` (`svc_host_builders.rs:133`).
- It is handed to launches at `handler_state.rs:266` and stored at `launch_ports.rs:152`.
- `LaunchSessions::announce_worktree_ready` (28-42) is called at `svc_start_session_core.rs:418` and
  `cli_branch_starts.rs:180`.
- There are no other implementors.
- `tddy-session-lifecycle/docs/session-service.md:63` names the wrong file for the trait.
- Unrelated names to avoid: `worktree_ready` in `cli_session_worktree.rs:220/274/466` and
  `tddy-session-files/src/attachment_progress.rs:147` is the `StartWorktreeReady` progress event.

**Tests asserting a session-start warm:**
- `tddy-daemon/tests/code_index_warmup_acceptance.rs`. Its module doc says "once a session's worktree
  exists, start warming its code index in the background".
  - `a_session_s_rust_worktree_handed_to_the_warm_up_is_warmed_through_the_index_daemon` (151)
  - `without_an_index_daemon_no_warm_starts` (175)
  - The other tests in the file (187-353) cover the passive `WatchCodeIndex`.
- Helpers in `tests/support/mod.rs` (177, 191, 326, 479, 791) are marked "code_index_warmup_acceptance only".
- `test_placement.rs:90-92` lists the file.
- No test drives a real session start through the observer, and `with_worktree_observer` has no test callers.

### Code pane, navigation and agent tools

**Code pane** (`code_session.rs`, 460 lines):
- `run` (95-133) requires `Frame::Open`, calls `has_an_index` (else `without_an_index::serve`),
  `connect_index`, `start_warm` (122), then `watch_root`.
- `on_progress` (283-303) warms again after a server let go.
- `keep_alive.rs` re-warms a held root on the heartbeat (`keep_alive_every`).
- It is opened by `CodeNavigationService::code_session` (`code_navigation.rs:334-344`). The UI path is
  `useCodeSession.ts:224` → `WorktreeCodePane.tsx:61`, mounted only when the Code toggle is on
  (`SessionMainPane.tsx:410-428`).
- Tests:
  - `code_session_acceptance.rs:423` `opening_a_code_session_warms_its_worktree_and_streams_progress_until_ready`
  - `:715` `an_index_let_go_while_the_pane_is_open_is_warmed_again`
  - `:837`, `:868` (keep-alive)
  - `tddy-web/cypress/component/WorktreeCodePaneCodeSession.cy.tsx:68`

**Navigation:**
- `IndexChannelSource` (`code_navigation.rs:65-80`) has `connect` (starts the index daemon),
  `connect_if_running`, `keep_alive` and `keep_alive_every`.
- `has_an_index` (185-187) is `tddy_index_daemon::serves_workspace`.
- definition, references, hover and the plan RPCs go through `authorise_and_connect` (139-157).
- Inside the index daemon: `navigation.rs:149` `route_of` (Rust for `.rs`, else an extension,
  `routing.rs:41-65`), then `client_for_route` (`routing.rs:78-111`), then `get_or_spawn`, which is lazy.

**Other `client_for` (Rust-only) callers:**
- `symbols.rs:52`
- `operations.rs:85`
- `queries.rs:74`, `:198`
- `apply.rs:96`
- `warm.rs:58`

**Agent tools:** `tddy-lsp-executor/src/index_backed.rs:101-103` checks `serves_workspace` and then goes
through the index.

### Language selection

- `LspKey { root, language }` (`tddy-lsp/src/registry.rs:33-38`).
- `RootState` (`index.rs:62-84`) holds `last_used`, `graph: Option<GraphLoad>`, `tree`, and
  `languages: HashSet<LanguageId>`, the extension languages already reached (`routing.rs:99-105`).
- `holds_a_server_for` (`routing.rs:117-132`) and `warmth_of` (141-147).
- In `lib.rs`:
  - `RUST_WORKSPACE_MANIFEST = "Cargo.toml"` (69) and `is_rust_workspace` (74-76).
  - `serves_workspace` (92-105).
  - `holds_a_file_a_server_serves_on(fs, root, supports)` (120-154) skips `NOT_WALKED = [".git","target"]`
    and stops at the first file whose support is not Rust and has a launch.
  - `host_supports*` (157-202).
  - Tests at 270-328.
- `apply.rs:82-117` `servers_for_a_run`:
  ```rust
  let rust = index.client_for(root).await?;
  ```
  then extension launches per plan anchor file (`installed_servers.rs:78-107`).
- `warm.rs`: `serve_warm` → `warm_root` → `client_for(&root)` (58) → `graph_load_of` →
  `forward_until_loaded`. `Gone::Server` → `Unavailable`.
- `watch_root.rs` `view_of` (103-117):
  - failure → `Failed`
  - `still_watching` → `Held`
  - stale graph with the server still registered → `Failed("exited without being asked to")`
  - otherwise → `Idle` (`"no language server holds {root}"`, 258-262)
- `SupportRegistry` (`language.rs:89-160`) has `new`, `with_builtins`, `with_builtin_rust`, `register`,
  `support_of` (first claim wins), `allow_list` and `backends*`. It has no iterator.
- `RustSupport::claims` is `extension == "rs"`.

### Reaping

- `main.rs:48-61` (the TODO) and `wired()` (171-200), with `LspRegistry::new(allow_list, tasks, 600 s)`.
- `serve.rs` has no ticker. It calls `servers.shutdown_all()` at 87, and `service.rs:45-48` says the host
  owns the reap schedule.
- `LspRegistry`:
  - `reap_idle` (254-272) removes the entry, then cancels the task.
  - `live_service` (127-145) records activity on reuse.
  - The client activity hook (214-219).
  - `get` (275-281) does not touch the timer.
- Tests in `registry_reuse_test.rs`: 103, 123, 180.
- The ticker pattern is `tddy-daemon/src/runtime/tasks.rs:304-313` (`spawn_lsp_idle_reaper`, 60 s,
  first tick consumed), plus `tddy-sandbox-app/src/main.rs:625-639`.
- The process reaper is `IndexDaemonRegistry::reap_idle` (`registry.rs:146-164`), with
  `idle_timeout_secs` defaulting to 30 min (`sections.rs:132-157`).
- After a server is reaped, a watcher sees its sender drop, `still_watching()` turns false, `get` returns
  `None`, and it reads `IDLE`.
- `RootState.graph` stays stale until `warm_workspaces()` prunes it (`index.rs:392-423`).
- `RootSignals` is not fired by a reap.

### `./run-index-daemon`

- **Usage (8-18):**
  - no argument: start or reuse, then warm
  - `--no-warm`
  - `--status`
  - `--stop`
- `warm_checkout` (116-127) runs `TDDY_INDEX_SOCKET=… tddy-tools restructure warm` in `ROOT_DIR`.
- **Arguments (249-296):** `WARM=1`, and `--no-warm` only as the first argument.
- **`WARM` is used at:**
  - 303 (on reuse)
  - 332-333 (also builds `tddy-tools-cli`)
  - 467 (after start)
- **Tests** (`detached_daemon_production.rs`, `#[ignore]`):
  - 111, 161, 235, 286, 492 and 536 pass `--no-warm`.
  - 378 `warms_the_checkout_on_the_daemon_it_started_and_still_exports_when_the_warm_fails` (default warm)
  - 422 `leaves_the_crate_graph_unloaded_when_told_not_to_warm`
- **Docs:**
  - `.agents/skills/code-restructuring/SKILL.md:222-227`
  - `docs/ft/coder/warm-code-intelligence-daemon.md:156-174`
  - `packages/tddy-index-daemon/README.md:51-57`
  - `.agents/skills/jev-restructuring/SKILL.md:67`
  - `AGENTS.md` / `CLAUDE.md:91` (no mention of warming)

### Web

- **Hook:** `useCodeIndexProgress.ts`.
  - `CodeIndexStatus` (26-33) is `waiting | idle | none | progress | ready | failed | reconnecting`.
  - `codeIndexStatusOf` (44-61) maps `IDLE` to `idle`.
  - `CodeIndexWatcher.follow` (106-116) maps an ended watch to `idle` too.
- **Header:** `SessionIndexingIndicator.tsx:30-38` renders only `progress` / `failed`
  (`data-testid="session-indexing-indicator"`). It is mounted at `SessionMainPane.tsx:322-328`.
- **Code pane strip:** `CodeIndexStatusStrip.tsx:60-80` maps `idle` to *Code index starting…*
  (`data-testid="worktree-code-index-status"`, `data-state`).
- **Cypress specs:**
  - `tddy-session-web/cypress/component/SessionIndexingIndicatorAcceptance.cy.tsx:80`
  - `…/SessionIndexingIndicatorResubscribe.cy.tsx`: 45, 62 (an ended watch shows nothing), 77, 99
  - `tddy-web/cypress/component/CodeIndexStatusStrip.cy.tsx:64`
  - `tddy-web/cypress/component/WorktreeCodePaneCodeSession.cy.tsx`
  - `tddy-session-create-web/cypress/component/SessionStartAndIndexingProgress.cy.tsx:191`
- **Page object:** `tddy-session-web/cypress/support/pages/sessionIndexingIndicatorPage.ts`.
- **Stubs:** `sessionIndexWatchBackend.ts`, `codeSessionBackend.ts` (`anIndexIdle()` at 103).
- There are no stories and no vitest test for `codeIndexStatusOf`.
- **Protos:**
  - `code_navigation.proto:95-105`: `CODE_INDEX_STATE_IDLE` = "Nothing holds the worktree's index"
  - `code_index.proto:135-144`: `INDEX_STATE_IDLE` = "No language server holds this root"

### Docs that describe the session-start warm

- `docs/ft/coder/warm-code-intelligence-daemon.md:284-294`
- `docs/ft/web/session-code-pane.md:136-172`
- `docs/ft/web/session-drawer.md:851-858`
- `packages/tddy-session-web/docs/indexing-indicator.md` (11-20, 45-49, 64-72)
- `packages/tddy-daemon/docs/code-navigation-service.md` (25-29, 86-101, 155-163)
- `packages/tddy-daemon/docs/daemon-endpoint.md:50-56`
- `packages/tddy-daemon-rpc/docs/architecture.md` (76, 132-145)
- `packages/tddy-daemon-rpc/README.md:37-38`
- `packages/tddy-session-lifecycle/docs/session-service.md:60-83`
- `packages/tddy-agent-launch/docs/module-layout.md:496`

### Deferred-work scan

**Code issues.** There is no `**Claimed by:**` on any of them, and `packages/tddy-lsp/docs/code-issues/`
does not exist.
- `tddy-index-daemon/docs/code-issues/poisoned-warm-latch-on-interrupted-index.md` (`warm.rs`), unclaimed.
- `tddy-daemon/docs/code-issues/complexity-mount-host-build-session-host.md` (a different function), unclaimed.
- `tddy-session-lifecycle/docs/code-issues/oversized-file-connection-service.md`, unclaimed.
- `tddy-code-restructuring/docs/code-issues/complexity-runner-preflight-moves.md` (names `apply.rs`), unclaimed.

**TODOs:**
- `2026-10-03-start-phases-and-code-index-warm-skip-sandboxed-tool-and-split-starts.md`
- `2026-11-21-add-lsp-root-warms-by-symbol-query.md`
- `2026-10-18-code-pane-clean-code-leftovers.md`
- `2026-10-22-mixed-root-index-progress-follows-rust-only.md`
- `2026-10-18-lsp-tools-in-a-sandbox-jail-never-reach-the-host-index.md`
- `2026-10-22-extension-servers-are-not-told-of-tree-changes.md`
- `2026-12-05-restructure-anchors-server-stalled.md`
- and about 60 restructure-engine items that match "rust-analyzer" only incidentally

## Exploration 3 — test harnesses (parent)

- `sed tddy-daemon/tests/code_index_warmup_acceptance.rs:1-60`:
  - The module doc says the warm is tested through `warm_for_session` directly, "rather than by starting a
    session: the session start lives in `tddy-session-lifecycle`".
  - No harness starts a real session against a recording index.
- `grep -n 'pub fn' tddy-daemon/tests/support/mod.rs`:
  - `a_project_with_a_session_on_its_worktree` (76)
  - `a_scripted_index` (438), with `warms_it_was_asked_for` (461) and `roots_it_was_asked_to_watch` (480)
  - `an_index_daemon_host_serving` (757), with `registry_letting_its_process_go_after` (808)
- `ls tddy-index-daemon/tests`: `root_progress_acceptance.rs` builds `build_code_index_entry(CodeIndexPorts
  { servers: LspRegistry::new(allow, TaskRegistry::new(), Duration::from_secs(60)), … })` over
  `fake_lsp`. The idle limit can be injected per test, and the `extension_*` suites register extension
  supports with fake servers.
