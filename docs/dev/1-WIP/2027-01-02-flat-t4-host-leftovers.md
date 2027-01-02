# flat-t4 n24b: screen sharing and split sessions off the host service (#flat-t4 24b)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-host-service/api` gains the traits and values that other deep modules name: host prompts, the host keypair, desktop targets, the
  ssh-agent lookup, and forwarding over a `PeerRouting`.
- `tddy-screen-sharing` and `tddy-session-split` name that interface only.
- The daemon installs the ssh-agent lookup that a split session's git uses. No RPC, file format or message changes.

This is the first of four PRs for node 24b. It has the foundation the other three need; see `## Follow-up nodes`.

## Rows cut

| Row | From | To |
|---|---|---|
| P237 | `tddy-screen-sharing` | `tddy-host-service` |
| P326 | `tddy-session-split` | `tddy-host-service` |

## Every use of the two edges, checked on `a567c9923`

| Crate | File | Names | Ends in |
|---|---|---|---|
| screen-sharing | `src/bridge_config.rs:8`, `src/host_desktop_sign_in.rs:35-36`, `src/screen_sharing_service.rs:23-25`, `src/screen_sharing_service/host_targets.rs:15`, `.../bridge_lifecycle.rs:30,34,36,174,196-203` | `HostDesktopTarget`, `HostDesktopTargetStore`, `HostKeypair`, `HostPromptRegistry`, `PromptKind`, `PromptReply`, `answer_before_expiry`, `now_unix_ms` | step 1 (`now_unix_ms` is in the api already) |
| the same | `src/screen_sharing_service_tests.rs` (1,401 lines, inline) | the same, and `FileHostDesktopTargetStore`, `FileHostKeypair`, `InMemoryHostPromptRegistry` | **the implementation**: step 3 |
| session-split | `src/split_codebase_branch.rs:10,50` | `PeerForwarding::rpc_served_by_peer` | step 1 |
| the same | `src/split_ports.rs:24`, `tests/split_room_hosting_port.rs:31-32` | `PeerRouting`, `LocalOnlyEligibleDaemonSource` | in the api already |
| the same | `src/service_util.rs:408-409` | `AgentSocketResolver`, `WellKnownAgentSockets` | trait: step 1. **Implementation**: step 4 |

## Boundaries

- No new package, external crate, allowlist row or stub. `prost`, new to this `api/`, is in the workspace.
- `tddy-host-service/api` gains `//packages/tddy-accounts/api:api` and `//packages/tddy-ssh-key/api:api`. No cycle: only `tddy-host-roster/api` and
  `tddy-session-files/api` name this interface, and neither of the two reaches them.
- `tddy-screen-sharing` and `tddy-session-split`: `//packages/tddy-host-service` becomes `//packages/tddy-host-service/api:api`. Their `Cargo.toml`
  keep `tddy-host-service`: an interface has no Cargo package, as the comments there say.
- **Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`.** No row of node 24b needs them changed.
- Size (production / tests): `tddy-host-service` 11,187 / 8,150, about -550; its `:api` 633, about +550. `tddy-screen-sharing` loses about 1,330 lines
  of inline suite; its wiring part, 1,969, gains them.

## Placement

**Streak:** `#flat-t4`, node 24b
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/host-leftovers`

## Dependencies

None. It can start now.

| PR | Shared files |
|---|---|
| #1686 (n39b) | `tddy-daemon/src/runtime/mount_host.rs` |
| #1687 (n46b) | `mount_host.rs`, and two files of `tddy-session-split` |
| #1713 (n83), #1714 (n69a), #1715 (n69b) | None |

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P237.json` and `P326.json` are deleted.
- [x] `//tools/flat-dependencies:all` on commit 2: `guard_test` fails on exactly those two edges.
- No stubs are pushed.

## Green wave

One lane, one builder: steps 1, 2, then 3 and 4 in either order.

## Plan

### 1. The interface

Hand moves into `packages/tddy-host-service/api/`, text unchanged but for paths:

| From `src/` | To `api/` | What |
|---|---|---|
| `host_prompts/about.rs`, `host_prompts/reply.rs` | `host_prompts/` | whole files |
| `host_prompts.rs` | `host_prompts.rs` | `PROMPT_TTL`, `AnswerHandoff`, `PromptKind`, `PendingPrompt`, `PromptResolution`, `PromptLifecycleSink`, `AnswerRejection`, `PromptIssue`, `HostPromptRegistry`, `answer_before_expiry` |
| `host_keypair.rs` | `host_keypair.rs` | `PublishedKey`, `HostKeypair` |
| `host_desktop_targets.rs` | `host_desktop_targets.rs` | `HostDesktopTarget`, `DesktopProtocolId`, `HostDesktopTargetStore` |
| `ssh_agent.rs` | `agent_sockets.rs` | `AgentSocketResolver` |
| `peer_forwarding.rs` (128 lines) | `peer_forwarding.rs` | whole file |

What does I/O or holds state stays: `InMemoryHostPromptRegistry` and the two feed capacities, `FileHostKeypair`, `FileHostDesktopTargetStore`,
`WellKnownAgentSockets`. Signatures, from the code:

```rust
pub trait HostKeypair: Send + Sync {
    fn published(&self) -> Result<PublishedKey, String>;
    fn decrypt(&self, ciphertext: &[u8]) -> Result<Vec<u8>, String>;
}
pub trait HostDesktopTargetStore: Send + Sync {
    fn list(&self, daemon_instance_id: &str) -> Result<Vec<HostDesktopTarget>, String>;
    fn add(&self, daemon_instance_id: &str, target: HostDesktopTarget) -> Result<String, String>;
}
pub trait AgentSocketResolver: Send + Sync {
    fn socket_for(&self, os_user: &str) -> Result<Option<PathBuf>, String>;
}
pub trait PeerForwarding {
    fn rpc_served_by_peer<Req, Resp>(&self, service: &'static str, rpc_name: &str, requested_daemon: &str, req: &Req)
        -> impl Future<Output = Result<Option<Resp>, Status>> + Send where Req: Message, Resp: Message + Default;
    fn stream_served_by_peer<Req, Frame>(&self, service: &'static str, rpc_name: &str, requested_daemon: &str, req: &Req)
        -> impl Future<Output = Result<Option<PeerFrames<Frame>>, Status>> + Send
        where Req: Message, Frame: Message + Default + Send + 'static;
}
pub async fn answer_before_expiry(handoff: AnswerHandoff, prompt: &PendingPrompt) -> Option<PromptReply>
```

`tddy-host-service` shows the moved names at their present module paths, as #1589 did for the first six modules. Its own code, the daemon and the crates
whose rows remain keep their paths.

### 2. The callers' production code

The files of the table above, `tddy_host_service::` to `tddy_host_service_api::api::`. Logic does not change.

### 3. The inline suite of `tddy-screen-sharing`

Hand move, one file: `src/screen_sharing_service_tests.rs` to `whole/wiring-tests/tests/host_desktop_streams_acceptance.rs`, with its own fixtures.
These 17 tests move, names and assertions unchanged:

- `starting_a_host_desktop_returns_the_room_identity_and_track_the_viewer_needs`
- `stopping_a_host_desktop_releases_the_bridge_process`
- `opening_a_host_desktop_asks_the_operator_for_its_password`
- `the_password_the_operator_typed_reaches_the_bridge_on_stdin_and_never_its_arguments`
- `the_password_the_operator_typed_is_never_written_to_disk`
- `a_desktop_password_nobody_answers_fails_the_start_rather_than_starting_without_it`
- `starting_a_session_desktop_still_works_unchanged`
- `a_desktop_this_host_cannot_bridge_is_refused_before_anybody_is_asked_for_its_password`
- `a_bridge_that_cannot_be_spawned_fails_the_start_rather_than_reporting_a_stream`
- `reopening_a_host_desktop_releases_the_bridge_the_previous_start_left_running`
- `a_hosts_desktops_and_a_sessions_desktops_stay_out_of_each_others_lists`
- `listing_a_hosts_desktops_without_a_session_this_daemon_knows_is_refused`
- `attaching_a_desktop_without_a_session_this_daemon_knows_is_refused`
- `opening_a_host_desktop_without_a_session_this_daemon_knows_is_refused`
- `closing_a_host_desktop_without_a_session_this_daemon_knows_is_refused`
- `closing_a_host_desktop_on_a_daemon_that_serves_none_is_refused_rather_than_reported_ok`
- `attaching_a_desktop_on_a_port_no_machine_can_listen_on_is_refused`

`the_bridge_is_handed_the_token_minted_for_its_room_and_identity` and `RecordingMinter` stay inline: they use `build_bridge_spawn_config` and
`BridgeTarget`, which are private, and no host-service name.

The moved suite reaches private fields in three places:

| Place | Becomes |
|---|---|
| `daemon.service.host_scope = None` | the fixture builds that one daemon without calling `with_host_scope` |
| `bridge_running_for` reads `active_bridges` | a public accessor on `ScreenSharingServiceImpl`: `pub async fn running_bridge(&self, bridge_key: &str) -> Option<u32>` |
| `Drop` kills every pid in `active_bridges` | the stand-in bridge records `$$` per start and `Drop` kills those, as `tests/common` does |

Then: the wiring part's manifests gain what the suite uses; `tddy-screen-sharing` drops the dev-dependencies nothing else uses (`rsa`, `rand`,
`sha2`, `tddy-sandbox-fixtures`; check `rstest` and `tempfile` too). The suite does not use `tests/common`; merging the two fixtures is not this PR.

### 4. The ssh-agent lookup of `tddy-session-split`

`src/service_util.rs`, beside `USER_SHELLS`:

```rust
static AGENT_SOCKETS: OnceLock<Arc<dyn AgentSocketResolver>> = OnceLock::new();

/// Install the daemon's lookup of an OS user's ssh-agent. First call wins.
pub fn set_agent_sockets(sockets: Arc<dyn AgentSocketResolver>)

/// The installed lookup. With none installed every answer is an error that says so.
pub struct InstalledAgentSockets;
impl AgentSocketResolver for InstalledAgentSockets { /* Err("no ssh-agent lookup is installed in this process") */ }
```

`git_remote_ssh_env_for(fs, os_user)` asks `InstalledAgentSockets`; its three arms stay as they are. `fs` is then unused: drop the parameter here, in
`supervised_shell_for_user` and at their callers only if that stays small, otherwise leave it and say so.

`packages/tddy-daemon/src/runtime/mount_host.rs`, next to `set_user_shells` (line 141):
`set_agent_sockets(Arc::new(tddy_host_service::ssh_agent::WellKnownAgentSockets::new(Arc::new(tddy_fs::DiskFs))))`.

### 5. New tests

- `tddy-session-split/tests/agent_sockets_installed.rs`: with a lookup installed, `git_remote_ssh_env_for` carries its socket.
- `tddy-session-split/tests/agent_sockets_missing.rs`: with none, `InstalledAgentSockets` refuses by name and the git environment is ambient.
  Two binaries, because the slot belongs to the process (as `supervised_shell_for_user.rs` does).
- `tddy-daemon`: the runtime installs the lookup. Put it beside an existing suite that builds the runtime.

### 6. Lists and documents

- `tddy-host-service/api/lib.rs` and `mod.rs` docs; the READMEs or module docs that name the moved paths.
- `packages/tddy-screen-sharing/docs/code-issues/oversized-file-screen-sharing-service-tests.md`: the file it names is gone; the record follows the suite
  to its new path.
- `bazel/acceptance/*.txt` needs no edit for a new suite unless a list names the wiring part's suites one by one: check.

## Follow-up nodes

| Node | Row | After | Why it is not here |
|---|---|---|---|
| 24c | P19 `tddy-agent-launch` | this PR; then whichever of it and #1687 lands second rebases | Planned in full on `feature/flat-t4/agent-launch-host`. It needs the Coder and `gh` ports, and a new wiring part |
| 24d | P295 `tddy-session-lifecycle` | this PR, 24c, #1686 | #1686 rewrites the same builders and about 200 test files. `lib.rs:57-65` re-exports 14 host modules; about 115 files in 6 crates reach through them and get path edits |
| 24e | P138 `tddy-daemon-rpc` | this PR, 24c, 24d, #1713, #1717 | #1713, #1717 and four open queue-truth PRs (#1699, #1702, #1703, #1705) edit the same crate. It also needs a port for listing and resolving derived hosts, in place of `OnceLock<Arc<HostServiceImpl>>` |

Outline of 24d: `installs.askpass` becomes the two asker traits; `HostAssembly` cannot hold interface-typed fields, so the `gh` port goes through the
builders; `wait_until_peer_discovered` (`src/test_util.rs:606-650`) moves to `tddy-daemon/tests/support`, where its five suites are;
`tests/derived_host_support` moves to `whole/worktree-tests`; `passphrase_notices_acceptance` and the `gh` suite move to `whole/wiring-tests`.

Outline of 24e: `attach_host_service` takes a `DerivedHosts` port in `tddy-host-service/api` with the two listings and `resolve_derived_host`;
`ResolvedDerivedHost` and `DerivedHostResolutionError` move with it; `a_bare_host_service` and the `gh` and operator-home fixtures of `tests/support`
go behind the `real-worktrees` feature its wiring parts turn on already, and the suites that need them move there.

## Decisions

- **Four PRs, not one.** The five rows share the interface of step 1 and little else. P295 waits for #1686, P138 for #1713 and #1717; P237 and P326 do not. One PR
  would touch more than 150 files and wait for both.
- **`PeerForwarding` moves into the interface. This is the point to challenge.** #1589 kept it out because it encodes and decodes. It opens no connection:
  `CommonRoom`, in the kernel's interface, carries the call, and `PeerRouting`, its only implementor, is here already. All four crates with a row use it.
  Alternatives: a port of bytes given to every `PeerRouting::new` (about 100 places), or a library part (not allowed: a library may not depend on an
  interface).
- **`answer_before_expiry` moves with the registry trait.** It is a wait bounded by the prompt's own expiry, and two copies of it is what its comment
  warns about.
- **The ssh-agent lookup is a slot of the process, not a parameter.** `service_util` holds `USER_SHELLS` the same way, filled on the next line of
  `mount_host.rs`. `supervised_shell_for_user` is called in about 20 places of three crates. 24c, 24d and 24e use the same slot.
- **With no lookup installed the git environment is ambient, with a warning.** That is the existing answer of `git_remote_ssh_env_for` to a lookup that
  cannot be made, not a new fallback. Suites that build a session host without the daemon runtime change from a real lookup to this; none sets an
  agent and expects it there (`SSH_AUTH_SOCK` was searched for in every test).
- **The inline suite moves rather than gets doubles.** It asserts real expiry, real encryption and the real files on disk.
- **The host service keeps showing the moved names**, as #1589 decided. They are its own public surface, not a shim in a caller.
- **Hand moves (operator, engine under investigation):** the eight sources in the table of step 1, and the suite of step 3. All under 15 files. No
  test is lost or renamed.
- **Contract self-review:** the guard was run: 1 of its 65 tests fails, on these two edges alone. Every name in the table of uses has an end in the plan. The signatures are copied from the code and were
  not compiled.
- **`fs` is dropped from `git_remote_ssh_env_for` only** (five call sites). `supervised_shell_for_user` keeps its now unused parameter as `_fs`: its
  about 20 callers would otherwise change.
- **The moved suite has its own always-minting minter** and builds the unwired daemon through `a_daemon_wired(.., HostScopeWiring::Absent)`.
  Its stand-in bridge appends its pid to a file, which `Drop` reads.
- **`tddy-screen-sharing` also drops `rstest`, `pretty_assertions` and `tddy-testing-commons`**: nothing else used them (`Cargo.lock` repinned).
  The wiring part's `BUILD.bazel` gains `//packages/tddy-credentials/api:api`.
- **The daemon test is in `tests/host_registry_load.rs`**, an existing suite that builds the runtime.

## TODO

- [x] Steps 1 to 6
- [x] Test names before and after, over every touched `.rs` file: none gone, three added. `tddy-screen-sharing`'s 18 are 1 inline and 17 in the wiring part
- [ ] Tests of the edited crates, guard, CI script checks, wrap
