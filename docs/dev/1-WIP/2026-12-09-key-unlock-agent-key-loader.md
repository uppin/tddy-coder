# Changeset — the key loader, and the start clone migrated onto it

**Date:** 2026-12-09
**Status:** 🚧 In Progress
**Type:** Feature
**Complexity**: 5 — new crate built by an engine move (Restructure Prerequisite), five crates, a spawned process as another OS user, a supervisor exec_roots change, and a removed wire route

## Initial Discovery

See [2026-12-09-key-unlock-agent-key-loader-initial-discovery.md](./2026-12-09-key-unlock-agent-key-loader-initial-discovery.md).

## Prerequisites

| Entry | Verdict |
|---|---|
| [2026-10-17-clone-passphrase-prompt-verification-gaps.md](../todo/2026-10-17-clone-passphrase-prompt-verification-gaps.md) | ⚠ **During.** The supervised run is still unproven. The env allowlist shrinks: `SSH_ASKPASS*` and `TDDY_ASKPASS_*` are no longer requested. The `ssh-add` relayed spawn needs `exec_roots`. Update the entry's supervisor bullet; do not close it. |
| [2026-09-06-loading-a-key-needs-a-privileged-socket-path.md](../todo/2026-09-06-loading-a-key-needs-a-privileged-socket-path.md) | ℹ **Answered, for this flow only.** `ssh-add` runs *as* the OS user, so it reaches that user's own agent without a privileged path. The Hosts-screen add-key (the in-process `WireProtocolAgentKeyAdder`) is unchanged and still needs that path. |
| [2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md](../todo/2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md) | — Reference only. It is claimed by n5. |
| `packages/tddy-askpass`, `packages/tddy-spawn`, `packages/tddy-remote-shell` | No `docs/code-issues/` directory, so not analyzed. Consider `/analyze-code-issues`. |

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

- `KeyLifetime` (`Default` = 8 h; `as_ssh_add_seconds()`), and the config field
  `ssh_keys.agent_lifetime` (`tddy-daemon-kernel`)
- `PromptWait { AtStart, MidSession }`, with `ttl()` returning 120 s and 600 s
- `PromptContext { session_id: Option<String>, operation: KeyOperation }`
- `KeyOperation { Clone, Fetch, Push, WorktreeSync, AddProject, AgentGit, TargetConnection }`
- `PassphraseRequest<'a> { operator, subject, wait, context }`
- `#[async_trait] trait OperatorPassphrase { async fn ask(&self, request: PassphraseRequest<'_>) -> AskpassOutcome }`
- `KeyPrompting<'a> { FailFast, AskOperator { operator, asker, wait, context } }`
- `GitKey` and `KeyRefusal`: renamed from `TargetGitKey` and `TargetKeyRefusal`, with the address
  generalised from target to shell
- `async fn settle_key_for_ssh_host(shell: &dyn RemoteShell, ssh_host: &str, prompting: KeyPrompting<'_>, lifetime: KeyLifetime) -> Result<GitKey, KeyRefusal>`
- `async fn settle_git_key(shell, git_url, prompting, lifetime)`, which delegates by the URL's host
- `MAX_PASSPHRASE_TRIES = 3`
- `tddy-spawn`: `OsUserShell` (implements `tddy_remote_shell::RemoteShell`) — commands run as
  `os_user` through the configured `SpawnBackendChoice`
- `tddy-host-service`: `impl OperatorPassphrase for AskpassEndpoint`, which issues the prompt with
  `request.wait.ttl()`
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

The first push publishes:

- the `tddy-ssh-key` crate, with the moved and renamed target-key code. The engine move is its own
  commit, before green, and implements nothing.
- the new types and functions above. New bodies are `// TODO(agent-key-loader): implement`.
- `OsUserShell`'s signature, `KeyLifetime` with its config parse, and the new `ask_operator`
  signature.

It also publishes the failing tests listed below. The branch builds and lints clean.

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

- [ ] **Restructure Prerequisite.** Move `target_git_key.rs` and `target_key_passphrase.rs` into
      `tddy-ssh-key` with `tddy-tools restructure` (engine moves only). If the engine refuses a
      move, ask before doing it by hand.
- [ ] Generalise the moved code from target to shell. Add `settle_key_for_ssh_host`, `KeyLifetime`,
      `PromptWait` and `PromptContext`.
- [ ] `ssh-add -t` on every load, on host and on target.
- [ ] `OsUserShell` over forked-worker and supervisor relayed spawn.
- [ ] Migrate the start clone. Remove the askpass env from `CloneSshEnv` and run in batch mode.
- [ ] Delete the loopback route, `CloneGrants`, `register_clone`, `ask_reporting_rejection` and
      `askpass.proto`'s Prompt messages.
- [ ] Repurpose `tddy-askpass` as the stdin askpass.
- [ ] Config `ssh_keys.agent_lifetime` and templates; supervisor `exec_roots` for `ssh-add`,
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

- `ClonePlanner::decide` → `settle_git_key(OsUserShell(os_user), url, AskOperator{…, AtStart, {session, Clone}}, lifetime)`,
  then `CloneSshEnv::without_prompting()`.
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

| Test | File | Validates |
|---|---|---|
| `a_protected_key_missing_from_the_agent_is_loaded_with_the_configured_lifetime_then_cloned` | `packages/tddy-agent-launch/tests/clone_askpass_acceptance.rs` | one ask, key in the real agent, clone completes |
| `the_clone_environment_carries_no_askpass_helper_or_token` | `packages/tddy-agent-launch/tests/clone_askpass_acceptance.rs` | no `SSH_ASKPASS*` or `TDDY_ASKPASS_*`; `BatchMode=yes` |
| `a_key_already_in_the_agent_is_cloned_without_asking` | same | no prompt |
| `a_wrong_passphrase_is_asked_again_and_the_third_fails_the_start_naming_the_key` | same | retries; no secret in the error |
| `no_reachable_agent_fails_the_clone_without_asking` | same | readable failure |
| `ssh_add_is_given_the_lifetime_in_seconds` | `packages/tddy-ssh-key/tests/settle_key.rs` | `-t 28800` by default, `-t 1800` for `30m` |
| `a_key_that_opens_without_a_passphrase_is_never_asked_about` | same | `NoPassphrase` |
| `an_unanswered_prompt_fails_naming_the_key_and_the_fix` | same | `Expired` |
| `a_target_load_carries_the_lifetime_too` | `packages/tddy-agent-launch/tests/target_key_passphrase_acceptance.rs` | `ssh-add -t` on the target |
| `a_mid_session_prompt_expires_after_ten_minutes_and_a_start_prompt_after_two` | `packages/tddy-host-service/tests/askpass_prompt_rpc.rs` | `PromptWait::ttl` reaches the registry |
| `the_daemon_binds_no_askpass_listener` | `packages/tddy-host-service/tests/askpass_prompt_rpc.rs` | route removed |
| `prints_the_line_it_reads_and_relays_the_question_to_stderr` | `packages/tddy-askpass/tests/askpass_cli.rs` | stdin contract |
| `reads_no_url_and_opens_no_connection` | `packages/tddy-askpass/tests/askpass_cli.rs` | no network |
| `agent_lifetime_defaults_to_eight_hours_and_parses_durations` | `packages/tddy-daemon-kernel/src/config.rs` (unit) | config |
| `an_os_user_shell_runs_as_the_session_user_on_the_forked_worker` | `packages/tddy-spawn/tests/os_user_shell.rs` | the shell passes the remote-shell contract (`assert_behaves_like_a_remote_shell`) |

## Decisions & trade-offs

Each of the following is an **operator decision (2026-12-09)**:

- Load into the agent with a lifetime.
- Default 8 h, set in `daemon.yaml`.
- Migrate the clone.
- Repurpose `tddy-askpass` and delete the route.
- Fail readably when there is no agent.

**Planner's choice:** a new crate rather than `tddy-host-service`, because `tddy-worktree-service`
(n5) cannot depend on `tddy-host-service`, which depends on it.

⚠ **Known limit:** a same-UID process can inspect `ssh-add`'s memory or read the agent. tddy's
guarantee covers its own interfaces only.

## TODO

- [x] Record initial discovery
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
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
