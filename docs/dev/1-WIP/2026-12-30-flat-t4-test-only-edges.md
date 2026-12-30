# flat-t4 n38: test suites that join two deep modules move to tests-only parts (#flat-t4 38)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- The tests of `tddy-daemon-rpc` and `tddy-session-lifecycle` stop naming the implementation of `tddy-daemon-livekit`,
  `tddy-lsp`, `tddy-host-roster`, `tddy-livekit` and `tddy-session-tool-client`.
- 24 suites (149 tests) move, whole, to a tests-only wiring part. Four uses that need only an interface change path.
- No production behaviour and no assertion changes.

## Rows cut

| Row | Edge (tests only) | How |
|---|---|---|
| T9 | `tddy-daemon-rpc` -> `tddy-daemon-livekit` | 17 suites move, 2 files change path |
| T11 | `tddy-daemon-rpc` -> `tddy-lsp` | path change to `tddy-lsp/api` |
| T31 | `tddy-session-lifecycle` -> `tddy-daemon-livekit` | 5 suites move |
| T32 | `tddy-session-lifecycle` -> `tddy-host-roster` | 1 suite moves |
| T33 | `tddy-session-lifecycle` -> `tddy-livekit` | 1 suite moves (one of the 5 of T31) |
| T35 | `tddy-session-lifecycle` -> `tddy-session-tool-client` | 1 suite moves |

Left out: none.

## Boundaries

- No production source changes. The one edit under `src/` is in the `#[cfg(test)]` module of `code_navigation.rs`.
- No new api, port, stub or allowlist row. `LOCKED_ROWS` is not edited.
- `tddy-daemon-rpc` keeps its production edge to `tddy-host-roster`, which is another row.
- Suites move as they are. Rewriting one over a fake room, or splitting the 2,320 lines of
  `session_room_acceptance.rs`, is out of scope.
- Size (`lines.py`, test lines): `tddy-daemon-rpc` has 46,764 and `tddy-session-lifecycle` 48,774. The moved files are
  4,937 and 4,747 lines long, comments included. Production lines do not change.

## Placement

**Streak:** `#flat-t4`, node 38
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/test-only-edges`
**Why standalone:** it needs no other node; every api it names is on master.

## Dependencies

None. Overlap with the open pull requests, by file:

| PR | Shared files |
|---|---|
| #1605 (n37, ready) | `cross_host_stack_parent_acceptance.rs`, `refused_delete_keeps_the_session_acceptance.rs` and `session_room_acceptance.rs`, which move here; `tests/support/mod.rs` of `tddy-daemon-rpc`; both crates' `BUILD.bazel`; root `BUILD.bazel`, `Cargo.lock` |
| #1612 (n63, draft) | `supervisor_spawn_delegation.rs`, which moves here; `BUILD.bazel` and `Cargo.toml` of `tddy-session-lifecycle` |
| #1598 (n26, ready) | `BUILD.bazel` and `Cargo.toml` of `tddy-session-lifecycle`; root `BUILD.bazel`, `Cargo.toml`, `Cargo.lock`, `crates.json` |
| #1609 (n56, ready) | root `BUILD.bazel`, `Cargo.toml`, `Cargo.lock`, `crates.json` |
| #1613 (n62, ready), #1610 (n32), #1611 (n39), #1564 | none |

Whoever lands second rebases. For a moved suite the other PR's edit must be carried to the new path. After #1612,
`supervisor_spawn_delegation.rs` also names `tddy_daemon_kernel_config`, so the new part needs that dependency.
#1605 is best landed first: it edits three of the moved suites.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the six row files, so `guard_test` fails on exactly those edges until
`/green` cuts them. No stub code. Do not merge before `/green`.

## Green wave

**Wave:** ready now.
**Greenable independently:** yes.
**Blocks:** nothing.

## Plan

### 1. Interface items used in place of an implementation (all exist, unchanged)

```rust
// tddy-daemon-kernel/api, tddy_daemon_kernel_api::api::daemon_identity
pub fn local_instance_id_for_config(config: &DaemonConfig) -> String
// tddy-daemon-kernel/api, tddy_daemon_kernel_api::api::peer_forwarding
pub const PEER_FORWARD_STREAM_IDLE_TIMEOUT: Duration = Duration::from_secs(30);
// tddy-lsp/api, tddy_lsp_api::api
pub struct LanguageId(Cow<'static, str>);
pub struct LaunchSpec { .. }
pub enum LspError { .. }
```

`tddy_daemon_livekit::livekit_peer_discovery` and `tddy_lsp` only re-export these, so the types stay the same.

| File in `tddy-daemon-rpc` | Change |
|---|---|
| `tests/support/mod.rs` (2 uses) | `local_instance_id_for_config` from the kernel api |
| `tests/session_agent_roster_acceptance.rs` (1 use) | `PEER_FORWARD_STREAM_IDLE_TIMEOUT` from the kernel api |
| `src/code_navigation.rs`, test module (6 uses) | `LanguageId`, `LaunchSpec`, `LspError` from `tddy_lsp_api::api` |

`tests/support/mod.rs` therefore stays, and so do the suites that share it, but for the one listed below.

### 2. T9: 17 suites to `packages/tddy-daemon-rpc/whole/wiring-tests/tests/` (exists)

All but `cross_host_back_channel_after_restart` use `livekit_peer_discovery::LiveKitDiscoveryHandles` and
`peer_routing::peer_routing_over`; the last column names what else they use.

| Suite | Tests | Also uses |
|---|---|---|
| `add_project_key_gate_acceptance` | 3 | |
| `add_project_to_host_acceptance` | 3 | |
| `create_project_acceptance` | 12 | |
| `cross_host_back_channel_after_restart` | 1 | `daemon_metadata_json`, `CommonRoomPeerRegistry`, `DaemonAdvertisement`, `LiveKitEligibleDaemonSource`, `local_instance_id_for_config` |
| `cross_host_stack_parent_acceptance` | 7 | |
| `list_project_branches_acceptance` | 9 | |
| `list_projects_local_only` | 2 | |
| `list_projects_multi_daemon_aggregation` | 1 | |
| `non_blocking_peer_fanout_acceptance` | 5 | `aggregate_peer_project_entries` |
| `project_home_session_entry` | 2 | |
| `project_orchestrator_defaults_rpc_acceptance` | 9 | |
| `relay_peer_forwarding_acceptance` | 8 | `classify_peer_route`, `PeerRoute` |
| `remote_managed_worktree_exec_tool_acceptance` | 2 | |
| `set_project_accounts_acceptance` | 7 | |
| `set_project_default_branch_acceptance` | 4 | |
| `set_project_local_gh` | 4 | |
| `supervisor_clone_delegation` | 1 | |

- `cross_host_back_channel_after_restart` takes its fixtures with `#[path = "../../../tests/support/mod.rs"] mod support;`,
  so the part gets `test_compile_data = ["//packages/tddy-daemon-rpc:tddy-daemon-rpc-cargo-files"]`.
- New `dev_deps` of the part: `tddy-agent-launch`, `tddy-automations`, `tddy-changeset/fixtures`, `tddy-credentials`,
  `tddy-daemon-kernel/api`, `tddy-metrics-store`, `tddy-session-activity`, `tddy-ssh-key/api`, `tddy-task/api`,
  `tddy-worktree-service`; in `Cargo.toml` also `anyhow` and `futures-util`, at the versions the crate has.
- None of the 17 has a capability tag. The part already stages the same binaries, ripgrep and toolchain directory.

### 3. T31, T32, T33, T35: 7 suites to a new part, `packages/tddy-session-lifecycle/whole/wiring-tests`

| Suite | Tests | Tag | Uses |
|---|---|---|---|
| `refused_delete_keeps_the_session_acceptance` | 1 | `host-tools` | `LiveKitDiscoveryHandles`, `peer_routing_over` |
| `remote_managed_worktree_acceptance` | 18 | | the same |
| `split_session_roster_routing_acceptance` | 9 | | the same |
| `supervisor_spawn_delegation` | 9 | | the same |
| `session_room_acceptance` | 29 | `livekit` | T31: `room_token_minter`, `session_room_name`, `SessionRoomRegistry`, `WORKTREE_ACTIVITY_TOPIC`, `LiveKitSessionReach`, `LiveKitSplitRooms`, `LIVEKIT_INTEGRATION_ID`, `LiveKitTerminalExposure`, `room_roster_from_config`; T33: `LiveKitRpcClientFactory`, `RpcClient`, `client_connect::connect_client`; and `LiveKitTestkit` |
| `host_launch_one_call_start_acceptance` | 2 | `host-tools` | T32: `HostRoster`, `HostRosterDeps`, `HostRosterStore`, `LaunchScriptStore`, `START_SCRIPT_NAME`, `AutoHost`, `DiskProbe`, `DiskProbeFailure`, `HostDescription`, `HostDirectory`, `HostDisk`, `RosterClock`, `RosterError`, `RosterHostKind`, `RosterSessionSource`, `ShellForHost` |
| `token_renewal_constants_agree` | 1 | | T35: `session_token::{SESSION_TOKEN_FILE_ENV, RENEWAL_MARGIN}` |

- Class `wiring_tests_only`, `testonly = True`, `lib = False`, with `BUILD.bazel`, `Cargo.toml` and `README.md`. Registered
  in the members of the root `Cargo.toml`, both lists of the root `BUILD.bazel`, `crates.json` and `Cargo.lock`.
- Shared fixtures stay with the crate and are named with `#[path]`, as `jail-tests` does: `support` (for
  `refused_delete`), and `agent_registry_support`, `agent_run_support` and `cli_harness_support` (for `host_launch`).
  So `test_compile_data` names `//packages/tddy-session-lifecycle:tddy-session-lifecycle-cargo-files`.
- `nonhermetic_tests`, `test_bins`, `stage_test_bins` and `test_run_env` are copied from the crate, with the part's own
  staged directory. The three tagged suites leave the crate's `nonhermetic_tests`.

### 4. What keeps the moved suites run and scanned

| File | Change |
|---|---|
| `bazel/acceptance/session-lifecycle.txt`, `daemon-rpc.txt` | the moved labels, with their directive and capability tag |
| `flat-api-{actions-api,fs-entry-points,ssh-key-api}.txt`, `flat-ports-{changeset-format,sandbox-values}.txt` (both crates), `flat-api-remote-shell-api.txt` (`tddy-daemon-rpc`), `flat-ports-discovery-vocabulary.txt` (the lifecycle) | the moved labels |
| `scripts/bazel-livekit.test.ts` | drop the old path of `session_room_acceptance.rs`; `packages/tddy-session-lifecycle/whole` is already listed. The count stays 36 |
| `tddy-livekit-compat-tests/tests/livekit_test_placement.rs` | the owner becomes `tddy-session-lifecycle/whole/wiring-tests` |
| `tddy-session-lifecycle/tests/no_agent_name_gates.rs` | `the_fixture_sources` also scans the two parts' `tests/`, so a moved fixture is still checked for removed agent config |

`scripts/bazel-livekit.sh`, the CI job for LiveKit, takes its targets from the acceptance lists. A label that is not
moved there makes `session_room_acceptance` fail or stop running.

### 5. Manifests and docs

- `tddy-daemon-rpc/BUILD.bazel`: `tddy-daemon-livekit` leaves `dev_deps`; `tddy-lsp` becomes `tddy-lsp/api:api`.
- `tddy-session-lifecycle/BUILD.bazel`: `tddy-daemon-livekit`, `tddy-host-roster`, `tddy-livekit`, `tddy-livekit-testkit` and
  `tddy-session-tool-client` leave `dev_deps`.
- `Cargo.toml` follows, with the external `livekit`; `Cargo.lock` too. `tddy-lsp` stays in Cargo's dev-dependencies, where an
  `:api` has no package of its own. `serde_yaml` leaves those of `tddy-daemon-rpc`.
- At wrap: `tddy-daemon-livekit/docs/session-room.md`, `tddy-agent-launch/docs/agent-token-renewal.md`, the README of the
  `tddy-daemon-rpc` part and its note in `crates.json`, and comments that give a moved suite's old path.

## Decisions

- **The suites move, and are not rewritten over a fake room.** Most need only a `PeerRouting`, but they pin what a
  daemon does with the real one. A fake would change what they prove, in a node that promises no change.
- **`support/mod.rs` and `session_agent_roster_acceptance` stay**, against the node map, which counts them among 19
  suites to move. Each uses one item the kernel's api owns. Moving `support` would take about 60 suites along.
- **A new `whole/wiring-tests` part for the lifecycle.** `jail-tests` is for suites that start a jail, and
  `tools-cli-tests` for those that need `tddy-tools`, `tddy-coder` or `tddy-session-sync`; these seven need neither.
- **T35 moves, with no new api item.** The test compares the constants of two implementations. Publishing them in an
  api to keep one test in place would widen an interface for a test.
- **The old acceptance lists are updated too.** `bazel-acceptance.sh --all` reads every list, and a label with no
  target is a Bazel error. Lines already stale on master (`flat-ports-sandbox-values.txt` has some) are not touched.
- **Contract self-review:** every use of the five crates in `src/` and `tests/` of both callers was listed by grep, and
  each has a line in steps 1 to 3. The fixture directories name none of them but `support/mod.rs` of
  `tddy-daemon-rpc`. Nothing cascades: `wiring_tests_only` may depend on anything, and no other crate depends on a suite.

## TODO

- [x] Create changeset
- [x] Contract commit: delete `T9.json`, `T11.json`, `T31.json`, `T32.json`, `T33.json`, `T35.json`
- [ ] `/green`: implement `## Plan`; guard green; scoped builds and tests quoted in the PR; every moved test counted
      before and after (80 and 69)
- [ ] `/validate-changes`, then `/pr-wrap`
