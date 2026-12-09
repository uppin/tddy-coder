# Changeset — the key loader, and the start clone migrated onto it

**Date:** 2026-12-09
**Status:** 🚧 Green — implemented, scoped gates green; validating next
**Type:** Feature
**Complexity**: 5 — new crate filled by an engine move (Restructure Prerequisite), six crates, a spawned process as another OS user, a supervisor exec_roots change, and a removed wire route
**PR:** #1187 (draft)

## Initial Discovery

See [2026-12-09-key-unlock-agent-key-loader-initial-discovery.md](./2026-12-09-key-unlock-agent-key-loader-initial-discovery.md).

## Prerequisites

| Entry | Verdict |
|---|---|
| [2026-10-17-clone-passphrase-prompt-verification-gaps.md](../todo/2026-10-17-clone-passphrase-prompt-verification-gaps.md) | ⚠ **During.** The supervised run is still unproven. The env allowlist shrinks: `SSH_ASKPASS*` and `TDDY_ASKPASS_*` are no longer requested. The `ssh-add` relayed spawn needs `exec_roots`. Update the entry's supervisor bullet; do not close it. |
| [2026-09-06-loading-a-key-needs-a-privileged-socket-path.md](../todo/2026-09-06-loading-a-key-needs-a-privileged-socket-path.md) | ℹ **Answered, for this flow only.** `ssh-add` runs *as* the OS user, so it reaches that user's own agent without a privileged path. The Hosts-screen add-key (the in-process `WireProtocolAgentKeyAdder`) is unchanged and still needs that path. |
| [2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md](../todo/2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md) | — Reference only. It is claimed by n5. |
| `packages/tddy-askpass`, `packages/tddy-spawn`, `packages/tddy-remote-shell` | No `docs/code-issues/` directory, so not analyzed. Consider `/analyze-code-issues`. |
| Baseline, `origin/master` 27c045026 | ⚠ `cargo clippy -p tddy-agent-launch -- -D warnings` stops at a master error outside this change: an unused import `tddy_fs::Fs` in `tddy-session-activity/src/session_deletion.rs:10`. The other five touched packages lint clean. Not this PR's to fix. |

## Affected packages

- **`tddy-ssh-key` (new):** the loader, moved from `tddy-agent-launch` and generalised.
- **`tddy-agent-launch`:**
  - the clone planner settles first
  - `target_*` modules become thin callers of the crate
  - `OperatorPassphrase` moves out
- **`tddy-host-service`:** `ask_operator` takes the wait and context; the loopback route, the
  grants and `register_clone` are deleted.
- **`tddy-askpass`:** repurposed as the stdin askpass, with `client.rs` removed.
- **`tddy-spawn`:**
  - `CloneSshEnv` drops the askpass variables
  - `ALLOWED_ENV_KEYS` shrinks
  - the OS-user shell is added
- **`tddy-daemon-kernel`:** the `ssh_keys.agent_lifetime` config.
- **`tddy-daemon`:** wiring, with `bind_askpass` reduced to the prompt asker.
- **`tddy-service`:** `askpass.proto` loses the `Prompt` route messages.
- **Templates:** `daemon.yaml.production`, `dev.daemon.yaml`, `desktop.yaml.production`,
  `dev.supervisor.yaml` and the supervisor production template (`exec_roots`).

## Related documentation

- PRD: [2026-12-09-key-unlock-agent-key-loader-prd.md](./2026-12-09-key-unlock-agent-key-loader-prd.md)
- Feature docs to update at wrap: `docs/ft/daemon/clone-ssh-passphrase.md`,
  `docs/ft/daemon/target-session-ssh-key.md` (lifetime),
  `packages/tddy-host-service/docs/clone-askpass.md`, `packages/tddy-askpass/README.md` and
  `packages/tddy-spawn/docs/clone-ssh-environment.md`.

## Responsibility

This PR owns the **one mechanism** by which tddy turns a locked SSH key into a usable one:

- check
- ask the session's GitHub user
- `ssh-add -t <lifetime>` as the key's OS user, passphrase on stdin only
- recheck

It works on the daemon host and on a target. It ships with its first real caller: the start
clone, migrated off the plaintext askpass route. The existing target start/resume moves onto it
and gains the lifetime.

Owned surface (crate `tddy-ssh-key` unless noted):

- `KeyLifetime` (`Default` = 8 h; `of(Duration)`, `from_config_seconds(Option<u64>)`,
  `as_ssh_add_seconds()`)
- `PromptWait { AtStart, MidSession }`, with `ttl()` returning 120 s and 600 s
- `PromptContext { session_id: Option<String>, operation: KeyOperation }`
- `KeyOperation { Clone, Fetch, Push, WorktreeSync, AddProject, AgentGit, TargetConnection }`
- `PassphraseRequest<'a> { operator, subject, wait, context: &PromptContext }`
- `#[async_trait] trait OperatorPassphrase { async fn ask(&self, request: PassphraseRequest<'_>) -> AskpassOutcome }`
- `KeyPrompting<'a> { FailFast, AskOperator { operator, asker, wait, context } }`
- `Passphrase` and `AskpassOutcome`: **hand-moved** from `tddy-host-service::askpass::outcome`
  (operator decision, 2026-12-09) and re-exported there, so no caller changes. They must sit in
  this crate: it is below `tddy-worktree-service`, which `tddy-host-service` depends on.
- `SshDestination { host, options }`, with `to(host)`, `with_options(..)` and `of_git_url(url)`
  (which replaces `git_ssh_host_of`). The options are the ones the operation's ssh is given:
  `ssh -G` only names the right identity file when it sees them. Git hands `GIT_SSH_COMMAND`
  exactly `[options] host` (n4).
- `KeyLoading { lifetime: KeyLifetime, site: KeySite }` and
  `KeySite { Target, DaemonHost { askpass: PathBuf } }`. A target load writes the stdin helper to
  the login's `~/.ssh` and pins `TDDY_AGENT_LINK`, as #1104 does. A daemon-host load uses the
  installed `tddy-askpass`, writes nothing into the user's home, and uses only the agent the
  shell was given: it does not probe the well-known sockets.
- `GitKey { NotOverSsh, NoPassphrase, InAgent, AgentIdentity, ForwardedAgent }` and
  `KeyRefusal { NoKey, PassphraseWithoutAgent, NotLoaded, NoPublicHalf, Unanswered, NotAnswered,
  WrongPassphrases, LoadFailed, Unreachable }`, with `status()` and `Display`. These are declared
  fresh. Green moves the target texts in and deletes `TargetGitKey`/`TargetKeyRefusal`.
- `async fn settle_key_for_ssh_host(shell: &dyn RemoteShell, destination: &SshDestination, prompting: KeyPrompting<'_>, loading: &KeyLoading) -> Result<GitKey, KeyRefusal>`
- `async fn settle_git_key(shell, git_url, prompting, loading)`: the same, for the URL's host with
  no options
- `MAX_PASSPHRASE_TRIES = 3`
- `tddy-spawn`: `OsUserShell::new(os_user, SpawnBackendChoice).with_agent_socket(path)`
  (implements `tddy_remote_shell::RemoteShell`). Commands run as `os_user` through the configured
  backend.
- `tddy-spawn`: `CloneSshEnv::in_batch_mode()`, the clone environment once the key is settled. It
  replaces `CloneSshEnv::new(askpass, url, token)`.
- `tddy-daemon-kernel`: `SshKeysConfig { agent_lifetime_seconds: Option<u64> }` as
  `DaemonConfig.ssh_keys`. It is plain seconds, like the rest of the config, and needs no
  duration-parser dependency. `KeyLifetime::from_config_seconds` applies the default.
- `tddy-host-service`: `impl OperatorPassphrase for AskpassEndpoint`, which issues the prompt with
  `request.wait.ttl()`
- `tddy-host-service`: `HostPromptRegistry::issue_with(PromptIssue { issued_for, kind, subject, ttl, context, now_unix_ms })`.
  It is published here so that n2, greened in the same wave, adds the context to this signature
  instead of colliding with this node's lifetime change. This node ignores `context`; n2 stores it.
  The two `tddy-screen-sharing` test doubles delegate it to their own `issue`.
- `tddy-askpass`: the binary's stdin contract

## Boundaries

- **No new place shows a prompt, and the proto is not changed for context.** `PromptContext` stops
  at the registry boundary here (stored nowhere, sent nowhere). Node 2 puts it on the wire and in
  the inbox.
- **No new caller.** Fetch, push, sync, add-project (n5), agent git (n4), the target connection
  (n6) and target mid-session git (n7) are untouched.
- **Agent-tool starts keep failing fast** (`KeyPrompting::FailFast`). n7 changes that.
- **Does not touch the Hosts-screen add-key** (`WireProtocolAgentKeyAdder`).
- **Never starts an ssh-agent, and never stores a passphrase.**

## Placement

**Streak:** `#key-unlock` — n1 of 7
**Unit:** stack `agent-key-loader`, position 1 of 6 (**n1** · n2 · n4 · n5 · n6 · n7)
**Base:** `master`
**Why stacked:** it is the stack's root. n2, n4, n5, n6 and n7 all consume its surface or its
behaviour.

## Dependencies

None. This is the root.

## Draft PR contract

The contract commit publishes the following. It moves no code with the engine: that move is green's
Restructure Prerequisite.

- **The `tddy-ssh-key` crate**, with the new surface above. Every new body is
  `// TODO(agent-key-loader): implement`.
- **Two types moved by hand:** `Passphrase` and `AskpassOutcome`, re-exported from
  `tddy_host_service::askpass`. `AskpassEndpoint` builds a `Passphrase` with `from_plaintext`.
- **New impls and constructors,** each with a TODO body:
  - `impl tddy_ssh_key::OperatorPassphrase for AskpassEndpoint`
    (`tddy-host-service/src/askpass/operator_passphrase.rs`)
  - `OsUserShell` (`tddy-spawn/src/os_user_shell.rs`)
  - `CloneSshEnv::in_batch_mode`
- **The config field,** `SshKeysConfig`, which works as published.
- **The failing tests** listed below.

**Green's Restructure Prerequisite** comes first. It moves `target_git_key.rs`'s probe and
`target_key_passphrase.rs`'s `ssh-add` code into `tddy-ssh-key` with `tddy-tools restructure`,
using engine moves only (ask before doing a refused move by hand). The moved code then fills the
declared types, and the `Target*` types, the old `OperatorPassphrase` trait and its
`AskpassEndpoint` impl are deleted.

The old trait and the new one coexist until green, because the old route's tests still exercise it.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes. Its tests use an in-memory shell and an in-memory asker, plus
the existing real `git`/`ssh`/`sshd`/`ssh-agent` rig in `clone_askpass_acceptance.rs`.
**Concurrent with:** n2, n3
**Blocks:** n4, n5, n6 and n7 (they call `settle_key_for_ssh_host` for real). n2 uses only the
surface.

    n1 → n2      n1 ⇒ n4, n5, n6, n7      n2 ⇒ n4, n7      n4 ⇒ n7      (n3: standalone)

## Summary and background

See the PRD. The interview (2026-12-09) chose:

- load into the agent with a lifetime (default 8 h, configurable)
- no plaintext and no answerable token in any process tree
- migrate the start clone off the plaintext route
- repurpose `tddy-askpass` and delete the route

## Scope

- [x] **Restructure Prerequisite.** Move `target_git_key.rs` and `target_key_passphrase.rs` into
      `tddy-ssh-key` with `tddy-tools restructure` (engine moves only). If the engine refuses a
      move, ask before doing it by hand. (Done: probe + ssh-add machinery + the login-shell helper
      moved by the engine; the old trait/impl extracted and later deleted with the route.)
- [x] Generalise the moved code from target to shell. Add `settle_key_for_ssh_host`, `KeyLifetime`,
      `PromptWait` and `PromptContext`.
- [x] `ssh-add -t` on every load, on host and on target.
- [x] `OsUserShell` over forked-worker and supervisor relayed spawn.
- [x] Migrate the start clone. Remove the askpass env from `CloneSshEnv` and run in batch mode.
- [x] Delete the loopback route, `CloneGrants`, `register_clone`, `ask_reporting_rejection` and
      `askpass.proto`'s Prompt messages.
- [x] Repurpose `tddy-askpass` as the stdin askpass.
- [x] Config `ssh_keys.agent_lifetime` and templates; supervisor `exec_roots` for `ssh-add`,
      `ssh-keygen` and `tddy-askpass`.

## Technical changes

### State A

- `ClonePlanner::decide` (`tddy-agent-launch/src/clone_planner.rs:170`) mints a `CloneGrant`. It
  composes `CloneSshEnv` (`tddy-spawn/src/clone_env.rs:87`) with `SSH_ASKPASS=tddy-askpass`,
  `SSH_ASKPASS_REQUIRE=force`, `TDDY_ASKPASS_URL`, `TDDY_ASKPASS_TOKEN` and
  `AddKeysToAgent=yes`.
- ssh asks the helper, and the helper POSTs to `AskpassEndpoint` and prints the plaintext.
- On targets, `settle_the_git_key_on_the_target` (`target_key_passphrase.rs:266`) checks, asks
  `ask_operator` and runs `ssh-add` with no `-t`.
- The prompt TTL is the fixed `PROMPT_TTL = 120 s`.

### State B

- The start clone first calls
  `settle_key_for_ssh_host(OsUserShell(os_user).with_agent_socket(agent), SshDestination::of_git_url(url).with_options(git.ssh_command options), AskOperator{…, AtStart, {session, Clone}}, KeyLoading{lifetime, DaemonHost{tddy-askpass}})`.
  `ClonePlanner::plan` stays synchronous, so green puts the settle where the async start can await
  it, before the blocking cloner. `ClonePlanner::decide` then composes
  `CloneSshEnv::in_batch_mode()`.
- Targets call `settle_git_key(target_shell, …)`.
- `AskpassEndpoint` keeps the prompt registry, the keypair and the decrypt, and exposes only
  `OperatorPassphrase`.
- `tddy-askpass` is a 20-line stdin relay.

### Delta

See *Scope*.

## Testing plan

**Levels:**

- unit (`tddy-ssh-key` over `InMemoryShell` with an in-memory asker)
- integration (`tddy-host-service` prompt wait)
- real-process acceptance (`clone_askpass_acceptance.rs`: real git, ssh, sshd and ssh-agent as one
  OS user)

No sleeps: the lifetime is asserted on the recorded `ssh-add` argv, not by waiting it out.

## Acceptance tests

**Status (pass 2):** written and failing red. The operator approved them on 2026-12-09.

The table lists 23 new tests:

- 20 fail on their `TODO(agent-key-loader)` stub.
- 2 fail on the old helper's behaviour.
- The 3 `ssh_keys` config tests pass already, because the field is itself the contract.

Every existing test in these suites still passes.

| Test | File | Validates |
|---|---|---|
| `a_protected_key_missing_from_the_agent_is_asked_for_once_loaded_and_cloned_in_batch_mode` | `packages/tddy-agent-launch/tests/clone_askpass_acceptance.rs` (real git, ssh, sshd, ssh-agent) | one prompt, key in the real agent, clone completes in batch mode |
| `a_key_already_in_the_agent_is_cloned_without_asking` | same | no second prompt |
| `a_wrong_passphrase_is_asked_again_and_the_third_fails_the_start_naming_the_key` | same | 3 prompts, `WrongPassphrases`, no clone, no echo |
| `no_reachable_agent_fails_the_clone_without_asking` | same | `PassphraseWithoutAgent`, no prompt |
| `a_host_with_an_agent_clones_in_batch_mode_with_no_askpass_helper_or_token` | `packages/tddy-agent-launch/src/clone_planner.rs` (unit) | no `SSH_ASKPASS*` or `TDDY_ASKPASS_*`; `BatchMode=yes` |
| `a_target_load_carries_the_lifetime_too` | `packages/tddy-agent-launch/tests/target_key_passphrase_acceptance.rs` (real ssh-keygen, ssh-agent) | `ssh-add -t 28800` on the target |
| `a_configured_lifetime_reaches_ssh_add_in_seconds` | same | `ssh-add -t 1800` |
| `the_owner_is_asked_with_the_wait_and_the_context_of_the_operation` | same | operator, subject, `MidSession`, `{s-1, AgentGit}` |
| `a_key_that_opens_without_a_passphrase_is_never_asked_about` | same | `NoPassphrase`, no ask, no load |
| `an_unanswered_loader_prompt_fails_naming_the_key_and_the_fix` | same | `Unanswered`, `FAILED_PRECONDITION`, `ssh-add <key>` |
| `three_wrong_passphrases_are_refused_and_none_of_them_is_repeated` | same | `MAX_PASSPHRASE_TRIES`, no echo |
| `failing_fast_refuses_a_locked_key_as_not_loaded_without_asking` | same | `FailFast` gives `NotLoaded` |
| `a_key_lifetime_left_unset_is_eight_hours_given_to_ssh_add_as_28800_seconds` | `packages/tddy-ssh-key/tests/settle_key.rs` | default |
| `a_configured_lifetime_is_given_to_ssh_add_as_configured` | same | seconds |
| `a_start_prompt_waits_two_minutes_and_a_mid_session_prompt_ten` | same | `PromptWait::ttl` |
| `a_git_url_over_ssh_names_its_host_and_an_explicit_port` | same | `SshDestination::of_git_url` |
| `a_key_refusal_is_a_failed_precondition_naming_the_key_and_ssh_add` | same | `status()` |
| `a_machine_that_cannot_be_reached_is_unavailable_not_a_key_problem` | same | `UNAVAILABLE` |
| `a_shell_that_forwards_the_operators_agent_is_never_checked` | same | `ForwardedAgent`, nothing run |
| `a_mid_session_prompt_expires_after_ten_minutes_and_a_start_prompt_after_two` | `packages/tddy-host-service/tests/askpass_prompt_rpc.rs` | the wait reaches the registry |
| `prints_the_line_it_reads_and_relays_the_question_to_stderr` | `packages/tddy-askpass/tests/stdin_relay.rs` | stdin contract |
| `reads_no_url_and_opens_no_connection` | same | no network |
| `an_os_user_shell_runs_as_the_session_user_on_the_forked_worker`, `its_commands_see_the_agent_socket_it_was_given` | `packages/tddy-spawn/tests/os_user_shell.rs` | remote-shell contract; `SSH_AUTH_SOCK` |
| `a_config_naming_no_ssh_keys_block_leaves_the_agent_lifetime_unset`, `an_agent_lifetime_is_read_as_the_seconds_given`, `a_lifetime_that_is_not_a_whole_number_of_seconds_fails_the_load_naming_the_setting` | `packages/tddy-daemon-kernel/src/config/ssh_keys.rs` (unit) | config (passes already) |

**Dropped from pass 1's list:** `the_daemon_binds_no_askpass_listener`. Green deletes
`AskpassEndpoint::url` and `register_clone`, so any caller of the old route stops compiling. That
deletion proves the route is gone better than a test that something does not exist.

**Green also deletes** the old-route tests in `clone_askpass_acceptance.rs`, `askpass_prompt_rpc.rs`
and `tddy-askpass/tests/askpass_cli.rs`. Each one exercises the token, the URL or the
`AddKeysToAgent` path that this change removes.

## Decisions & trade-offs

Each of the following is an **operator decision (2026-12-09)**:

- Pass 2 hand-moves `Passphrase` and `AskpassOutcome` into `tddy-ssh-key` and declares the rest
  fresh. The target modules' code moves at green, by the engine.
- The acceptance tests above are approved.

- Load into the agent with a lifetime.
- Default 8 h, set in `daemon.yaml`.
- Migrate the clone.
- Repurpose `tddy-askpass` and delete the route.
- Fail readably when there is no agent.

**Planner's choices:**

- A new crate rather than `tddy-host-service`, because `tddy-worktree-service` (n5) cannot depend
  on `tddy-host-service`, which depends on it.
- `SshDestination` and `KeyLoading` in the settle's signature, forced by the code in pass 2.
- The config in plain seconds.

⚠ **Known limit:** a same-UID process can inspect `ssh-add`'s memory or read the agent. tddy's
guarantee covers its own interfaces only.

## TODO

- [x] Record initial discovery
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap

## Technical debt & production readiness

## Refactoring needed

### From /validate-changes

### From /validate-tests

### From /validate-prod-ready

### From /analyze-clean-code

## Validation results
