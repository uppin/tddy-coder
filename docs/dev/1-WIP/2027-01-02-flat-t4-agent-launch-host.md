# flat-t4 n24c: agent launch off the host service (#flat-t4 24c)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- `tddy-agent-launch` names the host service's interface only. It is given its askers, its ssh-agent lookup and its `gh`.
- The service behind a session's host socket, which only agent launch serves, moves to agent launch.
- The suites that need the host service's real askpass endpoint, over a real `sshd`, move to a tests-only wiring part.
- The daemon behaves as before, and no RPC changes.

Second of four PRs for node 24b.

## Rows cut

| Row | From | To |
|---|---|---|
| P19 | `tddy-agent-launch` | `tddy-host-service` |

## Every use of the edge, checked on `a567c9923`

Production:

| Names | Files under `src/` | Ends in |
|---|---|---|
| `PeerRouting` | `launch_ports.rs:27`, `peer_session_listing.rs:16`, `session_list_feed_ports.rs:17` | in the api already |
| `PeerForwarding` | `conversation_start.rs:8`, `peer_session_listing.rs:15`, `session_coordinate_handlers.rs:5`, `session_list_feed_ports.rs:14`, `svc_ensure_project_home.rs:34` | the api, by 24b |
| `AgentSocketResolver` | `clone_planner.rs:15`, `clone_ssh_env.rs:10`, `target_ssh_key.rs:21`, `target_start_agent.rs:18` | the api, by 24b |
| `CoderCredentialSource` and its error | `coder_target.rs:21`, `launch_ports.rs:206`, `opencode_cli_spawn/session_start.rs:90,119`, `tab_target_shell.rs:16`, `target_shells.rs:34`, `workspace_placement.rs:57` | step 1 |
| `WellKnownAgentSockets` | `clone_planner.rs:93`, `target_ssh_key.rs:213`, `target_start_agent.rs:384` | **implementation**: step 2 |
| `AskpassEndpoint` | `clone_planner.rs:14,51,76`, `launch_ports.rs:148`; read at `opencode_cli_spawn/resume.rs:140`, `svc_resume_session.rs:143`, `start_vault_unlock.rs:164`, `target_ssh_key.rs:218`, `target_start_agent.rs:348` | **implementation**: step 3 |
| `GithubCli` | `session_acting_identity.rs:32,190,212,567,684`, `session_acting_identity/local_gh.rs:5` | **implementation**: step 4 |
| `HostSessionRegistry`, `HostSessionService`, `SessionProbe`, `RegisteredSession`, `HOST_SESSION_SERVICE` | `host_session_socket.rs:39,276`, `svc_start_claude_cli_session.rs:145` | **implementation**: step 5 |

Tests:

| File | Names | Ends in |
|---|---|---|
| `src/clone_planner.rs:254` | `AgentSocketResolver` | path |
| `src/host_session_socket_tests.rs:18` | `RegisteredSession` | step 5 |
| `src/session_acting_identity_tests.rs:660-682,856,1059` | `GithubCli::at` over a script | step 4 |
| `src/tab_target_shell/tests.rs:17-19`, `tests/target_shell_tab_acceptance.rs:28-30,175,193` | `a_coder_vault_of`, `ACoderVault`, `CoderAccountRef` | step 6 |
| `tests/coder_agent_launch_acceptance.rs:32`, `tests/coder_agent_launch_on_path_acceptance.rs:25` | Coder port types | path |
| `tests/target_key_passphrase_acceptance.rs:17` | `AskpassOutcome`, `Passphrase` | path, to `tddy_ssh_key_api::api` |
| `tests/support/{rig,operator}.rs` and the four suites over them | `AskpassEndpoint`, `FileHostKeypair`, `InMemoryHostPromptRegistry`, `encrypt_for_host` | **implementation**: step 7 |

## Boundaries

- New part `packages/tddy-agent-launch/whole/wiring-tests`, class `wiring_tests_only`.
- `tddy-host-service/api` gains `coder_workspaces` and `github_cli`, and with them `//packages/tddy-remote-shell/api:api`. That interface names only
  `tddy-credentials/api` and its own contract, so there is no cycle.
- `tddy-agent-launch`: `//packages/tddy-host-service` becomes `//packages/tddy-host-service/api:api`. `Cargo.toml` keeps the implementation, which
  stands for the interface there.
- No external crate, allowlist row or stub.
- **Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`.**
- Size (production / tests): `tddy-agent-launch` 36,764 / 18,776, over the limit before and after: about +330 / -1,000. `tddy-host-service`
  11,187 / 8,150: about -500 / -470. The new part: about 1,480 lines of tests.

## Placement

**Streak:** `#flat-t4`, node 24c
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/agent-launch-host`

## Dependencies

**It starts after #1719 (24b) lands**: that PR puts `PeerForwarding` and `AgentSocketResolver` in the interface, and adds `set_agent_sockets` and
`InstalledAgentSockets` to `tddy-session-split`.

| PR | Shared files |
|---|---|
| #1719 (24b) | `tddy-host-service/api/mod.rs` and `BUILD.bazel`, `tddy-host-service/src/lib.rs` |
| #1686 (n39b) | `handler_state.rs`, `svc_host_builders.rs`, `user_socket_tests.rs` of `tddy-session-lifecycle`; root manifests |
| #1687 (n46b) | about 14 files of `tddy-agent-launch` that build a session manager, by its plan; root manifests. Whichever lands second rebases |
| #1713 (n83) | `tddy-daemon-rpc/src/exec_tool/project_home.rs`; root manifests |
| #1714 (n69a) | `crates.json`, `Cargo.lock`, and `tddy-toolcall/api`, which the service of step 5 names |
| #1715 (n69b) | root manifests |
| #1717 (n84a) | `tddy-daemon-rpc`, in the three files of step 4 |

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P19.json` is deleted.
- [x] `//tools/flat-dependencies:all` on commit 2: `guard_test` fails on exactly that edge.
- No stubs are pushed.

## Green wave

After #1719. One lane, one builder. Steps 1 to 6, then 7, which needs the production code to build.

## Plan

### 1. The Coder and `gh` ports

Hand moves from `tddy-host-service/src/` to its `api/`: from `coder_workspaces.rs`, `CoderCredentialError`, `CoderCredentialSource`,
`CoderWorkspace`, `CoderWorkspaceListError`, `CoderWorkspaceSource` and the re-export of `CoderCredentials`; from `github_cli.rs`, `GhUser` and
`GithubCliRefusal`. `CoderNotWired` and `GithubCli` stay. New in `api/github_cli.rs`, with the signatures `GithubCli` has today:

```rust
/// The host's `gh`, asked as an OS user.
pub trait HostGithubCli: Send + Sync {
    fn logged_in_user(&self, os_user: &str, hostname: &str) -> Result<GhUser, GithubCliRefusal>;
    fn auth_token(&self, os_user: &str, hostname: &str) -> Result<String, GithubCliRefusal>;
}
```

`api_with_headers` is left out: only `HostGh` in `tddy-session-lifecycle` calls it, and 24d decides its port. `tddy-host-service` shows the moved names
at their present paths, as #1589 and #1719 do.

### 2. The ssh-agent lookup

The three `WellKnownAgentSockets::new(fs)` become `tddy_session_split::service_util::InstalledAgentSockets`. Their `Err` arms refuse the start already, and
keep doing so.

Suites that clone over SSH without the daemon runtime then need a lookup installed. Known: `tddy-session-lifecycle/tests/start_task_log_acceptance.rs:431`
and `whole/worktree-tests/tests/start_cancel_acceptance.rs:361`. Each calls `set_agent_sockets` with a double that finds no agent. The run names any
other: the refusal says that no lookup is installed.

### 3. The askers

`launch_ports.rs`:

```rust
/// Who a start asks for a passphrase: one endpoint, by its two ports.
#[derive(Clone)]
pub struct OperatorAskers {
    pub key: Arc<dyn OperatorPassphrase>,
    pub vault: Arc<dyn VaultPassphraseAsker>,
}
impl OperatorAskers {
    pub fn of(endpoint: Arc<impl OperatorPassphrase + VaultPassphraseAsker + 'static>) -> Self
}
pub askpass: Option<OperatorAskers>,   // LaunchSessions, was Option<Arc<AskpassEndpoint>>
```

Both traits exist (`tddy-ssh-key/api`, `tddy-accounts/api`), and `AskpassEndpoint` implements both. `ClonePlanner.askpass` becomes
`Option<Arc<dyn OperatorPassphrase>>`. `start_vault_unlock.rs:164` reads `vault`; the other five read `key`. The one place that fills the field is
`tddy-session-lifecycle/src/connection_service/handler_state.rs:389`: `self.installs.askpass.clone().map(OperatorAskers::of)`.

### 4. `gh`

- `SessionAccountAccess.github_cli` becomes `Option<Arc<dyn HostGithubCli>>`, `None` from `new`. `local_gh_identity` then takes its existing refusal arm with
  "no gh is wired into this session's accounts". `with_github_cli(self, github_cli: impl HostGithubCli + 'static)` keeps its callers as they are.
- `local_gh_github_token(github_cli: &dyn HostGithubCli, …)`: callers pass `&GithubCli` and do not change.
- **Production callers that relied on the default pass that same `gh`, explicitly** (behaviour must not change). `tddy-host-service` gains a named
  constructor, `GithubCli::forked_on_spawn_child_path(fs)`: `on_spawn_child_path` with `BackendUserRunner::new(SpawnBackendChoice::ForkedWorker, fs)`,
  exactly what `SessionAccountAccess::new` builds today (the crate already depends on `tddy-spawn`, which is not edited). These callers build an access
  with no `with_github_cli` and add it, over the same `fs` they pass to the access:
  `tddy-daemon-rpc/src/exec_tool/work_item_git_tools.rs:235`, `exec_tool/work_queue_tools/stack_tools.rs:255` and `work_queue/schedule_watch.rs:74`.
  `tddy-session-lifecycle/src/coding_agent_launcher.rs:217` reads provider routes only and needs none. Check every other production construction through
  `new`, `for_subject` and `none`: any that can reach `local_gh_identity` is given the same constructor.
- `new`, `for_subject` and `none` keep their `fs` parameter only if something else uses it. If not, leave it and say so: removing it edits about 20 callers.
- `session_acting_identity_tests.rs`: the script run through `GithubCli::at` becomes a double of the port, logged in as ada or logged out. Test names and
  assertions stay. What the real `gh` is asked and how its answer is read is covered by `github_cli_unit_tests.rs` of the host service.

### 5. The host session service

Hand move, one file: `tddy-host-service/src/host_session_service.rs` (803 lines, 16 inline tests, listed under `## Tests that move`) to
`tddy-agent-launch/src/host_session_service.rs`. It names only `tddy-rpc` and `tddy-toolcall/api`; agent launch has both. No path stays behind in
`tddy-host-service`. Callers to re-point: `host_session_socket.rs`, `host_session_socket_tests.rs`, `svc_start_claude_cli_session.rs`, and in
`tddy-session-lifecycle` `src/connection_service/user_socket_tests.rs:21`, `src/lib.rs:63` (drop the name from the re-export) and
`whole/tools-cli-tests/tests/tool_session_host_socket.rs:845-878`. Its page, `tddy-host-service/docs/host-session-service.md`, moves at the wrap.

### 6. The Coder vault of the tests

`tab_target_shell/tests.rs` and `tests/target_shell_tab_acceptance.rs` take a small `CoderCredentialSource` double of their own: one owner, one account, open or
locked. `coder_target.rs:158` and `tests/coder_agent_launch_acceptance.rs:87` already have one each.

### 7. The wiring part

Hand move, nine files, 1,481 lines, from `tests/` to `whole/wiring-tests/tests/`: `agent_git_ssh_acceptance.rs`, `clone_askpass_acceptance.rs`,
`local_own_session_ssh_key.rs`, `real_git_interop.rs` and `support/{mod,operator,rig,ssh_agent,sshd}.rs`. No other suite of the crate uses `tests/support`.

`BUILD.bazel` of the new part: `testonly = True`, `lib = False`, `nonhermetic_tag = "host-tools"` with the first three suites in `nonhermetic_tests`, and
`test_bins` with `stage_test_bins = True` for `tddy-askpass` and `tddy-tools`. The crate keeps `tddy-askpass`, which `target_connection_key_acceptance.rs:146`
runs, and can lose `tddy-tools` if the run agrees. If the suites reach a `pub(crate)` item, stop and report it: nothing was compiled.

### 8. Lists and documents

- `crates.json`, both lists of the root `BUILD.bazel`, workspace members, `Cargo.lock`, a `README.md` in the new part.
- `bazel/acceptance/agent-launch.txt:120-122` and the other lists that name the four suites.
- `REAL_GIT_INTEROP_TESTS` needs no change: its guard checks file and test names, and both stay.
- Comments and pages that give the old path: `tddy-spawn/tests/clone_env.rs:6` names the suite without a path and stays as it is;
  `tddy-host-service/docs/clone-askpass.md:70` and `tests/askpass_prompt_rpc.rs:5`, `tddy-tools/tests/git_ssh_unit.rs:5`.
- `packages/tddy-e2e/scripts/tests/askpass_helper_shipping.rs:105` checks that the crate's `BUILD.bazel` declares `tddy-askpass`, which stays true. Add the new
  part to its list; the part then needs an `exports_files` of its `BUILD.bazel`, as the crate has.

## Tests that move

| To | Tests |
|---|---|
| the wiring part, `agent_git_ssh_acceptance` | `the_owner_is_asked_for_ten_minutes_with_the_session_and_agent_git_context`, `a_usable_key_goes_straight_to_ssh_without_a_prompt`, `a_cancelled_prompt_fails_the_agents_git_at_once`, `the_local_agent_environment_routes_git_ssh_through_the_wrapper_and_carries_no_askpass` |
| the same, `clone_askpass_acceptance` | `a_host_key_confirmation_request_is_refused_and_the_clone_fails_in_seconds`, `an_unreachable_host_fails_within_the_connect_timeout`, `a_key_with_no_passphrase_that_the_server_rejects_fails_with_permission_denied`, `the_agent_lookup_names_the_os_user_when_it_finds_no_agent`, `a_key_already_in_the_agent_connects_without_asking`, `a_wrong_passphrase_is_asked_again_and_the_third_fails_the_start_naming_the_key`, `no_reachable_agent_fails_the_clone_without_asking` |
| the same, `local_own_session_ssh_key` | `a_local_sessions_own_ssh_key_settles_on_the_daemon_host_and_returns_the_agent_socket` |
| the same, `real_git_interop` | `an_agents_git_over_ssh_with_a_locked_key_waits_for_the_owner_then_completes`, `a_protected_key_missing_from_the_agent_is_asked_for_once_loaded_and_cloned_in_batch_mode` |
| `tddy-agent-launch`, inline in `host_session_service` | `spawn_conversation_routes_to_the_named_sessions_handler_and_returns_the_child_session_id`, `a_spawn_conversation_handler_error_surfaces_verbatim`, `a_session_whose_recipe_spawns_no_conversations_is_refused_one`, `the_token_of_the_named_session_is_returned`, `a_refused_resolution_travels_as_the_resolvers_own_words`, `an_unknown_session_is_refused_and_no_token_is_returned`, `a_session_of_another_os_user_is_refused_over_this_users_socket`, `a_deleted_session_is_refused`, `a_session_that_exists_but_is_not_registered_is_told_to_resume_it`, `a_session_that_does_not_exist_is_not_told_to_resume`, `the_existence_of_another_os_users_session_is_not_revealed`, `a_stopped_process_unregisters_its_session_only_while_it_is_still_the_registered_one`, `a_session_registered_with_no_process_is_not_removed_by_a_stopped_report`, `a_request_that_names_no_session_is_refused`, `a_session_with_no_credential_handler_is_refused_a_token`, `an_unknown_method_is_unimplemented_so_an_older_host_is_additive` |

New, unit: an access with no `gh` wired yields a Local gh session with no identity pairs; `OperatorAskers::of` asks one endpoint through both ports.

## Decisions

- **The host session service moves to its only production user**, rather than behind a port. It does no I/O of the host service's and shares no type with the
  rest of it. This adds about 330 production lines to a crate over the limit; its own split is another node's. **This is the point to challenge:** a
  package of its own is the alternative.
- **Behaviour stays identical (orchestrator, 2027-01-02).** A flat-deps row is a refactor, so a supervised host keeps using the same `gh`.
  `SessionAccountAccess::new` no longer builds one; the three daemon-rpc callers name the old default themselves, through
  `GithubCli::forked_on_spawn_child_path` (explicit, not a fallback). If it cannot stay identical, stop and tell the orchestrator before building on.
- **`coder_workspaces.rs` moves now (orchestrator, 2027-01-02).** No PR for the SSH/Coder protocol change is open, and a later change can rebase over a
  mechanical move.
- **The `gh` tests get a double.** They assert what the session is given, not how `gh` is run.
- **The `sshd` suites move whole, with their fixtures.** They exist to run the real endpoint against the real tools.
- **Coder port types move as they are.** The user has SSH and Coder protocol work in hand; if it changes `coder_workspaces.rs` first, this PR takes its version.
- **Hand moves (operator, engine under investigation):** the port types of step 1 (2 files), the host session service (1 file), the suites and fixtures of
  step 7 (9 files). Each is under 15 files. No test is lost or renamed.
- **Contract self-review:** one row, one edge; every name in the tables of uses has an end in the plan. The guard was run: 1 of its 65 tests fails, on this
  edge alone. The signatures were not compiled.

## TODO

- [ ] Steps 1 to 8
- [ ] Test names of `tddy-agent-launch` and `tddy-host-service` before and after
