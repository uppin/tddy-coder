# flat-t4 SE1: session-files and session-activity interfaces (#flat-t4 13)

**Type**: Refactor
**Complexity**: 3/5

## Responsibility

- `tddy-session-activity/api` gains two port modules. `session_deltas` holds the delta-ring port and
  its values (`SessionDeltaStores`, `DeltaLookup`, `DeltaScope`, `MeasuredDelta`; they use only
  `tddy_rpc::Status`). `codebase_host_reports` holds `CodebaseHostReports`, the four calls
  `tddy-daemon-livekit` makes on `CodebaseConnectionWatcher`. The ring and the watcher keep their state
  and behaviour in their own crates. The api gets only the traits and values.
- A new `tddy-session-files/api` holds the context-docs values (`ContextDoc`, `ContextDocKind`,
  `ATTACHMENT_DOC_DESCRIPTION`) and the port `SessionContextDocs`. The listing itself (manifest
  resolution, disk stats, attachment scan) stays in `tddy-session-files`, as `SessionContextDocsOn`.
- `agent_list_mapping` (a pure config + proto to display rows mapping, no I/O) moves from the
  kernel's `src/` to its `:api`, next to the pure `notification_markdown` functions already there.
- Test-only rows: tests are re-pointed to the owner, or moved next to the implementation they exercise.

## Rows cut

P119 daemon-livekit>session-activity, P254 session-activity>session-files,
T22 model-registry>session-lifecycle, T44 tool-engine>session-lifecycle,
T55 worktree-service>session-lifecycle.

Restored, not cut: P357 telegram-control>session-activity, P358 telegram-control>session-lifecycle,
T40 telegram-control>agent-launch (see Decisions).

## Boundaries

- Classes: `tddy-daemon-livekit`, `tddy-session-activity`, `tddy-session-files`, `tddy-model-registry`,
  `tddy-tool-engine`, `tddy-worktree-service`, `tddy-daemon-kernel` and `tddy-agent-launch` are deep
  modules, `tddy-daemon` is wiring, and `tddy-session-files/whole/wiring-tests` is wiring (tests only).
  New edges: `tddy-daemon-livekit` → `//packages/tddy-session-activity/api`, `tddy-session-activity` →
  `//packages/tddy-session-files/api`, and `tddy-session-activity` (dev) →
  `//packages/tddy-daemon-kernel/api`. Interfaces only.
- This change **adds no edge from a deep module to the implementation of another** and **adds no
  allowlist row**. It adds no `tddy_core::` path and no tddy-core re-export.
- Out of scope: everything in `tddy-telegram-control`; HA1 (agent-launch>session-files P28); WT1
  (session-activity>worktree-service P256).
- Size (`lines.py`, production): session-activity 11,249 (over the limit before this change; this change
  moves code out of it: the delta types to `:api` and about 370 test lines out); session-activity:api 394
  → ~460; session-files 4,573 → ~4,580; session-files:api new, ~50; daemon-livekit 5,564 (unchanged);
  kernel 2,286 → ~2,210, kernel:api 1,083 → ~1,160. Treatment: none (session-activity's split is its
  own planned node).

## Dependencies

None in the stack. Overlaps with open PRs, and SE1 lands **after** each one:
LK1 #1546 (head b6f26a548: session-activity `session_notifications.rs`, session-files
`BUILD.bazel`/`Cargo.toml`, worktree-service `BUILD.bazel` and `tests/remote_git_relay_acceptance.rs`);
SE2 #1547 (ee27dbd88: `session_context_docs.rs` imports, session-files manifests); PR2 #1548
(e8a70208d: worktree-service `BUILD.bazel`); SB1 #1550 (a302a7434: session-activity and daemon-livekit
`BUILD.bazel`, session-activity `Cargo.toml`). Every overlap is a neighbouring line in a dependency list
or import block. [G] rebases onto master and takes both sides.

## Plan

Lines are on master d1220694c.

1. **Delta port → session-activity api.** Create `packages/tddy-session-activity/api/session_deltas.rs`
   with `DeltaScope`, `MeasuredDelta`, `DeltaLookup` and `trait SessionDeltaStores` moved verbatim from
   `src/service/ports.rs:27-90` (the trait: `fn delta_for_call(&self, session_id: &str, call_id: &str,
   scope: DeltaScope) -> Result<DeltaLookup, Status>;`, ports.rs:84-89). Write `use tddy_rpc::Status;`. Rewrite
   the `DeltaScope` doc (it argues from livekit's cycle) to say that the room's ring implements the port.
   In `api/mod.rs:10-14` add `pub mod session_deltas;`. In `ports.rs` replace the moved items
   with `pub use crate::api::session_deltas::{DeltaLookup, DeltaScope, MeasuredDelta, SessionDeltaStores};`
   (`NoSessionDeltaStores`, ports.rs:92-105, stays: it is an implementation). `lib.rs:64-69` is unchanged.
2. **Codebase port → session-activity api.** New `api/codebase_host_reports.rs`:
   `pub trait CodebaseHostReports: Send + Sync` with `fn peers_visible(&self, visible: &[String],
   now_unix_ms: u64);` (replaces `CodebaseConnectionWatcher::on_peers`, `src/codebase_connection.rs:349`),
   `fn call_unanswered(&self, host: &str, failure: &str, now_unix_ms: u64);` (replaces `on_unanswered`,
   :372-377), `fn call_answered(&self, host: &str, now_unix_ms: u64);` (replaces `on_answered`, :386),
   `fn settle_due(&self, now_unix_ms: u64);` (replaces `settle`, :402). Each callsite discards the
   returned `Vec<CodebaseHostTransition>` today. Add `pub mod codebase_host_reports;` to `api/mod.rs`. In
   `codebase_connection.rs` add `impl crate::api::codebase_host_reports::CodebaseHostReports for
   CodebaseConnectionWatcher`, each method calling the inherent one with `let _ =`.
3. **daemon-livekit onto the api.** Replace every
   `Arc<tddy_session_activity::codebase_connection::CodebaseConnectionWatcher>` with
   `Arc<dyn tddy_session_activity_api::api::codebase_host_reports::CodebaseHostReports>`:
   `common_room_supervisor.rs:260-261`, `peer_routing.rs:33-35`, `livekit_peer_discovery/discovery_loop.rs:41-43,
   99-101, 315-317`, `livekit_peer_forwarder.rs:29-30, 44-45`. Rename the calls:
   `discovery_loop.rs:106,146,231,242` `on_peers` → `peers_visible`; `:147` `settle` → `settle_due`;
   `livekit_peer_forwarder.rs:62` `let _ = watcher.on_answered(..)` → `watcher.call_answered(..)`;
   `:65` → `watcher.call_unanswered(..)`. In `session_delta_stores.rs:14` write
   `use tddy_session_activity_api::api::session_deltas::{DeltaLookup, DeltaScope, MeasuredDelta,
   SessionDeltaStores};`. In BUILD.bazel:21 replace `//packages/tddy-session-activity` with
   `//packages/tddy-session-activity/api`. Keep the Cargo.toml:53 line, because the api has no manifest
   (precedent: `tddy-cli-sessions/Cargo.toml:39`), and fix its comment.
4. **Forwarder unit test** (`livekit_peer_forwarder/tests.rs`). Replace the real watcher and bus with a
   recording `CodebaseHostReports` double defined in the test module. It records
   `call_unanswered(host, failure)`. Assert that the forwarder reported `UDOO` unanswered with
   `THE_TIMEOUT`. The watcher's own half (unanswered, then after the debounce `Disconnected
   { DidNotAnswer }`) is already pinned by
   `tddy-session-activity/tests/codebase_connection_acceptance.rs:295`.
5. **Wiring (tddy-daemon).** `runtime/mount.rs:184` and `runtime/mount_host.rs:435` pass
   `Arc<CodebaseConnectionWatcher>` where the api trait object is expected. Add `as _` where
   inference does not coerce. In `runtime/tasks.rs:134`, pass
   `codebase_connections.map(|w| w as _)` (as `metrics` at :135). The signature of
   `spawn_common_room_discovery_task` (tasks.rs:111-120) stays.
6. **session-files api.** Create `packages/tddy-session-files/api/{BUILD.bazel,lib.rs,mod.rs,context_docs.rs}`
   like `packages/tddy-discovery/api` (`tddy_rust_api(crate_name = "tddy_session_files")`, no crates,
   no deps). Move `ContextDocKind` (`src/session_context_docs.rs:31-36`),
   `ATTACHMENT_DOC_DESCRIPTION` (:39) and `ContextDoc` (:41-60) there verbatim. Add
   `pub trait SessionContextDocs: Send + Sync { fn context_docs_for_session(&self, recipe_name: &str,
   session_dir: &Path) -> Vec<ContextDoc>; }`. It replaces the direct call to
   `pub fn context_docs_for_session_on(git: &GitProgram, fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
   recipe_name: &str, session_dir: &Path) -> Vec<ContextDoc>` (:162-167). In `session_context_docs.rs`:
   `pub use crate::api::context_docs::{ContextDoc, ContextDocKind, ATTACHMENT_DOC_DESCRIPTION};`, plus
   `pub struct SessionContextDocsOn { git: GitProgram, fs: Arc<dyn tddy_fs_contract::Fs> }`, its `new`,
   and its impl delegating to `context_docs_for_session_on`. `src/lib.rs`: `pub use tddy_session_files_api::api;`.
   BUILD.bazel: `has_api = True`. Root BUILD.bazel package list (next to `tddy-session-files/whole/wiring-tests`,
   :323): `"tddy-session-files/api"`.
7. **session-activity onto it.** In `session_list_enrichment.rs:27` write
   `use tddy_session_files_api::api::context_docs::{ContextDocKind, SessionContextDocs};`. In
   `apply_session_list_status_to_proto` (:432-438) replace the first parameter `git: &GitProgram` with
   `context_docs: &dyn SessionContextDocs` (`git` has no other use there), and at :459-464 call
   `context_docs.context_docs_for_session(&status.recipe, session_dir)`. Drop the now-unused
   `GitProgram` import (:16) if nothing else uses it. BUILD.bazel:19: replace
   `//packages/tddy-session-files` with `//packages/tddy-session-files/api`. Keep the Cargo.toml:67 line,
   as in step 3.
8. **Its only caller** (`tddy-agent-launch/src/session_coordinate_handlers.rs`). In
   `read_and_enrich_own_sessions` (:375-389), build
   `tddy_session_files::session_context_docs::SessionContextDocsOn::new(git.clone(), fs.clone())` beside
   :391-392. In `ListingHost` (:469-480) replace `git: &'a GitProgram` with
   `context_docs: &'a dyn SessionContextDocs`, and pass it at :503. This is interim wiring through
   the existing row P28, which HA1 removes (listed in the CZ file).
9. **Moved session-activity tests.** Move the two context-docs blocks of
   `session_list_enrichment.rs` (:1798-2170) to
   `packages/tddy-session-files/whole/wiring-tests/tests/session_list_context_docs_acceptance.rs`, with
   every assertion kept. The block uses these items from `super::*`: `apply_session_list_status_to_proto`,
   `ProtoSessionEntry`, `SessionContextDocKind`, `Path`, `fs`, `tempdir`. Import them explicitly. Pass
   `&SessionContextDocsOn::new(tddy_workspace_bins::git_stub::git_program(), tddy_fs_testing::disk_fs())`.
   Write `tddy_changeset_format::session_metadata::SESSION_METADATA_FILENAME`
   (`format/src/lib.rs:20`, `session_metadata.rs:268`) where the block wrote
   `tddy_core::SESSION_METADATA_FILENAME`. New dev_deps of the wiring package (BUILD + Cargo):
   `tddy-session-activity`, `tddy-changeset-format`, `tddy-coding-agent-specs`, `tddy-service`, `tddy-workflow`.
   The moved calls (:1853, :1982) take that `SessionContextDocsOn`. The 10 calls that stay (:694, 753, 812,
   850, 1294, 1540, 1783, 2374, 2400, 2477) pass a `NoContextDocs` double from the test module, which
   returns `Vec::new()`.
10. **T22.** `git mv packages/tddy-daemon-kernel/src/agent_list_mapping.rs api/agent_list_mapping.rs`.
    In the moved file, `use crate::config::DaemonConfig;` (:9) becomes
    `use tddy_daemon_kernel_config::DaemonConfig;`. Add `pub mod agent_list_mapping;` to `api/mod.rs`.
    In kernel `src/lib.rs:63` drop `pub mod agent_list_mapping;` and add it to the re-export at :72
    (`pub use api::{agent_list_mapping, daemon_identity, ...}`), so `tddy_session_lifecycle::agent_list_mapping`
    (session-lifecycle `lib.rs:51`) and the three production callers keep their paths.
    `tddy-model-registry/tests/model_registry_service_acceptance.rs:607` becomes
    `tddy_daemon_kernel_api::api::agent_list_mapping::agent_allowlist_rows`. Drop
    `//packages/tddy-session-lifecycle` from model-registry BUILD.bazel dev_deps (:18) and Cargo.toml (:50-54).
11. **T44.** `tddy-tool-engine/tests/tool_engine_acceptance.rs:8,20`: `tddy_session_lifecycle::tool_engine::`
    → `tddy_tool_engine::` (`execute_tool`, lib.rs:189; `ToolOutcome`, lib.rs:74). Drop BUILD.bazel:28
    and Cargo.toml:71.
12. **T55.** `remote_git_relay_acceptance.rs:18` → `use tddy_daemon_kernel_privilege::ResolvedPtyUser;`
    (exported at `privilege/src/lib.rs:18-21`; already a dep, BUILD.bazel:10).
    `git mv packages/tddy-worktree-service/tests/branch_owner_unit.rs packages/tddy-session-activity/tests/`.
    It exercises `DaemonSessionListing`, session-activity's implementation of the `SessionListing`
    port. Change :15 to `tddy_session_activity::session_reader::DaemonSessionListing` and add
    `//packages/tddy-daemon-kernel/api` to session-activity dev_deps. Drop worktree-service BUILD.bazel:32
    and Cargo.toml:61.

## Verification

`//tools/flat-dependencies:all` green; -Dwarnings Bazel builds of daemon-livekit, session-activity,
session-files (+ wiring-tests), daemon-kernel, agent-launch, model-registry, tool-engine,
worktree-service, tddy-daemon; `bash scripts/run-ci-script-checks.sh`; rustfmt on changed files.

## Decisions

- **P357, P358, T40 restored (follow-up TC1).** `tddy-telegram-control` calls 12 deep production items
  from 6 owning crates through session-lifecycle: session listing, deletion and room closing,
  `git_resolver`, the acting identity, `CliSessionManager`, the presenter intent client and observer
  task, branch ownership, project storage, and list enrichment. On top of that, 13 test files build a
  real `DaemonSessionHost`/`CliSessionManager`. That is a cascade of its own. Cutting P357 alone would
  move two bus suites into a new wiring package while LK1 #1546 is rewriting them around
  `tests/support/` files. Proposed TC1, "telegram-control onto ports": session catalog, deletion and
  launch ports in `tddy-telegram-control/api`, injected by `tddy-daemon`; the `DaemonSessionHost`
  suites move to `tddy-telegram-control/whole/wiring-tests`; `LastDeliveredPerSession` moves into
  telegram-control (its only user).
- The forwarder test now asserts on its own port (step 4). The watcher's half is already covered in
  its own crate.
- `branch_owner_unit.rs` moves to session-activity (step 12) rather than into a new worktree-service
  wiring package. LK1 and PR2 both create that package, and session-activity already holds both edges
  the test uses (P247, P256). WT1, which cuts P256, inherits this test file.
